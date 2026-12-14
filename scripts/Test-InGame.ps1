# End-to-end test for a Pocket-iOS runtime: start the headless iPhone, start GTA VI
# with the phone mod, get past the account picker, take the phone out, and check
# that the iOS screen is live. Saves screenshots so a person can look at them.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\Test-InGame.ps1
#   ... -SkipLaunch           (use a game that is already open)
#   ... -KeepRunning          (do not stop the game and the phone at the end)
#   ... -OutDir C:\temp\test  (where the PNGs go)
#
# Exit codes: 0 = pass, 1 = setup problem, 2 = the game or the phone failed,
# 3 = the screen is not live.
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot),
    [int]$BootSeconds = 70,
    [int]$PickerSeconds = 10,
    [switch]$SkipLaunch,
    [switch]$KeepRunning,
    [string]$OutDir = (Join-Path $env:TEMP 'pocket-ios-test')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
trap { Write-Output ('TRAP: ' + $_.Exception.Message + ' @ ' + $_.InvocationInfo.PositionMessage); exit 9 }
$script:fail = 0
function Say([string]$kind, [string]$text) {
    $stamp = (Get-Date).ToString('HH:mm:ss')
    Write-Output ("[{0}] {1} {2}" -f $stamp, $kind, $text)
    if ($kind -eq 'FAIL') { $script:fail++ }
}
function Stop-Game {
    # taskkill writes "not found" to stderr; that is fine here, it is only a cleanup.
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'SilentlyContinue'
    & taskkill.exe /IM larp.exe /F 2>&1 | Out-Null
    $ErrorActionPreference = $old
}

$root = (Resolve-Path -LiteralPath $Root).Path
$ini = Join-Path $root 'pocket-ios.config.ini'
if (-not (Test-Path -LiteralPath $ini)) {
    Say 'FAIL' "No config at $ini. Set up Pocket-iOS first."
    exit 1
}
$cfg = @{}
foreach ($line in Get-Content -LiteralPath $ini) {
    $i = $line.IndexOf('=')
    if ($i -gt 0) { $cfg[$line.Substring(0, $i).Trim()] = $line.Substring($i + 1).Trim() }
}
$gameDir = $cfg['GAME_DIR']; $larpDir = $cfg['LARP_DIR']
$app = $cfg['VPHONE_APP']; $vm = $cfg['VPHONE_VM']
$save = $cfg['PHONE_SAVE']
foreach ($pair in @(@('GAME_DIR', (Join-Path $gameDir 'game_scarlett_master.exe')),
        @('LARP_DIR', (Join-Path $larpDir 'larp.exe')),
        @('VPHONE_APP', (Join-Path $app 'vphone.ps1')),
        @('VPHONE_VM', (Join-Path $vm 'Disk.img')))) {
    if (-not (Test-Path -LiteralPath $pair[1])) {
        Say 'FAIL' "$($pair[0]) is not set up: $($pair[1]) is missing."
        exit 1
    }
}
if (-not (Test-Path -LiteralPath $OutDir)) { New-Item -ItemType Directory -Path $OutDir | Out-Null }
Say 'INFO' "Pocket-iOS at $root"
Say 'INFO' "phone runtime $app"
Say 'INFO' "phone folder  $vm"
Say 'INFO' "screenshots   $OutDir"

