// System-audio capture on macOS 14.2+ through a Core Audio Process Tap.
//
// A global stereo tap (excluding this app's own output) is wrapped in a
// private aggregate device; its IO proc delivers Float32 frames to a C
// callback implemented in Rust (src/audio/macos_tap.rs).
//
// Only "audio capture" permission (NSAudioCaptureUsageDescription) is needed,
// not screen recording.

import AVFoundation
import AudioToolbox
import CoreAudio
import Foundation

public typealias MraAudioCallback = @convention(c) (
    UnsafeMutableRawPointer?,  // ctx
    UnsafePointer<Float>?,  // interleaved samples
    Int32,  // frame count
    Int32,  // channels
    Double  // sample rate
) -> Void

private enum TapError: Error {
    case status(String, OSStatus)
}

private func check(_ what: String, _ st: OSStatus) throws {
    if st != noErr { throw TapError.status(what, st) }
}

private func getProperty<T>(_ obj: AudioObjectID, _ selector: AudioObjectPropertySelector, _ initial: T) throws -> T {
    var addr = AudioObjectPropertyAddress(
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain)
    var size = UInt32(MemoryLayout<T>.size)
    var value = initial
    try check("get \(selector)", AudioObjectGetPropertyData(obj, &addr, 0, nil, &size, &value))
    return value
}

private func ownProcessObject() -> AudioObjectID? {
    var addr = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyTranslatePIDToProcessObject,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain)
    var pid = getpid()
    var obj = AudioObjectID(kAudioObjectUnknown)
    var size = UInt32(MemoryLayout<AudioObjectID>.size)
    let st = AudioObjectGetPropertyData(
        AudioObjectID(kAudioObjectSystemObject), &addr,
        UInt32(MemoryLayout<pid_t>.size), &pid, &size, &obj)
    return (st == noErr && obj != kAudioObjectUnknown) ? obj : nil
}

/// The device the person hears meetings on (not the alert-sound device).
private func defaultOutput() throws -> AudioObjectID {
    let dev = try getProperty(
        AudioObjectID(kAudioObjectSystemObject),
        kAudioHardwarePropertyDefaultOutputDevice,
        AudioObjectID(kAudioObjectUnknown))
    if dev == kAudioObjectUnknown { throw TapError.status("no output device", -1) }
    return dev
}

private final class TapSession {
    let callback: MraAudioCallback
    let ctx: UnsafeMutableRawPointer?
    var tapID = AudioObjectID(kAudioObjectUnknown)
    var aggregateID = AudioObjectID(kAudioObjectUnknown)
    var procID: AudioDeviceIOProcID?
    var sampleRate: Double = 48_000
    var channels: Int32 = 2
    let queue = DispatchQueue(label: "mra.processtap", qos: .userInitiated)

    init(callback: @escaping MraAudioCallback, ctx: UnsafeMutableRawPointer?) {
        self.callback = callback
        self.ctx = ctx
    }

