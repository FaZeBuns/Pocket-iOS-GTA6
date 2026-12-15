# Check GitHub for a new vphone-windows tag, apply it to the installed Pocket-iOS,
# then start the phone and GTA VI so a person can test them.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\Update-Vphone.ps1
#   ... -NoUpdate     (only start the game, do not check GitHub)
#   ... -NoLaunch     (only check and apply, do not start the game)
#
# The first vphone-windows tag holds one file this script needs: our patch in
# Pocket-iOS-GTA6\patches. The script lives on the PC that builds Pocket-iOS.
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot),
    [string]$Repo = (Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'vphone-windows'),
    [string]$Patch = '',
    [switch]$NoUpdate,
    [switch]$NoLaunch
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Upd {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern void SwitchToThisWindow(IntPtr h, bool alt);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
}
'@
function Say([string]$kind, [string]$text) { Write-Output ("[{0}] {1}" -f $kind, $text) }
function Press([int]$scan, [int]$flags = 0) {
    [Upd]::keybd_event(0, [byte]$scan, [uint32](8 -bor $flags), [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 70
    [Upd]::keybd_event(0, [byte]$scan, [uint32](8 -bor $flags -bor 2), [UIntPtr]::Zero)
}
function Stop-Pocket {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'SilentlyContinue'
    & taskkill.exe /IM larp.exe /F 2>&1 | Out-Null
    $stop = Join-Path $app 'vphone.cmd'
    if (Test-Path -LiteralPath $stop) { & cmd.exe /C $stop -VM $vm -Stop 2>&1 | Out-Null }
    $ErrorActionPreference = $old
    Start-Sleep -Seconds 2
}
function Run-Git([string[]]$gitArgs) {
    # git writes normal messages to stderr. With Stop that becomes a terminating
    # error, so run it with Continue and keep the exit code.
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $out = & git -C $Repo @gitArgs 2>&1
    $code = $LASTEXITCODE
    $ErrorActionPreference = $old
    $script:gitOut = @($out | ForEach-Object { $_.ToString() })
    return $code
}
function Newest-Tag {
    if ((Run-Git @('ls-remote', '--tags', '--refs', 'origin')) -ne 0) { throw "git ls-remote failed in $Repo" }
    $tags = @($script:gitOut | ForEach-Object { ($_ -split "`t")[1] -replace '^refs/tags/', '' } |
        Where-Object { $_ -match '^v\d+\.\d+\.\d+$' })
    if (-not $tags.Count) { throw 'No version tags found on GitHub.' }
    $tags | Sort-Object { [version]($_ -replace '^v', '') } | Select-Object -Last 1
}

$root = (Resolve-Path -LiteralPath $Root).Path
$app = Join-Path $root 'vphone-runtime\app'
$ini = Join-Path $root 'pocket-ios.config.ini'
foreach ($p in @((Join-Path $app 'VERSION'), (Join-Path $app 'vphone.ps1'), $ini, (Join-Path $Repo '.git'))) {
    if (-not (Test-Path -LiteralPath $p)) { Say 'FAIL' "Missing $p"; exit 1 }
}
if (-not $Patch) { $Patch = Join-Path (Split-Path -Parent $Repo) 'Pocket-iOS-GTA6\patches\pocket-ios-vphone-app.patch' }
$installed = (Get-Content -LiteralPath (Join-Path $app 'VERSION') -Raw).Trim()
Say 'INFO' "Installed vphone: $installed"

$cfg = @{}
foreach ($line in Get-Content -LiteralPath $ini) {
    $i = $line.IndexOf('=')
    if ($i -gt 0) { $cfg[$line.Substring(0, $i).Trim()] = $line.Substring($i + 1).Trim() }
}
$gameDir = $cfg['GAME_DIR']; $larpDir = $cfg['LARP_DIR']
$vm = $cfg['VPHONE_VM']; $save = $cfg['PHONE_SAVE']

if (-not $NoUpdate) {
    Say 'INFO' 'Checking GitHub for a new vphone-windows tag...'
    $newest = Newest-Tag
    Say 'INFO' "Newest tag on GitHub: $newest"
    if (([version]($newest -replace '^v', '')) -le ([version]($installed -replace '^v', ''))) {
        Say 'OK' "Already newest ($installed). Nothing to apply."
    } else {
        Say 'INFO' "New tag $newest. Getting it from GitHub. The game keeps running."
        if ((Run-Git @('fetch', '--tags', '--quiet', 'origin')) -ne 0) {
            Say 'FAIL' 'git fetch failed. Check the network.'
            $script:gitOut | ForEach-Object { Write-Output "  $_" }
            exit 1
        }
        $stashed = $false
        if (((Run-Git @('status', '--porcelain')) -eq 0) -and $script:gitOut.Count) {
            Say 'INFO' 'Saving the local vphone edits.'
            if ((Run-Git @('stash', 'push', '-m', "Update-Vphone $installed")) -ne 0) {
                Say 'FAIL' 'git stash failed.'
                $script:gitOut | ForEach-Object { Write-Output "  $_" }
                exit 1
            }
            $stashed = $true
        }
        if ((Run-Git @('checkout', $newest)) -ne 0) {
            Say 'FAIL' "git checkout $newest failed."
            $script:gitOut | ForEach-Object { Write-Output "  $_" }
            if ($stashed) { Write-Output '  The saved edits are in git stash (git stash pop).' }
            exit 1
        }
        Say 'INFO' "Applying the Pocket-iOS patch to $newest."
        if ((Run-Git @('apply', '--3way', $Patch)) -ne 0) {
            Say 'FAIL' 'The patch did not apply. Fix it by hand, then run this file again.'
            $script:gitOut | ForEach-Object { Write-Output "  $_" }
            if ($stashed) { Write-Output '  The saved edits are in git stash.' }
            exit 1
        }
        if ($stashed) {
            [void](Run-Git @('stash', 'drop', 'stash@{0}'))
            Say 'INFO' 'Dropped the saved copy; the patch now holds the edits.'
        }
        $changed = @()
        if ((Run-Git @('diff', '--name-only', "v$installed..$newest", '--', 'external/')) -eq 0) {
            $changed = $script:gitOut
        }
        if ($changed.Count) {
            Say 'FAIL' "The emulator source changed in $newest. Rebuild it first (docs\BUILD-VPHONE.md), then run this file again."
            $changed | ForEach-Object { Write-Output "  $_" }
            exit 2
        }
        Say 'INFO' 'The emulator source did not change, so the installed exe stays correct.'
        Get-ChildItem -LiteralPath (Join-Path $Repo 'app') -File | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $app $_.Name) -Force
        }
        $controls = Join-Path $Repo 'app\controls'
        if (Test-Path -LiteralPath $controls) {
            Copy-Item -LiteralPath $controls -Destination $app -Recurse -Force
        }
        $patchFile = Join-Path $app 'POCKET-PATCH.txt'
        if (Test-Path -LiteralPath $patchFile) {
            $text = Get-Content -LiteralPath $patchFile -Raw
            $text = $text -replace 'the v\d+\.\d+\.\d+ release files', "the $newest release files"
            Set-Content -LiteralPath $patchFile -Value $text -NoNewline
        }
        Say 'OK' "Applied $newest to $app"
    }
}