if (-not $SkipLaunch) {
    Stop-Game
    Say 'INFO' 'Starting the headless iPhone (shared memory on).'
    $env:REIMS_VGPU_SHM = '1'
    $phoneArgs = @('-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File',
        (Join-Path $app 'vphone.ps1'), '-VM', $vm, '-NoBar')
    $phone = Start-Process powershell.exe -ArgumentList $phoneArgs -WindowStyle Hidden -PassThru
    $prewarm = Join-Path $root 'scripts\prewarm_pocket_ios.py'
    $vphoned = Join-Path $app 'vphoned.py'
    if ((Test-Path $prewarm) -and (Test-Path $vphoned)) {
        foreach ($py in @('pythonw.exe', 'python.exe')) {
            try {
                Start-Process $py -ArgumentList @($prewarm, '--vphoned', $vphoned) -WindowStyle Hidden | Out-Null
                break
            } catch { }
        }
    }
    Say 'INFO' 'Starting GTA VI through larp.exe.'
    $gameExe = Join-Path $gameDir 'game_scarlett_master.exe'
    $story = Join-Path $root 'data'
    $notify = Join-Path $root 'ios_notifications.txt'
    $env:LARP_GAME_DIR = $gameDir
    $env:LARP_SHADER_REPLACE = Join-Path $larpDir 'shader-replace'
    $env:LARP_DLSS_PATH = Join-Path $larpDir 'dlss'
    $env:LARP_FSR_PATH = Join-Path $larpDir 'fsr'
    $env:LARP_FRAME_RATE = '60'; $env:LARP_DS_TRIGGERS = '1'
    $env:LARP_PROMPTS = 'auto'; $env:LARP_TRAINER = '0'; $env:LARP_D3D12_DRED = '1'
    $env:VICTORY_PHONE_SAVE = $save
    $env:LARP_DATA_DIR = $story
    $env:POCKET_IOS_RUNTIME_DIR = $app
    $env:POCKET_IOS_VM_DIR = $vm
    $env:POCKET_IOS_VPHONE_APP = $app
    $env:POCKET_IOS_VPHONE_VM = $vm
    $env:POCKET_IOS_NOTIFY = $notify
    $larpArgs = @('run', $gameExe, '--console', 'series-x', '--execute', '--', '-skipToIIS')
    $game = Start-Process (Join-Path $larpDir 'larp.exe') -ArgumentList $larpArgs -PassThru
    Say 'INFO' "larp.exe pid $($game.Id). Waiting for its window."

    $hwnd = [IntPtr]::Zero
    $deadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $deadline) {
        $p = Get-Process -Id $game.Id -ErrorAction SilentlyContinue
        if (-not $p) { break }
        if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $hwnd = $p.MainWindowHandle; break }
        Start-Sleep -Milliseconds 500
    }
    if ($hwnd -eq [IntPtr]::Zero) {
        Say 'FAIL' 'GTA VI did not open a window in 120 s.'
        Say 'INFO' "Look at $root\pocket-ios.log"
        if (-not $KeepRunning) { Stop-Game }
        exit 2
    }
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PocketTestWin {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern void SwitchToThisWindow(IntPtr h, bool alt);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
}
'@
    # Send hardware scan codes: the game reads the keyboard like a real one.
    function Press([int]$scan, [int]$flags = 0, [int]$holdMs = 70) {
        [PocketTestWin]::keybd_event(0, [byte]$scan, [uint32](8 -bor $flags), [UIntPtr]::Zero)
        Start-Sleep -Milliseconds $holdMs
        [PocketTestWin]::keybd_event(0, [byte]$scan, [uint32](8 -bor $flags -bor 2), [UIntPtr]::Zero)
    }
    [void][PocketTestWin]::SwitchToThisWindow($hwnd, $true)
    [void][PocketTestWin]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 500
    Say 'INFO' "Skipping the account picker: Space and Enter for $PickerSeconds s."
    $until = (Get-Date).AddSeconds($PickerSeconds)
    $n = 0
    while ((Get-Date) -lt $until) {
        if ($n % 2 -eq 0) { Press 0x39 } else { Press 0x1C }
        $n++
        Start-Sleep -Milliseconds 300
    }
    Say 'INFO' "Waiting $BootSeconds s for the world."
    Start-Sleep -Seconds $BootSeconds
    if (-not (Get-Process -Id $game.Id -ErrorAction SilentlyContinue)) {
        Say 'FAIL' 'GTA VI stopped before the world loaded.'
        Say 'INFO' "Look at $root\pocket-ios.log"
        if (-not $KeepRunning) { Stop-Game }
        exit 2
    }
    # The mod needs the phone awake before Up does anything: wait for live frames.
    $check = Join-Path $root 'scripts\Check-PhoneScreen.ps1'
    $ready = $false
    $deadline = (Get-Date).AddSeconds(180)
    while ((Get-Date) -lt $deadline) {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Out (Join-Path $OutDir 'phone-ready.png') -WaitSeconds 1 | Out-Null
        if ($LASTEXITCODE -eq 0) {
            Start-Sleep -Seconds 5
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Out (Join-Path $OutDir 'phone-ready.png') -WaitSeconds 1 | Out-Null
            if ($LASTEXITCODE -eq 0) { $ready = $true; break }
        }
        Start-Sleep -Seconds 3
    }
    if ($ready) { Say 'INFO' 'The phone is awake.' }
    else { Say 'FAIL' 'The phone did not wake up in 180 s. Up Arrow may do nothing.' }
    [void][PocketTestWin]::SwitchToThisWindow($hwnd, $true)
    [void][PocketTestWin]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 400
    Say 'INFO' 'Pressing Up Arrow to take out the phone.'
    $before = Join-Path $OutDir 'before-phone.png'
    $screen0 = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $b0 = New-Object Drawing.Bitmap $screen0.Width, $screen0.Height
    $g0 = [Drawing.Graphics]::FromImage($b0)
    $g0.CopyFromScreen($screen0.Left, $screen0.Top, 0, 0, $b0.Size)
    $b0.Save($before, [Drawing.Imaging.ImageFormat]::Png)
    $b0.Dispose(); $g0.Dispose()
    Press 0x48 1 120
    Start-Sleep -Seconds 3
}