    func start() throws {
        let exclude = ownProcessObject().map { [$0] } ?? []
        let desc = CATapDescription(stereoGlobalTapButExcludeProcesses: exclude)
        desc.uuid = UUID()
        desc.muteBehavior = .unmuted
        desc.isPrivate = true
        desc.name = "MeetingRecorderTap"
        try check("AudioHardwareCreateProcessTap", AudioHardwareCreateProcessTap(desc, &tapID))

        var asbd = try getProperty(tapID, kAudioTapPropertyFormat, AudioStreamBasicDescription())
        sampleRate = asbd.mSampleRate
        channels = Int32(asbd.mChannelsPerFrame)
        _ = asbd

        let outputDevice = try defaultOutput()
        let outputUID = try getProperty(outputDevice, kAudioDevicePropertyDeviceUID, "" as CFString) as String

        let aggDesc: [String: Any] = [
            kAudioAggregateDeviceNameKey: "MeetingRecorderAggregate",
            kAudioAggregateDeviceUIDKey: UUID().uuidString,
            kAudioAggregateDeviceMainSubDeviceKey: outputUID,
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceIsStackedKey: false,
            kAudioAggregateDeviceTapAutoStartKey: true,
            kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: outputUID]],
            kAudioAggregateDeviceTapListKey: [[
                kAudioSubTapDriftCompensationKey: true,
                kAudioSubTapUIDKey: desc.uuid.uuidString,
            ]],
        ]
        try check(
            "AudioHardwareCreateAggregateDevice",
            AudioHardwareCreateAggregateDevice(aggDesc as CFDictionary, &aggregateID))

        let cb = callback
        let ctx = ctx
        let rate = sampleRate
        try check(
            "AudioDeviceCreateIOProcIDWithBlock",
            AudioDeviceCreateIOProcIDWithBlock(&procID, aggregateID, queue) { _, inData, _, _, _ in
                let list = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: inData))
                guard let first = list.first, let data = first.mData else { return }
                // Interleaved: one buffer with N channels. Non-interleaved: N mono buffers;
                // the first one is enough for meeting audio.
                let ch = list.count > 1 ? 1 : Int32(max(first.mNumberChannels, 1))
                let frames = Int32(first.mDataByteSize) / (4 * ch)
                cb(ctx, data.assumingMemoryBound(to: Float.self), frames, ch, rate)
            })
        try check("AudioDeviceStart", AudioDeviceStart(aggregateID, procID))
    }

    func stop() {
        if aggregateID != kAudioObjectUnknown {
            if let p = procID {
                AudioDeviceStop(aggregateID, p)
                AudioDeviceDestroyIOProcID(aggregateID, p)
            }
            AudioHardwareDestroyAggregateDevice(aggregateID)
            // Let a callback already on the queue finish: Rust frees ctx next.
            queue.sync {}
        }
        if tapID != kAudioObjectUnknown {
            AudioHardwareDestroyProcessTap(tapID)
        }
        procID = nil
        aggregateID = AudioObjectID(kAudioObjectUnknown)
        tapID = AudioObjectID(kAudioObjectUnknown)
    }
}

private var session: TapSession?
private let lock = NSLock()

/// Starts system-audio capture. Returns 0 on success, otherwise the OSStatus.
@_cdecl("mra_tap_start")
public func mra_tap_start(_ cb: MraAudioCallback, _ ctx: UnsafeMutableRawPointer?) -> Int32 {
    lock.lock()
    defer { lock.unlock() }
    session?.stop()
    let s = TapSession(callback: cb, ctx: ctx)
    do {
        try s.start()
        session = s
        return 0
    } catch TapError.status(let what, let st) {
        NSLog("ProcessTap: \(what) failed: \(st)")
        s.stop()
        return st == 0 ? -1 : st
    } catch {
        s.stop()
        return -1
    }
}

@_cdecl("mra_tap_stop")
public func mra_tap_stop() {
    lock.lock()
    defer { lock.unlock() }
    session?.stop()
    session = nil
}

/// Whether the microphone may be used. Shows the system prompt if it was never
/// answered and waits for the answer: never call this on the main thread.
@_cdecl("mra_ask_mic_permission")
public func mra_ask_mic_permission() -> Bool {
    switch AVCaptureDevice.authorizationStatus(for: .audio) {
    case .authorized:
        return true
    case .notDetermined:
        let answered = DispatchSemaphore(value: 0)
        AVCaptureDevice.requestAccess(for: .audio) { _ in answered.signal() }
        answered.wait()
        return AVCaptureDevice.authorizationStatus(for: .audio) == .authorized
    default:
        return false
    }
}

/// Writes the default output device's UID and name (UTF-8, NUL-terminated,
/// `len` bytes each) and returns its sample rate, or 0 when there is none.
@_cdecl("mra_output_device")
public func mra_output_device(_ uid: UnsafeMutablePointer<CChar>, _ name: UnsafeMutablePointer<CChar>, _ len: Int32) -> Double {
    do {
        let dev = try defaultOutput()
        let u = try getProperty(dev, kAudioDevicePropertyDeviceUID, "" as CFString) as String
        let rate = try getProperty(dev, kAudioDevicePropertyNominalSampleRate, Float64(0))
        let n = (try? getProperty(dev, kAudioObjectPropertyName, "" as CFString) as String) ?? u
        strlcpy(uid, u, Int(len))
        strlcpy(name, n, Int(len))
        return rate
    } catch {
        return 0
    }
}