if ($NoLaunch) { Say 'DONE' 'Update check finished.'; exit 0 }

Say 'INFO' 'Starting the phone and GTA VI so you can test.'
Stop-Pocket
$env:REIMS_VGPU_SHM = '1'
Start-Process powershell.exe -ArgumentList @('-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File',
    (Join-Path $app 'vphone.ps1'), '-VM', $vm, '-NoBar') -WindowStyle Hidden | Out-Null
$prewarm = Join-Path $root 'scripts\prewarm_pocket_ios.py'
$vphoned = Join-Path $app 'vphoned.py'
if ((Test-Path $prewarm) -and (Test-Path $vphoned)) {
    foreach ($py in @('pythonw.exe', 'python.exe')) {
        try { Start-Process $py -ArgumentList @($prewarm, '--vphoned', $vphoned) -WindowStyle Hidden | Out-Null; break } catch { }
    }
}
$gameExe = Join-Path $gameDir 'game_scarlett_master.exe'
$env:LARP_GAME_DIR = $gameDir
$env:LARP_SHADER_REPLACE = Join-Path $larpDir 'shader-replace'
$env:LARP_DLSS_PATH = Join-Path $larpDir 'dlss'
$env:LARP_FSR_PATH = Join-Path $larpDir 'fsr'
$env:LARP_FRAME_RATE = '60'; $env:LARP_DS_TRIGGERS = '1'
$env:LARP_PROMPTS = 'auto'; $env:LARP_TRAINER = '0'; $env:LARP_D3D12_DRED = '1'
$env:VICTORY_PHONE_SAVE = $save
$env:LARP_DATA_DIR = Join-Path $root 'data'
$env:POCKET_IOS_RUNTIME_DIR = $app
$env:POCKET_IOS_VM_DIR = $vm
$env:POCKET_IOS_VPHONE_APP = $app
$env:POCKET_IOS_VPHONE_VM = $vm
$env:POCKET_IOS_NOTIFY = Join-Path $root 'ios_notifications.txt'
$larp = Join-Path $larpDir 'larp.exe'
$larpArgs = @('run', $gameExe, '--console', 'series-x', '--execute', '--', '-skipToIIS')
$gameUp = $false
for ($i = 1; $i -le 3; $i++) {
    $proc = Start-Process $larp -ArgumentList $larpArgs -PassThru
    Say 'INFO' "larp.exe pid $($proc.Id), try $i."
    $deadline = (Get-Date).AddSeconds(90)
    while ((Get-Date) -lt $deadline) {
        $p = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
        if (-not $p) { break }
        if ($p.MainWindowHandle -ne 0) { break }
        Start-Sleep -Milliseconds 500
    }
    Start-Sleep -Seconds 12
    if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) {
        Say 'INFO' "larp.exe $($proc.Id) stopped at start. Trying again."
        Start-Sleep -Seconds 2
        continue
    }
    $hwnd = (Get-Process -Id $proc.Id).MainWindowHandle
    [void][Upd]::SwitchToThisWindow($hwnd, $true)
    [void][Upd]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 500
    Say 'INFO' 'Passing the account picker (Space and Enter, 10 s).'
    for ($k = 0; $k -lt 30; $k++) { Press 0x39; Start-Sleep -Milliseconds 250; Press 0x1C; Start-Sleep -Milliseconds 250 }
    Say 'INFO' 'Waiting 60 s for the world.'
    Start-Sleep -Seconds 60
    if (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue) { $gameUp = $true; break }
    Say 'INFO' "larp.exe $($proc.Id) stopped before the world. Trying again."
    Start-Sleep -Seconds 2
}
if (-not $gameUp) {
    Say 'FAIL' 'GTA VI stopped before the world 3 times. Look at the Windows event log for larp.exe.'
    exit 2
}
$check = Join-Path $root 'scripts\Check-PhoneScreen.ps1'
$live = $false
for ($i = 0; $i -lt 15; $i++) {
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $check -Out (Join-Path $env:TEMP 'vphone-update-screen.png') -WaitSeconds 2 | Out-Null
    if ($LASTEXITCODE -eq 0) { $live = $true; break }
    Start-Sleep -Seconds 4
}
Say 'INFO' "Phone screen live: $live"
Say 'DONE' 'The game is open. Press Up Arrow, then open the POCKET-IOS icon.'
Write-Output 'If the phone does not come out, wait one minute and press Up Arrow again.'
