# Replays issue #5 with a built app on Windows: a meeting finishes while the
# window is minimized (or in front); afterwards its files must be there and the
# window must answer. No recording is involved: the meeting is put into the
# database as if the app had been closed right after transcribing it.
#
#   pwsh scripts/windows-archive-check.ps1 -Exe path\to\meeting-recorder-ai.exe
#
# Meant for CI. It refuses to run where the app already has data.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = "Stop"
$data = Join-Path $env:APPDATA "ai.meetingrecorder.desktop"
if (Test-Path $data) { throw "$data exists; this check needs a machine without app data" }

Add-Type -Namespace W -Name U -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
[DllImport("user32.dll")] static extern bool IsHungAppWindow(IntPtr h);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
delegate bool EnumProc(IntPtr h, IntPtr l);
[DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
public static string Describe(uint pid) {
    var o = new System.Text.StringBuilder();
    EnumWindows((h, l) => {
        uint p; GetWindowThreadProcessId(h, out p);
        if (p == pid) {
            var c = new System.Text.StringBuilder(100); GetClassName(h, c, 100);
            o.AppendLine(h + " " + c + " visible=" + IsWindowVisible(h) + " minimized=" + IsIconic(h) + " hung=" + IsHungAppWindow(h));
        }
        return true;
    }, IntPtr.Zero);
    return o.ToString();
}
'@

$seed = Join-Path ([IO.Path]::GetTempPath()) "seed-meetings.py"
@'
import os, sqlite3, sys, time
data = sys.argv[1]
db = sqlite3.connect(os.path.join(data, "meetings.db"), timeout=20)
# "new" is processed at startup; "old" is what v0.2.0 left behind.
# "new" is long, so that it is still being archived when the window is minimized.
for mid, status, lines in (("new", "transcribing", 4000), ("old", "done", 41)):
    folder = os.path.join(data, "meetings", mid)
    os.makedirs(folder)
    db.execute("INSERT INTO meetings (id,title,started_at,duration_ms,status,folder) VALUES (?,?,?,840000,?,?)",
               (mid, mid, int(time.time() * 1000), status, folder))
    for i in range(lines):
        text = f"第{i}句，我们下周三之前完成测试。"
        db.execute("INSERT INTO segments (meeting_id,line_no,track_kind,start_ms,end_ms,lang,text_raw,text_final) VALUES (?,?,'mic',?,?,'zh',?,?)",
                   (mid, i, i * 20000, i * 20000 + 5000, text, text))
db.commit()
'@ | Set-Content -Encoding utf8 $seed

function Wait-For([scriptblock]$Done, [int]$Seconds) {
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) { if (& $Done) { return $true }; Start-Sleep -Milliseconds 20 }
    return $false
}
function Start-App {
    $p = Start-Process -FilePath $Exe -PassThru
    if (-not (Wait-For { $p.Refresh(); $p.HasExited -or $p.MainWindowHandle -ne 0 } 60) -or $p.HasExited) { throw "no window" }
    $p
}
function Stop-App($p) {
    if (-not $p.HasExited) { $p.Kill($true); [void]$p.WaitForExit(10000) }
    Start-Sleep 2 # WebView2 lets go of its files
}

$failed = @()
foreach ($mode in "minimized", "foreground") {
    Write-Host "$mode window..."
    $p = Start-App
    try {
        if (-not (Wait-For { Test-Path (Join-Path $data "meetings.db") } 30)) { throw "no database" }
        Start-Sleep 5
    } finally { Stop-App $p }
    python $seed $data
    if ($LASTEXITCODE) { throw "seeding failed" }

    $p = Start-App
    try {
        $w = $p.MainWindowHandle
        Start-Sleep 2
        $p.Refresh()
        $w = $p.MainWindowHandle
        Write-Host ([W.U]::Describe($p.Id))
        if ($mode -eq "minimized") { [void][W.U]::ShowWindow($w, 6) }
        $files = "new", "old" | ForEach-Object { Join-Path $data "meetings\$_\transcript.txt" }
        foreach ($f in $files) {
            if (-not (Wait-For { Test-Path $f } 20)) { $failed += "${mode}: $f was not written" }
        }
        $log = Join-Path $data "logs\app.log"
        [void](Wait-For { (Test-Path $log) -and (Get-Content -Raw $log).Contains("archive of new: finished") } 30)
        Start-Sleep 2 # the log looks at the window once a second
        if ($mode -eq "minimized") {
            if (-not [W.U]::IsIconic($w)) { $failed += "${mode}: the window was not minimized" }
            [void][W.U]::ShowWindow($w, 9)
        }
        Write-Host "archived; checking the window"
        # Responding waits up to 5 s for the window's thread.
        foreach ($i in 1..5) {
            $p.Refresh()
            if (-not $p.Responding) { $failed += "${mode}: the window does not respond"; break }
            Start-Sleep 1
        }
        # The event loop still works: closing the window ends the app.
        [void]$p.CloseMainWindow()
        if (-not $p.WaitForExit(10000)) {
            $failed += "${mode}: the window does not close"
            Write-Host ([W.U]::Describe($p.Id))
        }
    } finally { Stop-App $p }

    if (Test-Path $log) {
        Write-Host "--- $mode"; Get-Content -Encoding utf8 $log | Write-Host
        $text = Get-Content -Raw $log
        $want = @("archive of new: finished", "archive of old: finished")
        if ($mode -eq "minimized") { $want += "window minimized", "window restored" }
        foreach ($s in $want) { if (-not $text.Contains($s)) { $failed += "${mode}: '$s' is not in the log" } }
        if ($mode -eq "minimized" -and $text.IndexOf("window minimized") -gt $text.IndexOf("archive of new: finished")) {
            $failed += "${mode}: archived before the window was minimized"
        }
    } else { $failed += "${mode}: no log file" }
    Remove-Item -Recurse -Force $data
}
if ($failed) { $failed | ForEach-Object { Write-Host "FAILED $_" }; exit 1 }
Write-Host "Archive check passed"
