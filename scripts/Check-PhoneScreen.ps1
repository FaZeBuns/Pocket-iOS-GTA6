# Check that the virtual iPhone draws into the game's shared memory.
# Run it while Pocket-iOS runs and the phone is awake. The memory only exists when
# Pocket-iOS started the phone: it sets REIMS_VGPU_SHM=1. A phone started by hand
# with vphone.cmd has no shared memory.
#   double-click scripts\Check-PhoneScreen.cmd
#   or: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\Check-PhoneScreen.ps1
# It saves one frame as a PNG, so you can look at the screen that the game sees.
# The layout is from patches/reims-vgpu-shm.patch (ShmPresenter): magic, width,
# height and a frame counter in the first 16 bytes, BGRA pixels from byte 64.
param(
    [string]$Out = (Join-Path ([Environment]::GetFolderPath('Desktop')) 'phone-screen.png'),
    [int]$WaitSeconds = 3
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$name = 'Local\GTA6_VPhone_FB'
$magicWanted = [uint32]0x56504846   # 'FHPV'
$total = 64 + (1024 * 2048 * 4)

try { $map = [IO.MemoryMappedFiles.MemoryMappedFile]::OpenExisting($name) }
catch {
    Write-Host "NOT RUNNING: the shared memory $name does not exist."
    Write-Host 'Start Pocket-iOS, open the phone in the game, and run this again.'
    exit 1
}
try {
    $view = $map.CreateViewAccessor(0, $total)
    $magic = $view.ReadUInt32(0)
    $w = $view.ReadUInt32(4)
    $h = $view.ReadUInt32(8)
    $frames1 = $view.ReadUInt32(12)
    if ($magic -ne $magicWanted) {
        Write-Host ("BAD HEADER: the first 4 bytes are 0x{0:X8}, not 'FHPV'." -f $magic)
        exit 1
    }
    if ($w -lt 1 -or $h -lt 1 -or $w -gt 1024 -or $h -gt 2048) {
        Write-Host "WAITING: the size is $w x $h."
        exit 1
    }
    Start-Sleep -Seconds $WaitSeconds
    $frames2 = $view.ReadUInt32(12)
    $live = ($frames2 -gt $frames1)
    $pixels = New-Object byte[] ([int]($w * $h * 4))
    # Marshal.Copy, not ReadArray: PowerShell 5.1 cannot call that generic method.
    $start = [IntPtr]::Add($view.SafeMemoryMappedViewHandle.DangerousGetHandle(), 64)
    [Runtime.InteropServices.Marshal]::Copy($start, $pixels, 0, $pixels.Length)
    $bmp = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $rect = New-Object Drawing.Rectangle 0, 0, $w, $h
    $bits = $bmp.LockBits($rect, [Drawing.Imaging.ImageLockMode]::WriteOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    [Runtime.InteropServices.Marshal]::Copy($pixels, 0, $bits.Scan0, $pixels.Length)
    $bmp.UnlockBits($bits)
    $bmp.Save($Out, [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    if ($live) {
        Write-Host ("LIVE: {0} x {1}, frames {2} -> {3} in {4} s." -f $w, $h, $frames1, $frames2, $WaitSeconds)
        Write-Host "PNG: $Out"
        exit 0
    }
    if ($frames1 -gt 0) {
        Write-Host ("NO NEW FRAMES: {0} x {1}, the frame counter stayed at {2} for {3} s." -f $w, $h, $frames2, $WaitSeconds)
        Write-Host 'The phone may be idle on a still screen. Look at the PNG.'
        Write-Host "PNG: $Out"
        exit 2
    }
    Write-Host ("NO FRAMES YET: {0} x {1}, frame counter 0." -f $w, $h)
    Write-Host "PNG: $Out  (the picture can be empty)"
    exit 2
} finally {
    if ($view) { $view.Dispose() }
    $map.Dispose()
}
