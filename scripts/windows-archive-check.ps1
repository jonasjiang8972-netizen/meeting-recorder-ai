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
'@

$seed = Join-Path ([IO.Path]::GetTempPath()) "seed-meetings.py"
@'
import os, sqlite3, sys, time
data = sys.argv[1]
db = sqlite3.connect(os.path.join(data, "meetings.db"), timeout=20)
# "new" is processed at startup; "old" is what v0.2.0 left behind.
for mid, status in (("new", "transcribing"), ("old", "done")):
    folder = os.path.join(data, "meetings", mid)
    os.makedirs(folder)
    db.execute("INSERT INTO meetings (id,title,started_at,duration_ms,status,folder) VALUES (?,?,?,840000,?,?)",
               (mid, mid, int(time.time() * 1000), status, folder))
    for i in range(41):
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
        if ($mode -eq "minimized") { [void][W.U]::ShowWindow($w, 6) }
        $files = "new", "old" | ForEach-Object { Join-Path $data "meetings\$_\transcript.txt" }
        foreach ($f in $files) {
            if (-not (Wait-For { Test-Path $f } 20)) { $failed += "${mode}: $f was not written" }
        }
        Start-Sleep 3 # the log looks at the window once a second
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
        if (-not $p.WaitForExit(10000)) { $failed += "${mode}: the window does not close" }
    } finally { Stop-App $p }

    $log = Join-Path $data "logs\app.log"
    if (Test-Path $log) {
        Write-Host "--- $mode"; Get-Content -Encoding utf8 $log | Write-Host
        $text = Get-Content -Raw $log
        $want = @("archive of new: finished", "archive of old: finished")
        if ($mode -eq "minimized") { $want += "window minimized", "window restored" }
        foreach ($s in $want) { if (-not $text.Contains($s)) { $failed += "${mode}: '$s' is not in the log" } }
    } else { $failed += "${mode}: no log file" }
    Remove-Item -Recurse -Force $data
}
if ($failed) { $failed | ForEach-Object { Write-Host "FAILED $_" }; exit 1 }
Write-Host "Archive check passed"
