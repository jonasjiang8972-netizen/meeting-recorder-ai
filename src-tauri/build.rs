fn main() {
    #[cfg(target_os = "macos")]
    build_process_tap();
    tauri_build::build()
}

/// Compiles the Core Audio Process Tap bridge (macOS 14.2+) into a static
/// library and links it. See `macos/ProcessTap.swift`.
#[cfg(target_os = "macos")]
fn build_process_tap() {
    use std::path::PathBuf;
    use std::process::Command;

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let src = PathBuf::from("macos/ProcessTap.swift");
    println!("cargo:rerun-if-changed={}", src.display());
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        other => other,
    }
    .to_string();
    let lib = out.join("libprocesstap.a");
    let status = Command::new("xcrun")
        .args(["swiftc", "-emit-library", "-static", "-parse-as-library", "-O"])
        .arg("-target")
        .arg(format!("{arch}-apple-macos14.2"))
        .arg("-module-name")
        .arg("ProcessTap")
        .arg("-o")
        .arg(&lib)
        .arg(&src)
        .status()
        .expect("xcrun swiftc not found: install Xcode command line tools");
    assert!(status.success(), "failed to compile ProcessTap.swift");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=processtap");
    for fw in ["CoreAudio", "AudioToolbox", "Foundation", "AVFoundation"] {
        println!("cargo:rustc-link-lib=framework={fw}");
    }
    // Swift runtime for the static library.
    let sdk = String::from_utf8(
        Command::new("xcrun").args(["--show-sdk-path"]).output().unwrap().stdout,
    )
    .unwrap();
    println!("cargo:rustc-link-search=native={}/usr/lib/swift", sdk.trim());
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
}