# Screenshot of the game window, then the iPhone's own frame from shared memory.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
if ($SkipLaunch) {
    $win = Get-Process larp -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($win) { [void][PocketTestWin]::SetForegroundWindow($win.MainWindowHandle) }
}
$shot = Join-Path $OutDir 'game-with-phone.png'
$screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp = New-Object Drawing.Bitmap $screen.Width, $screen.Height
$g = [Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($screen.Left, $screen.Top, 0, 0, $bmp.Size)
$bmp.Save($shot, [Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose(); $g.Dispose()
Say 'INFO' "Game screenshot: $shot"
# The 3D phone covers the right half. Compare it with the picture from before Up:
# a big change there means the phone came out.
if (-not $SkipLaunch) {
    $before = Join-Path $OutDir 'before-phone.png'
    if ((Test-Path -LiteralPath $before) -and (Test-Path -LiteralPath $shot)) {
        $beforeBmp = [Drawing.Bitmap]::FromFile($before)
        $newBmp = [Drawing.Bitmap]::FromFile($shot)
        $x0 = [int]($beforeBmp.Width * 0.55)
        $changed = 0; $total = 0
        for ($y = 0; $y -lt $beforeBmp.Height; $y += 6) {
            for ($x = $x0; $x -lt $beforeBmp.Width; $x += 6) {
                $total++
                $a = $beforeBmp.GetPixel($x, $y); $b = $newBmp.GetPixel($x, $y)
                if ([Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B) -gt 60) { $changed++ }
            }
        }
        $beforeBmp.Dispose(); $newBmp.Dispose()
        $pct = if ($total -gt 0) { [Math]::Round(100.0 * $changed / $total, 1) } else { 0 }
        if ($pct -ge 4) {
            Say 'OK' "The phone is in the game picture (right half changed $pct percent)."
        } else {
            Say 'FAIL' "The phone is not in the game picture (right half changed $pct percent). Look at $shot."
        }
    }
}

$phoneShot = Join-Path $OutDir 'phone-screen.png'
$check = Join-Path $root 'scripts\Check-PhoneScreen.ps1'
$code = 1
if (Test-Path -LiteralPath $check) {
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Out $phoneShot | ForEach-Object { Write-Output "  $_" }
    $code = $LASTEXITCODE
} else {
    Say 'FAIL' "Missing $check"
}
if ($code -eq 0) {
    Say 'OK' "The iPhone screen is live. PNG: $phoneShot"
} else {
    Say 'FAIL' "The iPhone screen is not live (check exit $code). Look at $phoneShot and $shot."
}

if (-not $KeepRunning) {
    Say 'INFO' 'Stopping the game and the phone.'
    Stop-Game
    $stopCmd = Join-Path $app 'vphone.cmd'
    if (Test-Path -LiteralPath $stopCmd) {
        $old = $ErrorActionPreference
        $ErrorActionPreference = 'SilentlyContinue'
        & cmd.exe /C $stopCmd -VM $vm -Stop 2>&1 | Out-Null
        $ErrorActionPreference = $old
    }
}

if ($script:fail -eq 0) {
    Say 'PASS' 'In-game test passed.'
    exit 0
}
Say 'FAIL' 'In-game test failed.'
exit 2
