Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

# Full Explorer folder picker: search box, folders only, "Select this folder" button.
$pickerCode = @'
using System;
using System.Runtime.InteropServices;

public static class PocketFolderPicker
{
    [ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IFileOpenDialog
    {
        [PreserveSig] int Show(IntPtr parent);
        void SetFileTypes(uint cFileTypes, IntPtr rgFilterSpec);
        void SetFileTypeIndex(uint iFileType);
        void GetFileTypeIndex(out uint piFileType);
        void Advise(IntPtr pfde, out uint pdwCookie);
        void Unadvise(uint dwCookie);
        void SetOptions(uint fos);
        void GetOptions(out uint pfos);
        void SetDefaultFolder(IShellItem psi);
        void SetFolder(IShellItem psi);
        void GetFolder(out IShellItem ppsi);
        void GetCurrentSelection(out IShellItem ppsi);
        void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string pszName);
        void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string pszName);
        void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string pszTitle);
        void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string pszText);
        void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string pszLabel);
        void GetResult(out IShellItem ppsi);
        void AddPlace(IShellItem psi, int fdap);
        void SetDefaultExtension([MarshalAs(UnmanagedType.LPWStr)] string pszDefaultExtension);
        void Close(int hr);
        void SetClientGuid(ref Guid guid);
        void ClearClientData();
        void SetFilter(IntPtr pFilter);
        void GetResults(out IntPtr ppenum);
        void GetSelectedItems(out IntPtr ppsai);
    }

    [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItem
    {
        void BindToHandler(IntPtr pbc, ref Guid bhid, ref Guid riid, out IntPtr ppv);
        void GetParent(out IShellItem ppsi);
        void GetDisplayName(uint sigdnName, out IntPtr ppszName);
        void GetAttributes(uint sfgaoMask, out uint psfgaoAttribs);
        void Compare(IShellItem psi, uint hint, out int piOrder);
    }

    [ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")]
    private class FileOpenDialog { }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern int SHCreateItemFromParsingName(string path, IntPtr pbc, ref Guid riid, out IShellItem item);

    [DllImport("ole32.dll")]
    private static extern void CoTaskMemFree(IntPtr pv);

    private const uint FOS_PICKFOLDERS = 0x00000020;
    private const uint FOS_FORCEFILESYSTEM = 0x00000040;
    private const uint FOS_PATHMUSTEXIST = 0x00000008;
    private const uint SIGDN_FILESYSPATH = 0x80058000;

    public static string Show(string title, string startFolder)
    {
        var dialog = (IFileOpenDialog)new FileOpenDialog();
        uint options;
        dialog.GetOptions(out options);
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        if (!string.IsNullOrEmpty(title)) { dialog.SetTitle(title); }
        dialog.SetOkButtonLabel("Select this folder");

        if (!string.IsNullOrEmpty(startFolder) && System.IO.Directory.Exists(startFolder))
        {
            Guid iid = typeof(IShellItem).GUID;
            IShellItem start;
            if (SHCreateItemFromParsingName(startFolder, IntPtr.Zero, ref iid, out start) == 0)
            {
                dialog.SetFolder(start);
            }
        }

        if (dialog.Show(IntPtr.Zero) != 0) { return null; }
        IShellItem result;
        dialog.GetResult(out result);
        IntPtr namePtr;
        result.GetDisplayName(SIGDN_FILESYSPATH, out namePtr);
        string path = Marshal.PtrToStringUni(namePtr);
        CoTaskMemFree(namePtr);
        return path;
    }
}
'@

Add-Type -TypeDefinition $pickerCode -Language CSharp

$ink = [System.Drawing.Color]::FromArgb(9, 11, 18)
$card = [System.Drawing.Color]::FromArgb(18, 22, 33)
$line = [System.Drawing.Color]::FromArgb(38, 46, 66)
$dim = [System.Drawing.Color]::FromArgb(138, 152, 178)
$white = [System.Drawing.Color]::White
$blue = [System.Drawing.Color]::FromArgb(10, 132, 255)
$green = [System.Drawing.Color]::FromArgb(48, 209, 88)
$orange = [System.Drawing.Color]::FromArgb(255, 159, 10)
$cyan = [System.Drawing.Color]::FromArgb(90, 220, 255)

# ---------- game build selector ----------
$script:build = '__BUILD__'
if ([string]::IsNullOrWhiteSpace($script:build)) { $script:build = 'larp' }
function BuildExe($b) {
    switch ($b) {
        'neo' { return 'larp-neo.exe' }
        'vodka' { return 'vodka.exe' }
        default { return 'larp.exe' }
    }
}
function BuildName($b) {
    switch ($b) {
        'neo' { return 'LARP City Neo' }
        'vodka' { return 'VODKA (Voca)' }
        default { return 'LARP City' }
    }
}

$f = New-Object System.Windows.Forms.Form
$f.Text = 'Pocket-iOS  -  v__VER__'
$f.ClientSize = New-Object System.Drawing.Size(470, 680)
$f.StartPosition = 'CenterScreen'
$f.FormBorderStyle = 'FixedSingle'
$f.MaximizeBox = $false
$f.BackColor = $ink
$f.ForeColor = $white
$f.TopMost = $true
$f.Add_Shown({ $f.TopMost = $false; $f.Activate() })
try { $f.Icon = [System.Drawing.Icon]::ExtractAssociatedIcon('__EXE__') } catch {}

# ---------- header: wordmark, version, live clock ----------
$word = New-Object System.Windows.Forms.Label
$word.Text = 'POCKET-iOS'
$word.Font = New-Object System.Drawing.Font('Segoe UI', 15, [System.Drawing.FontStyle]::Bold)
$word.ForeColor = $white
$word.Location = New-Object System.Drawing.Point(16, 8)
$word.AutoSize = $true
$f.Controls.Add($word)

$ver = New-Object System.Windows.Forms.Label
$ver.Text = 'v__VER__  -  real iOS 27 on GTA VI'
$ver.Font = New-Object System.Drawing.Font('Segoe UI', 8.5)
$ver.ForeColor = $dim
$ver.Location = New-Object System.Drawing.Point(18, 38)
$ver.AutoSize = $true
$f.Controls.Add($ver)

$clock = New-Object System.Windows.Forms.Label
$clock.Text = (Get-Date -Format 'HH:mm')
$clock.Font = New-Object System.Drawing.Font('Segoe UI', 14, [System.Drawing.FontStyle]::Bold)
$clock.ForeColor = $cyan
$clock.Location = New-Object System.Drawing.Point(320, 8)
$clock.Size = New-Object System.Drawing.Size(134, 34)
$clock.TextAlign = 'MiddleRight'
$f.Controls.Add($clock)

# ---------- animated banner ----------
$banner = New-Object System.Windows.Forms.PictureBox
$banner.Location = New-Object System.Drawing.Point(16, 58)
$banner.Size = New-Object System.Drawing.Size(438, 104)
$banner.SizeMode = 'Zoom'
$banner.BackColor = $card
try { $banner.Image = [System.Drawing.Image]::FromFile('__BANNER__') } catch {}
$f.Controls.Add($banner)

# ---------- status pill ----------
$pill = New-Object System.Windows.Forms.Panel
$pill.Location = New-Object System.Drawing.Point(16, 172)
$pill.Size = New-Object System.Drawing.Size(438, 34)
$pill.BackColor = $card
$f.Controls.Add($pill)

$dot = New-Object System.Windows.Forms.Label
$dot.Text = [char]0x25CF
$dot.Font = New-Object System.Drawing.Font('Segoe UI', 12)
$dot.ForeColor = $orange
$dot.Location = New-Object System.Drawing.Point(10, 4)
$dot.Size = New-Object System.Drawing.Size(22, 26)
$dot.TextAlign = 'MiddleCenter'
$pill.Controls.Add($dot)

$pillText = New-Object System.Windows.Forms.Label
$pillText.Text = 'CHECKING FILES...'
$pillText.Font = New-Object System.Drawing.Font('Segoe UI', 9.5, [System.Drawing.FontStyle]::Bold)
$pillText.ForeColor = $white
$pillText.Location = New-Object System.Drawing.Point(38, 5)
$pillText.Size = New-Object System.Drawing.Size(388, 24)
$pillText.TextAlign = 'MiddleLeft'
$pill.Controls.Add($pillText)

$stepsHead = New-Object System.Windows.Forms.Label
$stepsHead.Text = 'SETUP STEPS'
$stepsHead.Font = New-Object System.Drawing.Font('Segoe UI', 8, [System.Drawing.FontStyle]::Bold)
$stepsHead.ForeColor = $dim
$stepsHead.Location = New-Object System.Drawing.Point(18, 214)
$stepsHead.AutoSize = $true
$f.Controls.Add($stepsHead)

# ---------- step cards ----------
function NewStep($y, $num, $title, $hint) {
    $p = New-Object System.Windows.Forms.Panel
    $p.Location = New-Object System.Drawing.Point(16, $y)
    $p.Size = New-Object System.Drawing.Size(438, 44)
    $p.BackColor = $card

    $n = New-Object System.Windows.Forms.Label
    $n.Text = $num
    $n.Font = New-Object System.Drawing.Font('Segoe UI', 12, [System.Drawing.FontStyle]::Bold)
    $n.ForeColor = $blue
    $n.Location = New-Object System.Drawing.Point(12, 8)
    $n.Size = New-Object System.Drawing.Size(20, 26)
    $n.TextAlign = 'MiddleCenter'
    $p.Controls.Add($n)

    $t = New-Object System.Windows.Forms.Label
    $t.Text = $title
    $t.Font = New-Object System.Drawing.Font('Segoe UI', 9.5, [System.Drawing.FontStyle]::Bold)
    $t.ForeColor = $white
    $t.Location = New-Object System.Drawing.Point(40, 5)
    $t.Size = New-Object System.Drawing.Size(248, 19)
    $p.Controls.Add($t)

    $v = New-Object System.Windows.Forms.Label
    $v.Text = $hint
    $v.Font = New-Object System.Drawing.Font('Segoe UI', 8)
    $v.ForeColor = $dim
    $v.Location = New-Object System.Drawing.Point(40, 23)
    $v.Size = New-Object System.Drawing.Size(248, 16)
    $v.AutoEllipsis = $true
    $p.Controls.Add($v)

    $s = New-Object System.Windows.Forms.Label
    $s.Text = 'MISSING'
    $s.Font = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Bold)
    $s.ForeColor = $orange
    $s.Location = New-Object System.Drawing.Point(284, 12)
    $s.Size = New-Object System.Drawing.Size(74, 20)
    $s.TextAlign = 'MiddleRight'
    $p.Controls.Add($s)

    $b = New-Object System.Windows.Forms.Button
    $b.Text = 'SET UP'
    $b.Font = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Bold)
    $b.Location = New-Object System.Drawing.Point(366, 8)
    $b.Size = New-Object System.Drawing.Size(62, 28)
    $b.FlatStyle = 'Flat'
    $b.FlatAppearance.BorderColor = $line
    $b.BackColor = [System.Drawing.Color]::FromArgb(26, 32, 48)
    $b.ForeColor = $white
    $p.Controls.Add($b)

    $f.Controls.Add($p)
    return [pscustomobject]@{ Panel = $p; Title = $t; Value = $v; Status = $s; Btn = $b; Num = $n }
}

$stepGame = NewStep 236 '1' 'GTA VI game folder' 'not set'
$stepVm = NewStep 288 '2' 'Virtual iPhone (Disk.img)' 'not set'
$stepApp = NewStep 340 '3' 'Apps (.ipa)' 'none yet'
$stepPy = NewStep 392 '4' 'Python 3' 'not found'

$bApp = New-Object System.Windows.Forms.Button
$bApp.Text = '+ IPA'
$bApp.Font = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Bold)
$bApp.Location = New-Object System.Drawing.Point(374, 8)
$bApp.Size = New-Object System.Drawing.Size(54, 28)
$bApp.FlatStyle = 'Flat'
$bApp.FlatAppearance.BorderSize = 0
$bApp.BackColor = [System.Drawing.Color]::FromArgb(60, 44, 150)
$bApp.ForeColor = $white
$f.Controls.Add($bApp)
$bApp.Parent = $stepApp.Panel
$stepApp.Btn.Visible = $false

# hidden path holders keep the same data flow as before
$tbGame = New-Object System.Windows.Forms.TextBox
$tbGame.Text = '__GAME__'
$tbGame.Visible = $false
$f.Controls.Add($tbGame)

$tbVm = New-Object System.Windows.Forms.TextBox
$tbVm.Text = '__VM__'
$tbVm.Visible = $false
$f.Controls.Add($tbVm)

$script:droppedIpas = @()
$script:droppedCount = __DROPPED__
$script:queueCount = __QUEUE_COUNT__
$script:skipInstall = $false
$script:pyOk = ('__PYOK__' -eq 'TRUE')
$script:pyVer = '__PYVER__'

# ---------- game build row ----------
$buildHead = New-Object System.Windows.Forms.Label
$buildHead.Text = 'GAME BUILD'
$buildHead.Font = New-Object System.Drawing.Font('Segoe UI', 8, [System.Drawing.FontStyle]::Bold)
$buildHead.ForeColor = $dim
$buildHead.Location = New-Object System.Drawing.Point(18, 448)
$buildHead.AutoSize = $true
$f.Controls.Add($buildHead)

$cbBuild = New-Object System.Windows.Forms.ComboBox
$cbBuild.DropDownStyle = 'DropDownList'
$cbBuild.Font = New-Object System.Drawing.Font('Segoe UI', 9)
$cbBuild.Location = New-Object System.Drawing.Point(100, 444)
$cbBuild.Size = New-Object System.Drawing.Size(354, 26)
[void]$cbBuild.Items.Add('LARP City')
[void]$cbBuild.Items.Add('LARP City Neo')
[void]$cbBuild.Items.Add('VODKA (Voca)')
$cbBuild.SelectedIndex = 0
if ($script:build -eq 'neo') { $cbBuild.SelectedIndex = 1 }
if ($script:build -eq 'vodka') { $cbBuild.SelectedIndex = 2 }
$cbBuild.Add_SelectedIndexChanged({
    $script:build = switch ($cbBuild.SelectedIndex) { 1 { 'neo' } 2 { 'vodka' } default { 'larp' } }
    RefreshStatus
})
$f.Controls.Add($cbBuild)

# ---------- small link buttons ----------
function NewLink($text, $x) {
    $b = New-Object System.Windows.Forms.Button
    $b.Text = $text
    $b.Font = New-Object System.Drawing.Font('Segoe UI', 7.5)
    $b.Location = New-Object System.Drawing.Point($x, 474)
    $b.Size = New-Object System.Drawing.Size(72, 26)
    $b.FlatStyle = 'Flat'
    $b.FlatAppearance.BorderColor = $line
    $b.BackColor = [System.Drawing.Color]::FromArgb(22, 27, 40)
    $b.ForeColor = [System.Drawing.Color]::FromArgb(200, 214, 236)
    $f.Controls.Add($b)
    return $b
}

$lnkGuide = NewLink 'Setup Guide' 16
$lnkIpa = NewLink 'IPA Folder' 89
$lnkRuntime = NewLink 'Runtime' 162
$lnkUpdates = NewLink 'Updates' 235
$lnkReleases = NewLink 'Releases' 308
$lnkRemove = NewLink 'Remove app' 381

# ---------- update card ----------
$updCard = New-Object System.Windows.Forms.Panel
$updCard.Location = New-Object System.Drawing.Point(16, 510)
$updCard.Size = New-Object System.Drawing.Size(438, 48)
$updCard.BackColor = [System.Drawing.Color]::FromArgb(46, 34, 14)
$updCard.Visible = $false
$f.Controls.Add($updCard)

$updLabel = New-Object System.Windows.Forms.Label
$updLabel.Text = 'Checking GitHub for updates...'
$updLabel.Font = New-Object System.Drawing.Font('Segoe UI', 9)
$updLabel.ForeColor = $orange
$updLabel.Location = New-Object System.Drawing.Point(12, 6)
$updLabel.Size = New-Object System.Drawing.Size(250, 36)
$updCard.Controls.Add($updLabel)

$btnUpdate = New-Object System.Windows.Forms.Button
$btnUpdate.Text = 'UPDATE NOW'
$btnUpdate.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
$btnUpdate.Location = New-Object System.Drawing.Point(272, 8)
$btnUpdate.Size = New-Object System.Drawing.Size(152, 32)
$btnUpdate.FlatStyle = 'Flat'
$btnUpdate.FlatAppearance.BorderSize = 0
$btnUpdate.BackColor = $orange
$btnUpdate.ForeColor = [System.Drawing.Color]::FromArgb(26, 16, 0)
$updCard.Controls.Add($btnUpdate)

# ---------- play ----------
$btnPlay = New-Object System.Windows.Forms.Button
$btnPlay.Text = [char]0x25B6 + '   PLAY POCKET-iOS'
$btnPlay.Font = New-Object System.Drawing.Font('Segoe UI', 13, [System.Drawing.FontStyle]::Bold)
$btnPlay.Location = New-Object System.Drawing.Point(16, 568)
$btnPlay.Size = New-Object System.Drawing.Size(438, 50)
$btnPlay.FlatStyle = 'Flat'
$btnPlay.FlatAppearance.BorderSize = 0
$btnPlay.BackColor = $blue
$btnPlay.ForeColor = $white
$f.Controls.Add($btnPlay)

$tip = New-Object System.Windows.Forms.Label
$tip.Text = 'Drag .ipa files anywhere in this window. The launcher copies them to the IPA folder and installs them. Drop a GTA VI folder or a Disk.img folder to fill a step.'
$tip.Font = New-Object System.Drawing.Font('Segoe UI', 8)
$tip.ForeColor = $dim
$tip.Location = New-Object System.Drawing.Point(18, 624)
$tip.Size = New-Object System.Drawing.Size(434, 32)
$f.Controls.Add($tip)

# ---------- install progress panel ----------
$prog = New-Object System.Windows.Forms.Panel
$prog.Location = New-Object System.Drawing.Point(16, 232)
$prog.Size = New-Object System.Drawing.Size(438, 206)
$prog.BackColor = [System.Drawing.Color]::FromArgb(14, 18, 28)
$prog.BorderStyle = 'FixedSingle'
$prog.Visible = $false
$f.Controls.Add($prog)

$progTitle = New-Object System.Windows.Forms.Label
$progTitle.Text = 'INSTALLING APPS'
$progTitle.Font = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
$progTitle.ForeColor = $cyan
$progTitle.Location = New-Object System.Drawing.Point(14, 10)
$progTitle.AutoSize = $true
$prog.Controls.Add($progTitle)

$bar = New-Object System.Windows.Forms.ProgressBar
$bar.Location = New-Object System.Drawing.Point(14, 36)
$bar.Size = New-Object System.Drawing.Size(408, 18)
$bar.Minimum = 0
$bar.Maximum = 1
$prog.Controls.Add($bar)

$progDetail = New-Object System.Windows.Forms.Label
$progDetail.Text = 'Waiting to start...'
$progDetail.Font = New-Object System.Drawing.Font('Segoe UI', 8)
$progDetail.ForeColor = [System.Drawing.Color]::FromArgb(200, 214, 236)
$progDetail.Location = New-Object System.Drawing.Point(14, 60)
$progDetail.Size = New-Object System.Drawing.Size(408, 48)
$prog.Controls.Add($progDetail)

$skipBtn = New-Object System.Windows.Forms.Button
$skipBtn.Text = 'Skip rest'
$skipBtn.Font = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Bold)
$skipBtn.Location = New-Object System.Drawing.Point(14, 116)
$skipBtn.Size = New-Object System.Drawing.Size(120, 30)
$skipBtn.FlatStyle = 'Flat'
$skipBtn.FlatAppearance.BorderColor = $line
$skipBtn.BackColor = [System.Drawing.Color]::FromArgb(24, 30, 46)
$skipBtn.ForeColor = $white
$prog.Controls.Add($skipBtn)
$skipBtn.Add_Click({ $script:skipInstall = $true })

$progNote = New-Object System.Windows.Forms.Label
$progNote.Text = 'Leave this window open. Apps install onto your phone and stay there.'
$progNote.Font = New-Object System.Drawing.Font('Segoe UI', 8)
$progNote.ForeColor = $dim
$progNote.Location = New-Object System.Drawing.Point(14, 156)
$progNote.Size = New-Object System.Drawing.Size(408, 30)
$prog.Controls.Add($progNote)

# ---------- state ----------
$script:action = 'CANCEL'
$script:newVmFolder = ''

function HasPath($p) {
    if ([string]::IsNullOrWhiteSpace($p)) { return $false }
    try { return Test-Path -LiteralPath $p } catch { return $false }
}

function HasFile($dir, $name) {
    if ([string]::IsNullOrWhiteSpace($dir)) { return $false }
    try { return Test-Path -LiteralPath (Join-Path $dir $name) } catch { return $false }
}

function SetRow($row, $ok, $value) {
    if ($ok) {
        $row.Status.Text = 'READY'
        $row.Status.ForeColor = $green
        # Done: the small ... button, for a browse or a change.
        $row.Btn.Text = '...'
        $row.Btn.BackColor = [System.Drawing.Color]::FromArgb(26, 32, 48)
        $row.Btn.ForeColor = $white
        $row.Btn.FlatAppearance.BorderSize = 1
        $row.Btn.FlatAppearance.BorderColor = $line
    } else {
        $row.Status.Text = 'MISSING'
        $row.Status.ForeColor = $orange
        # Missing: a green SET UP button, so the next thing to do is clear.
        $row.Btn.Text = 'SET UP'
        $row.Btn.BackColor = $green
        $row.Btn.ForeColor = [System.Drawing.Color]::FromArgb(6, 40, 18)
        $row.Btn.FlatAppearance.BorderSize = 0
    }
    $row.Value.Text = $value
}

function RefreshStatus() {
    $game = $tbGame.Text
    $vm = $tbVm.Text
    $gOk = HasFile $game 'game_scarlett_master.exe'
    $vOk = HasFile $vm 'Disk.img'
    $lOk = HasFile '__ROOT__' ('bin\' + (BuildExe $script:build))
    $apps = __IPA_COUNT__

    if ($gOk) { SetRow $stepGame $true $game } else { SetRow $stepGame $false 'About 350 GB. Click to pick the folder with the game' }

    $vmText = $vm
    if (-not $vOk) { $vmText = 'Needs 150 GB free. Click to browse, or SET UP to make one' }
    SetRow $stepVm $vOk $vmText
    # Phone is ready: this button moves the phone or makes a new VM.
    if ($vOk) { $stepVm.Btn.Text = 'MOVE' }

    $appText = "$apps app(s) in IPA\ folder"
    if ($script:queueCount -gt 0) { $appText = $appText + '   -   ' + $script:queueCount + ' waiting, click here to install' }
    if ($script:droppedIpas.Count -gt 0) { $appText = $appText + '  +  ' + $script:droppedIpas.Count + ' dropped' }
    if ($apps -gt 0 -or $script:droppedIpas.Count -gt 0) {
        SetRow $stepApp $true $appText
    } else {
        $stepApp.Status.Text = 'OPTIONAL'
        $stepApp.Status.ForeColor = $dim
        $stepApp.Value.Text = $appText
    }

    if ($script:pyOk) { SetRow $stepPy $true ('Python ' + $script:pyVer) } else { SetRow $stepPy $false 'Click SET UP to install Python 3' }

    $missing = 0
    if (-not $gOk) { $missing++ }
    if (-not $vOk) { $missing++ }
    if (-not $lOk) { $missing++ }
    if (-not $script:pyOk) { $missing++ }

    if (-not $lOk) {
        $pillText.Text = 'RUNTIME FILES MISSING  -  press Runtime'
        $dot.ForeColor = $orange
    } elseif ($missing -eq 0) {
        $pillText.Text = 'READY TO PLAY  -  press PLAY below'
        $dot.ForeColor = $green
    } else {
        $pillText.Text = "$missing STEP(S) LEFT  -  start at step 1"
        $dot.ForeColor = $orange
    }
}
RefreshStatus

$clockTimer = New-Object System.Windows.Forms.Timer
$clockTimer.Interval = 1000
$clockTimer.Add_Tick({
    $clock.Text = (Get-Date -Format 'HH:mm')
    if ($dot.ForeColor -eq $green) { $dot.ForeColor = [System.Drawing.Color]::FromArgb(24, 140, 64) }
    else { $dot.ForeColor = $green }
})
$clockTimer.Start()

# ---------- actions ----------
function Select-Folder($title, $start) {
    return [PocketFolderPicker]::Show($title, $start)
}

# Install every waiting .ipa with a visible progress bar in this window.
function Install-Queue {
    $apps = @()
    if (HasPath '__QUEUE__') {
        $apps += @(Get-Content -LiteralPath '__QUEUE__' | Where-Object { $_ -and (Test-Path -LiteralPath $_) })
    }
    foreach ($d in $script:droppedIpas) { if ($apps -notcontains $d) { $apps += $d } }
    if ($apps.Count -eq 0) {
        Start-Process explorer.exe (Join-Path '__ROOT__' 'IPA')
        return
    }
    if (-not (HasFile '__ROOT__' 'scripts\install_ipa.py')) {
        [System.Windows.Forms.MessageBox]::Show('The install script is missing. Press Runtime to restore the files.', 'Pocket-iOS')
        return
    }

    $py = '__PY__'
    if (-not $py) { $py = 'python' }
    $vmNow = $tbVm.Text
    if (-not (HasFile $vmNow 'Disk.img')) {
        [System.Windows.Forms.MessageBox]::Show('Set step 2 first. The installer needs the phone folder that holds Disk.img.', 'Pocket-iOS')
        return
    }
    $installScript = Join-Path '__ROOT__' 'scripts\install_ipa.py'
    $helper = Join-Path $env:TEMP 'pocket_ios_install_one.cmd'
    # The helper writes python's exit code to a file. Windows does not give the
    # launcher the exit code of a .cmd it starts, so the panel reads this file.
    $resultFile = Join-Path $env:TEMP 'pocket_ios_install_result.txt'
    $cmd = '"' + $py + '" "' + $installScript + '" --vphone-app "' + '__VPHONE_APP__' + '" --vm "' + $vmNow + '" --keep-running "%~1"'
    # %ERRORLEVEL% must be on its own line, or Windows expands it too early.
    Set-Content -LiteralPath $helper -Value @('@echo off', $cmd, ('echo %ERRORLEVEL% > "' + $resultFile + '"')) -Encoding ASCII

    $logPath = Join-Path '__ROOT__' 'pocket-ios.log'
    $outLog = Join-Path $env:TEMP 'pocket_ios_install_out.txt'
    $errLog = Join-Path $env:TEMP 'pocket_ios_install_err.txt'

    $btnPlay.Enabled = $false
    $prog.Visible = $true
    $prog.BringToFront()
    $bar.Maximum = $apps.Count
    $bar.Value = 0
    $script:skipInstall = $false
    $progNote.Text = 'Leave this window open. Apps install onto your phone and stay there.'
    $done = 0
    $failed = @()
    [System.Windows.Forms.Application]::DoEvents()

    for ($i = 0; $i -lt $apps.Count; $i++) {
        if ($script:skipInstall) { break }
        $file = $apps[$i]
        $name = Split-Path -Leaf $file
        $progTitle.Text = "INSTALLING APPS   $($i + 1)/$($apps.Count)"
        $progDetail.Text = $name + "`nStarting the phone..."
        [System.Windows.Forms.Application]::DoEvents()
        try {
            foreach ($f in @($outLog, $errLog, $resultFile)) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue }
            $p = Start-Process -FilePath $helper -ArgumentList ('"' + $file + '"') -WindowStyle Hidden -PassThru `
                -RedirectStandardOutput $outLog -RedirectStandardError $errLog
            $started = Get-Date
            $last = ''
            while (-not $p.HasExited) {
                [System.Windows.Forms.Application]::DoEvents()
                if ($script:skipInstall) {
                    try { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } catch {}
                    break
                }
                if (Test-Path -LiteralPath $outLog) {
                    try {
                        $line = @(Get-Content -LiteralPath $outLog -Tail 1 -ErrorAction SilentlyContinue)[0]
                        if ($line -and $line.Trim()) { $last = $line.Trim() }
                    } catch {}
                }
                $secs = [int]((Get-Date) - $started).TotalSeconds
                $show = $last
                if (-not $show) { $show = 'Starting the phone...' }
                $progDetail.Text = $show + "`n$secs s. Leave this window open."
                Start-Sleep -Milliseconds 250
                $p.Refresh()
            }
            $p.Refresh()
            $code = $null
            try {
                $raw = Get-Content -LiteralPath $resultFile -Raw -ErrorAction Stop
                $code = [int](($raw -replace '\s', ''))
            } catch { $code = $null }
            $outText = ''
            try { $outText = (Get-Content -LiteralPath $outLog -Raw -ErrorAction SilentlyContinue) } catch {}
            if ($code -eq 0 -or ($outText -match '(?m)^OK:')) {
                $done++
            } elseif (-not $script:skipInstall) {
                $failed += $name
                $why = $last
                $bad = [regex]::Match($outText, '(?m)^FAILED.*$')
                if ($bad.Success) { $why = $bad.Value }
                if (-not $why -and (Test-Path -LiteralPath $errLog)) {
                    try { $why = (Get-Content -LiteralPath $errLog -Tail 1 -ErrorAction SilentlyContinue) -join ' ' } catch {}
                }
                if (-not $why) { $why = 'the installer stopped without a message' }
                Add-Content -LiteralPath $logPath -Value ((Get-Date -Format s) + " install failed: $name - $why")
                $progNote.Text = 'Could not install ' + $name + '. ' + $why
            }
        } catch {
            $failed += $name
            Add-Content -LiteralPath $logPath -Value ((Get-Date -Format s) + " install error: $name - $_")
            $progNote.Text = 'Could not install ' + $name + '. ' + $_
        }
        $bar.Value = $i + 1
        $script:queueCount = [Math]::Max(0, $script:queueCount - 1)
        [System.Windows.Forms.Application]::DoEvents()
    }

    # Keep the rows in step: the set-up buttons hide once a step is ready.
    RefreshStatus
    if ($failed.Count -gt 0) {
        $progTitle.Text = "INSTALLED $done OF $($apps.Count)"
        $progDetail.Text = 'Failed: ' + ($failed -join ', ')
    } else {
        $progTitle.Text = "INSTALLED $done APP(S)"
        $progDetail.Text = 'The bar stops here when the list is done. Press PLAY when you are ready.'
        $progNote.Text = 'Leave this window open. Apps install onto your phone and stay there.'
    }
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 900
    $prog.Visible = $false
    $btnPlay.Enabled = $true
    RefreshStatus
}

# Scroll list of the apps on the phone, with a Remove button.
function Show-InstalledApps {
    $vmNow = $tbVm.Text
    if (-not (HasFile $vmNow 'Disk.img')) {
        [System.Windows.Forms.MessageBox]::Show('Set step 2 first. The phone folder must hold Disk.img.', 'Pocket-iOS')
        return
    }
    if (-not (HasFile '__ROOT__' 'scripts\uninstall_ipa.py')) {
        [System.Windows.Forms.MessageBox]::Show('The remove script is missing. Press Runtime to restore the files.', 'Pocket-iOS')
        return
    }
    $py = '__PY__'
    if (-not $py) { $py = 'python' }
    $script:remPy = $py
    $script:remVm = $vmNow
    $script:remScript = Join-Path '__ROOT__' 'scripts\uninstall_ipa.py'
    $script:remStarted = $false
    $script:remRows = @()

    $script:remOutJson = Join-Path $env:TEMP 'pocket_ios_app_list.json'
    $script:remOutErr = Join-Path $env:TEMP 'pocket_ios_app_list_err.txt'
    foreach ($f in @($script:remOutJson, $script:remOutErr)) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue }
    $helper = Join-Path $env:TEMP 'pocket_ios_list_apps.cmd'
    $cmd = '"' + $py + '" "' + $script:remScript + '" --vphone-app "' + '__VPHONE_APP__' + '" --vm "' + $vmNow + '" --list --json --keep-running'
    Set-Content -LiteralPath $helper -Value @('@echo off', $cmd) -Encoding ASCII
    $script:remProc = Start-Process -FilePath $helper -WindowStyle Hidden -PassThru `
        -RedirectStandardOutput $script:remOutJson -RedirectStandardError $script:remOutErr

    # Build the icon files in the background while the app list loads.
    $script:remIconDir = Join-Path '__ROOT__' 'cache\icons'
    $script:remIconProc = $null
    if (HasFile '__ROOT__' 'scripts\app_icons.py') {
        $iconHelper = Join-Path $env:TEMP 'pocket_ios_app_icons.cmd'
        $iconCmd = '"' + $py + '" "' + (Join-Path '__ROOT__' 'scripts\app_icons.py') + '" --ipa "' + (Join-Path '__ROOT__' 'IPA') + '" --out "' + $script:remIconDir + '"'
        Set-Content -LiteralPath $iconHelper -Value @('@echo off', $iconCmd) -Encoding ASCII
        $script:remIconProc = Start-Process -FilePath $iconHelper -WindowStyle Hidden -PassThru
    }

    $dlg = New-Object System.Windows.Forms.Form
    $dlg.Text = 'Installed apps on Pocket-iOS'
    $dlg.ClientSize = New-Object System.Drawing.Size(430, 420)
    $dlg.StartPosition = 'CenterParent'
    $dlg.FormBorderStyle = 'FixedDialog'
    $dlg.MaximizeBox = $false
    $dlg.MinimizeBox = $false
    $dlg.BackColor = [System.Drawing.Color]::FromArgb(14, 18, 28)
    $dlg.ForeColor = $white

    $t = New-Object System.Windows.Forms.Label
    $t.Text = 'APPS ON YOUR PHONE'
    $t.Font = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
    $t.ForeColor = $cyan
    $t.Location = New-Object System.Drawing.Point(14, 12)
    $t.AutoSize = $true
    $dlg.Controls.Add($t)

    $hint = New-Object System.Windows.Forms.Label
    $hint.Text = 'Pick an app, then press Remove. Its worlds, saves and logins go too.'
    $hint.Font = New-Object System.Drawing.Font('Segoe UI', 8)
    $hint.ForeColor = $dim
    $hint.Location = New-Object System.Drawing.Point(14, 36)
    $hint.Size = New-Object System.Drawing.Size(400, 32)
    $dlg.Controls.Add($hint)

    $list = New-Object System.Windows.Forms.ListBox
    $list.Location = New-Object System.Drawing.Point(14, 70)
    $list.Size = New-Object System.Drawing.Size(400, 260)
    $list.Font = New-Object System.Drawing.Font('Segoe UI', 8.5)
    $list.BackColor = [System.Drawing.Color]::FromArgb(22, 27, 40)
    $list.ForeColor = $white
    $list.BorderStyle = 'FixedSingle'
    $list.DrawMode = 'OwnerDrawFixed'
    $list.ItemHeight = 32
    $script:remList = $list
    $script:remBitmaps = @{}
    $list.Add_DrawItem({
        param($s, $e)
        if ($e.Index -lt 0 -or $e.Index -ge $script:remRows.Count) { return }
        $e.DrawBackground()
        $row = $script:remRows[$e.Index]
        $x = $e.Bounds.Left + 6
        if ($script:remBitmaps.ContainsKey($row.Bundle)) {
            try { $e.Graphics.DrawImage($script:remBitmaps[$row.Bundle], $x, ($e.Bounds.Top + 4), 24, 24) } catch {}
        }
        $sel = (($e.State -band [System.Windows.Forms.DrawItemState]::Selected) -ne 0)
        if ($sel) { $fg = [System.Drawing.SystemColors]::HighlightText }
        else { $fg = [System.Drawing.Color]::FromArgb(226, 232, 244) }
        $brush = New-Object System.Drawing.SolidBrush($fg)
        $rect = [System.Drawing.RectangleF]::new([single]($x + 32), [single]$e.Bounds.Top, [single]($e.Bounds.Width - 40), [single]$e.Bounds.Height)
        $fmt = New-Object System.Drawing.StringFormat
        $fmt.LineAlignment = [System.Drawing.StringAlignment]::Center
        $fmt.Trimming = [System.Drawing.StringTrimming]::EllipsisCharacter
        $e.Graphics.DrawString($row.Text, $e.Font, $brush, $rect, $fmt)
        $brush.Dispose()
        $fmt.Dispose()
    })
    $dlg.Controls.Add($list)

    $status = New-Object System.Windows.Forms.Label
    $status.Text = 'Reading the app list...'
    $status.Font = New-Object System.Drawing.Font('Segoe UI', 8)
    $status.ForeColor = [System.Drawing.Color]::FromArgb(200, 214, 236)
    $status.Location = New-Object System.Drawing.Point(14, 336)
    $status.Size = New-Object System.Drawing.Size(400, 32)
    $script:remStatus = $status
    $dlg.Controls.Add($status)

    $btnRemove = New-Object System.Windows.Forms.Button
    $btnRemove.Text = 'Remove'
    $btnRemove.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
    $btnRemove.Location = New-Object System.Drawing.Point(14, 374)
    $btnRemove.Size = New-Object System.Drawing.Size(140, 32)
    $btnRemove.FlatStyle = 'Flat'
    $btnRemove.FlatAppearance.BorderSize = 0
    $btnRemove.BackColor = $orange
    $btnRemove.ForeColor = [System.Drawing.Color]::FromArgb(26, 16, 0)
    $btnRemove.Enabled = $false
    $script:remRemove = $btnRemove
    $dlg.Controls.Add($btnRemove)

    $btnClose = New-Object System.Windows.Forms.Button
    $btnClose.Text = 'Close'
    $btnClose.Font = New-Object System.Drawing.Font('Segoe UI', 9)
    $btnClose.Location = New-Object System.Drawing.Point(302, 374)
    $btnClose.Size = New-Object System.Drawing.Size(112, 32)
    $btnClose.FlatStyle = 'Flat'
    $btnClose.FlatAppearance.BorderColor = $line
    $btnClose.BackColor = [System.Drawing.Color]::FromArgb(24, 30, 46)
    $btnClose.ForeColor = $white
    $dlg.Controls.Add($btnClose)
    $dlg.AcceptButton = $btnRemove
    $dlg.CancelButton = $btnClose
    $script:remDlg = $dlg

    $script:remTicks = 0
    $poll = New-Object System.Windows.Forms.Timer
    $script:remPoll = $poll
    $poll.Interval = 700
    $poll.Add_Tick({
        $script:remTicks++
        $p = $script:remProc
        $ip = $script:remIconProc
        $listDone = ($p -and $p.HasExited)
        $iconsDone = (-not $ip) -or $ip.HasExited
        if (-not ($listDone -and $iconsDone)) {
            $script:remStatus.Text = 'Reading the app list and icons... ' + $script:remTicks + ' s. If iOS 27 is off, it starts first.'
            return
        }
        $poll.Stop()
        $data = $null
        try { $data = Get-Content -LiteralPath $script:remOutJson -Raw -ErrorAction Stop | ConvertFrom-Json } catch { $data = $null }
        if (-not $data -or -not $data.apps) {
            $why = ''
            try { $why = (Get-Content -LiteralPath $script:remOutErr -Raw -ErrorAction SilentlyContinue) } catch {}
            if (-not $why) { $why = 'The phone did not answer.' }
            $script:remStatus.Text = 'Could not read the app list. ' + $why.Trim()
            return
        }
        $script:remStarted = [bool]$data.started_phone
        $script:remRows = @()
        $script:remBitmaps = @{}
        foreach ($a in $data.apps) {
            $line2 = $a.name + '   -   ' + $a.bundle_id + '   ' + $a.version
            try {
                $png = Join-Path $script:remIconDir ($a.bundle_id + '.png')
                if (Test-Path -LiteralPath $png) {
                    $src = [System.Drawing.Image]::FromFile($png)
                    $script:remBitmaps[$a.bundle_id] = [System.Drawing.Bitmap]::new($src, 24, 24)
                    $src.Dispose()
                }
            } catch {}
            $script:remRows += [pscustomobject]@{ Text = $line2; Bundle = $a.bundle_id; Name = $a.name }
            [void]$script:remList.Items.Add($line2)
        }
        if ($script:remRows.Count -eq 0) {
            $script:remStatus.Text = 'No apps found on the phone.'
        } else {
            $script:remStatus.Text = $script:remRows.Count.ToString() + ' app(s). Pick one, then press Remove.'
            if ($script:remRemove) { $script:remRemove.Enabled = $true }
        }
    })
    $poll.Start()

    $btnRemove.Add_Click({
        if ($script:remList.SelectedIndex -lt 0) { $script:remStatus.Text = 'Pick an app in the list first.'; return }
        $row = $script:remRows[$script:remList.SelectedIndex]
        $ans = [System.Windows.Forms.MessageBox]::Show(
            'Remove ' + $row.Name + '?' + [Environment]::NewLine + [Environment]::NewLine +
            'Its worlds, saves and logins go too. This cannot be undone.',
            'Pocket-iOS', [System.Windows.Forms.MessageBoxButtons]::YesNo, [System.Windows.Forms.MessageBoxIcon]::Warning)
        if ($ans -ne 'Yes') { return }
        $rmHelper = Join-Path $env:TEMP 'pocket_ios_remove_one.cmd'
        $rmCmd = '"' + $script:remPy + '" "' + $script:remScript + '" --vphone-app "' + '__VPHONE_APP__' + '" --vm "' + $script:remVm + '" --yes --keep-running --name "%~1"'
        Set-Content -LiteralPath $rmHelper -Value @('@echo off', $rmCmd) -Encoding ASCII
        $rmOut = Join-Path $env:TEMP 'pocket_ios_remove_out.txt'
        $rmErr = Join-Path $env:TEMP 'pocket_ios_remove_err.txt'
        foreach ($f in @($rmOut, $rmErr)) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue }
        $rp = Start-Process -FilePath $rmHelper -ArgumentList ('"' + $row.Bundle + '"') -WindowStyle Hidden -PassThru `
            -RedirectStandardOutput $rmOut -RedirectStandardError $rmErr
        while (-not $rp.HasExited) {
            [System.Windows.Forms.Application]::DoEvents()
            Start-Sleep -Milliseconds 200
            $rp.Refresh()
        }
        $rmText = ''
        try { $rmText = (Get-Content -LiteralPath $rmOut -Raw -ErrorAction SilentlyContinue) } catch {}
        if ($rmText -match '(?m)^\s*Removed ') {
            $script:remList.Items.RemoveAt($script:remList.SelectedIndex)
            $script:remRows = @($script:remRows | Where-Object { $_.Bundle -ne $row.Bundle })
            $script:remStatus.Text = 'Removed ' + $row.Name + '. It leaves the IPA list too, so PLAY can install it again.'
        } else {
            $script:remStatus.Text = 'Could not remove ' + $row.Name + '. Try again while iOS 27 runs.'
        }
    })
    $btnClose.Add_Click({ $script:remDlg.Close() })
    $dlg.Add_FormClosed({
        $script:remPoll.Stop()
        foreach ($img in $script:remBitmaps.Values) { try { $img.Dispose() } catch {} }
        if ($script:remStarted) {
            $stop = Join-Path '__VPHONE_APP__' 'vphone.cmd'
            if (Test-Path -LiteralPath $stop) {
                Start-Process -FilePath $stop -ArgumentList ('-VM "' + $script:remVm + '" -Stop') -WindowStyle Hidden
            }
        }
    })

    [void]$dlg.ShowDialog()
}

# Look in the picked folder, then two folders deep, for one file.
function FindUpTo($root, $name, $depth) {
    if (HasFile $root $name) { return $root }
    try {
        $hit = Get-ChildItem -LiteralPath $root -Filter $name -File -Recurse -Depth $depth -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($hit) { return $hit.Directory.FullName }
    } catch {}
    return $null
}

function BrowseGame() {
    $picked = Select-Folder 'Select your GTA VI folder  -  it contains game_scarlett_master.exe' $tbGame.Text
    if (-not $picked) { return }
    $f.Cursor = 'WaitCursor'
    $found = FindUpTo $picked 'game_scarlett_master.exe' 2
    $f.Cursor = 'Default'
    if ($found) {
        $tbGame.Text = $found
    } else {
        [System.Windows.Forms.MessageBox]::Show("No game_scarlett_master.exe in:`n$picked`n`nLooked 2 folders deep. Pick the folder that holds the game.", 'Pocket-iOS')
    }
    RefreshStatus
}

# >>> VM folders: choose a drive, make a new VM, move an existing phone
function Get-VmFolderSuggestion($driveName, $leaf) {
    $base = [System.IO.Path]::Combine($driveName, $leaf)
    if (-not (Test-Path -LiteralPath $base)) { return $base }
    for ($i = 2; $i -le 50; $i++) {
        $try = [System.IO.Path]::Combine($driveName, ($leaf + '-' + $i))
        if (-not (Test-Path -LiteralPath $try)) { return $try }
    }
    return $base
}

# Check where an existing phone may move to. Returns '' when the folder is good, else the reason.
function Test-VmMoveTarget($path, $src, $sizeBytes) {
    if ([string]::IsNullOrWhiteSpace($path)) { return 'Choose a folder on a local drive, for example D:\vphone-ios27.' }
    if ($path -notmatch '^[A-Za-z]:\\') { return 'Choose a folder on a local drive, for example D:\vphone-ios27.' }
    try { $path = [System.IO.Path]::GetFullPath($path).TrimEnd('\') } catch { return 'That folder path is not valid.' }
    if ($path -match '^[A-Za-z]:$') { return 'Pick a folder on the drive, not the drive itself. For example D:\vphone-ios27.' }
    if ($path.IndexOfAny([char[]]'[]') -ge 0) { return 'Pick a folder path without [ or ]. The phone could not be started from it.' }
    $s = ''
    try { $s = [System.IO.Path]::GetFullPath($src).TrimEnd('\') } catch { return 'The old phone folder path is not valid.' }
    if ($path -ieq $s) { return 'That is the folder the phone is in now. Pick another folder or drive.' }
    if ($path.StartsWith($s + '\', [System.StringComparison]::OrdinalIgnoreCase)) { return 'The new folder cannot be inside the old phone folder.' }
    if ($s.StartsWith($path + '\', [System.StringComparison]::OrdinalIgnoreCase)) { return 'The new folder cannot hold the old phone folder.' }
    if (Test-Path -LiteralPath $path) {
        if (Test-Path -LiteralPath (Join-Path $path 'Disk.img')) { return "This folder already holds a phone:`n$path`n`nPick an empty folder or a new folder name." }
        $kids = @(Get-ChildItem -LiteralPath $path -Force -ErrorAction SilentlyContinue | Select-Object -First 1)
        if ($kids.Count -gt 0) { return "This folder is not empty:`n$path`n`nPick an empty folder or a new folder name." }
    }
    try {
        $di = New-Object System.IO.DriveInfo([System.IO.Path]::GetPathRoot($path))
        $free = $di.AvailableFreeSpace
        if ($sizeBytes -gt 0 -and $free -lt ($sizeBytes + 1GB)) {
            $has = [Math]::Floor($free / 1GB)
            $need = [Math]::Ceiling(($sizeBytes + 1GB) / 1GB)
            $sizeGb = [Math]::Ceiling($sizeBytes / 1GB)
            return "Drive $($di.Name) has $has GB free.`n`nThis phone is $sizeGb GB and needs about $need GB free to copy. Pick another drive or folder."
        }
    } catch {}
    return ''
}

# Copy every file of the phone to $destNorm, then remove the old folder. No windows here;
# Move-VmFolder shows the bar and reads $script:moveBar / $script:moveInfo / $script:moveCancel.
function Invoke-VmMoveCopy($srcNorm, $destNorm, $sizeBytes) {
    $state = @{ Ok = $false; Cancelled = $false; Message = ''; OldLeft = $false }
    $total = [long]$sizeBytes
    $done = [long]0
    $lastPaint = [DateTime]::MinValue
    $setInfo = {
        param($text, $pct)
        if ($script:moveInfo) { $script:moveInfo.Text = $text }
        if ($script:moveBar -and $pct -ge 0) { $script:moveBar.Value = [Math]::Max(0, [Math]::Min(1000, [int]$pct)) }
        [System.Windows.Forms.Application]::DoEvents()
    }
    try {
        [void][System.IO.Directory]::CreateDirectory($destNorm)
        $files = @(Get-ChildItem -LiteralPath $srcNorm -Recurse -Force -File -ErrorAction Stop)
        $dirs = @(Get-ChildItem -LiteralPath $srcNorm -Recurse -Force -Directory -ErrorAction Stop)
        foreach ($d in $dirs) {
            $rel = $d.FullName.Substring($srcNorm.Length).TrimStart('\')
            [void][System.IO.Directory]::CreateDirectory((Join-Path $destNorm $rel))
        }
        # Small files first; Disk.img (most of the size) last, so the bar moves with the big copy.
        $files = @($files | Sort-Object Length)
        if ($total -le 0) { $total = [long](($files | Measure-Object -Property Length -Sum).Sum) }
        $buf = New-Object byte[] (8MB)
        & $setInfo 'Starting the copy...' 0
        foreach ($file in $files) {
            if ($script:moveCancel) { throw (New-Object System.OperationCanceledException 'cancelled') }
            $rel = $file.FullName.Substring($srcNorm.Length).TrimStart('\')
            $dst = Join-Path $destNorm $rel
            $in = $null
            $outS = $null
            try {
                $in = [System.IO.File]::Open($file.FullName, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
                $outS = [System.IO.File]::Open($dst, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)
                while ($true) {
                    if ($script:moveCancel) { throw (New-Object System.OperationCanceledException 'cancelled') }
                    $n = $in.Read($buf, 0, $buf.Length)
                    if ($n -le 0) { break }
                    $outS.Write($buf, 0, $n)
                    $done += $n
                    $now = [DateTime]::UtcNow
                    if (($now - $lastPaint).TotalMilliseconds -ge 150) {
                        $lastPaint = $now
                        $pct = 0
                        if ($total -gt 0) { $pct = [int][Math]::Min(1000, [Math]::Floor($done * 1000 / $total)) }
                        & $setInfo ('{0:N1} GB of {1:N1} GB copied  -  {2}%' -f ($done / 1GB), ($total / 1GB), [Math]::Floor($pct / 10)) $pct
                    }
                }
            } finally {
                if ($outS) { $outS.Close() }
                if ($in) { $in.Close() }
            }
            try { [System.IO.File]::SetLastWriteTimeUtc($dst, $file.LastWriteTimeUtc) } catch {}
            try { [System.IO.File]::SetAttributes($dst, $file.Attributes) } catch {}
        }
        foreach ($d in $dirs) {
            $rel = $d.FullName.Substring($srcNorm.Length).TrimStart('\')
            try { [System.IO.File]::SetAttributes((Join-Path $destNorm $rel), $d.Attributes) } catch {}
        }
        # Check the copy before the old folder goes.
        $srcImg = Join-Path $srcNorm 'Disk.img'
        $dstImg = Join-Path $destNorm 'Disk.img'
        if (-not (Test-Path -LiteralPath $dstImg)) { throw 'The copy did not make Disk.img.' }
        if ((Get-Item -LiteralPath $srcImg).Length -ne (Get-Item -LiteralPath $dstImg).Length) { throw 'Disk.img did not copy completely.' }
        & $setInfo 'Copy checked. Removing the old folder...' 1000
        $state.Ok = $true
    } catch {
        if ($_.Exception -is [System.OperationCanceledException]) {
            $state.Cancelled = $true
            $state.Message = 'The move was cancelled. Your phone stayed where it was.'
        } else {
            $state.Message = 'Could not move the phone: ' + $_.Exception.Message
        }
    }
    if (-not $state.Ok) {
        try {
            if (Test-Path -LiteralPath $destNorm) { Remove-Item -LiteralPath $destNorm -Recurse -Force -ErrorAction SilentlyContinue }
        } catch {}
        return $state
    }
    try {
        Remove-Item -LiteralPath $srcNorm -Recurse -Force -ErrorAction Stop
    } catch {
        $state.OldLeft = $true
    }
    return $state
}

# Show a progress bar while Invoke-VmMoveCopy moves the phone. Returns the result state.
function Move-VmFolder($srcNorm, $destNorm, $sizeBytes) {
    $script:moveBar = $null
    $script:moveInfo = $null
    $script:moveCancelBtn = $null
    $script:moveCancel = $false
    $script:moveSrc = $srcNorm
    $script:moveDest = $destNorm
    $script:moveBytes = $sizeBytes
    $script:moveResult = @{ Ok = $false; Cancelled = $false; Message = 'The move did not start.'; OldLeft = $false }
    $dlg = New-Object System.Windows.Forms.Form
    $script:moveDlg = $dlg
    $dlg.Text = 'Moving the iOS 27 phone'
    $dlg.StartPosition = 'CenterParent'
    $dlg.FormBorderStyle = 'FixedDialog'
    $dlg.ControlBox = $false
    $dlg.MaximizeBox = $false
    $dlg.MinimizeBox = $false
    $dlg.ClientSize = New-Object System.Drawing.Size(470, 186)
    $dlg.BackColor = $ink
    $dlg.ForeColor = $white
    $dlg.Font = New-Object System.Drawing.Font('Segoe UI', 9)

    $title = New-Object System.Windows.Forms.Label
    $title.Text = 'MOVING THE PHONE'
    $title.Font = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
    $title.ForeColor = $cyan
    $title.Location = New-Object System.Drawing.Point(14, 12)
    $title.AutoSize = $true
    $dlg.Controls.Add($title)

    $line1 = New-Object System.Windows.Forms.Label
    $line1.Location = New-Object System.Drawing.Point(14, 40)
    $line1.Size = New-Object System.Drawing.Size(442, 38)
    $line1.AutoEllipsis = $true
    $line1.Text = 'From: ' + $srcNorm + [Environment]::NewLine + 'To:      ' + $destNorm
    $dlg.Controls.Add($line1)

    $pbar = New-Object System.Windows.Forms.ProgressBar
    $pbar.Location = New-Object System.Drawing.Point(14, 88)
    $pbar.Size = New-Object System.Drawing.Size(442, 20)
    $pbar.Minimum = 0
    $pbar.Maximum = 1000
    $dlg.Controls.Add($pbar)

    $info = New-Object System.Windows.Forms.Label
    $info.Location = New-Object System.Drawing.Point(14, 114)
    $info.Size = New-Object System.Drawing.Size(442, 22)
    $info.Text = 'Starting...'
    $dlg.Controls.Add($info)

    $cancel = New-Object System.Windows.Forms.Button
    $cancel.Text = 'Cancel'
    $cancel.Location = New-Object System.Drawing.Point(370, 144)
    $cancel.Size = New-Object System.Drawing.Size(86, 28)
    $cancel.FlatStyle = 'Flat'
    $cancel.FlatAppearance.BorderColor = $line
    $cancel.BackColor = [System.Drawing.Color]::FromArgb(24, 30, 46)
    $cancel.ForeColor = $white
    $dlg.Controls.Add($cancel)
    $dlg.CancelButton = $cancel
    $script:moveBar = $pbar
    $script:moveInfo = $info
    $script:moveCancelBtn = $cancel
    $cancel.Add_Click({
        $script:moveCancel = $true
        if ($script:moveCancelBtn) { $script:moveCancelBtn.Enabled = $false }
        if ($script:moveInfo) { $script:moveInfo.Text = 'Cancelling...' }
    })

    $dlg.Add_Shown({
        try {
            $script:moveResult = Invoke-VmMoveCopy $script:moveSrc $script:moveDest $script:moveBytes
        } catch {
            $script:moveResult = @{ Ok = $false; Cancelled = $false; Message = 'Could not move the phone: ' + $_.Exception.Message; OldLeft = $false }
        }
        if ($script:moveDlg) { $script:moveDlg.Close() }
    })
    [void]$dlg.ShowDialog($f)
    $dlg.Dispose()
    $script:moveDlg = $null
    return $script:moveResult
}

# Keep the vphone phone list in step with the new folder.
function Update-VphonePhonePath($srcNorm, $destNorm) {
    try {
        if (-not $env:APPDATA) { return }
        $vdir = Join-Path $env:APPDATA 'vphone-windows'
        [void][System.IO.Directory]::CreateDirectory($vdir)
        $phones = Join-Path $vdir 'phones.txt'
        $lines = @()
        if (Test-Path -LiteralPath $phones) { $lines = @(Get-Content -LiteralPath $phones -Encoding UTF8) }
        $out = @()
        $seen = @{}
        foreach ($line in $lines) {
            $p = ([string]$line).Trim()
            if (-not $p) { continue }
            if ($p.Length -gt 3) { $p = $p.TrimEnd('\') }
            if ($p -ieq $srcNorm) { $p = $destNorm }
            $key = $p.ToLowerInvariant()
            if ($seen.ContainsKey($key)) { continue }
            $seen[$key] = $true
            $out += $p
        }
        if (-not $seen.ContainsKey($destNorm.ToLowerInvariant())) { $out += $destNorm }
        Set-Content -LiteralPath $phones -Value (@($out) -join "`r`n") -Encoding UTF8
        $saved = Join-Path $vdir 'vm-folder.txt'
        $last = ''
        if (Test-Path -LiteralPath $saved) { $last = ([string](Get-Content -LiteralPath $saved -Raw -Encoding UTF8)).Trim() }
        if ($last.Length -gt 3) { $last = $last.TrimEnd('\') }
        if ($last -ieq $srcNorm -or -not $last) { Set-Content -LiteralPath $saved -Value $destNorm -Encoding UTF8 }
    } catch {}
}

# The phone folder named in a qemu command line (the path before Disk.img). Empty when not found.
function Get-PhoneFolderFromCmdline($cl) {
    if (-not $cl) { return '' }
    $i = $cl.IndexOf('Disk.img')
    if ($i -lt 0) { return '' }
    $head = $cl.Substring(0, $i)
    $j = $head.LastIndexOf('file=')
    if ($j -lt 0) { return '' }
    # The part after file= ends with the separator before Disk.img; drop it.
    $path = $head.Substring($j + 5).Replace('/', '\').Trim('"').TrimEnd('\')
    if (-not $path) { return '' }
    return $path
}

# The folder of the phone that is running now. Empty when it cannot be read.
function Get-RunningPhoneFolder {
    try {
        $procs = @(Get-CimInstance Win32_Process -Filter "Name = 'qemu-system-aarch64.exe'" -ErrorAction SilentlyContinue)
        foreach ($p in $procs) {
            $folder = Get-PhoneFolderFromCmdline ([string]$p.CommandLine)
            if ($folder) { return $folder }
        }
    } catch {}
    return ''
}

# Stop the running phone so its folder can move. Shows a wait box while it shuts down.
# Returns $true when no phone is running any more.
function Stop-PhoneForMove($srcNorm) {
    if (-not (Get-Process -Name 'qemu-system-aarch64' -ErrorAction SilentlyContinue)) { return $true }
    $running = Get-RunningPhoneFolder
    if ($running -and ($running -ine $srcNorm)) {
        [System.Windows.Forms.MessageBox]::Show(
            'Another phone is running from:' + [Environment]::NewLine + $running + [Environment]::NewLine + [Environment]::NewLine +
            'Close that phone first, then press MOVE again.',
            'Pocket-iOS'
        )
        return $false
    }
    $dlg = New-Object System.Windows.Forms.Form
    $dlg.Text = 'Stopping the phone'
    $dlg.StartPosition = 'CenterParent'
    $dlg.FormBorderStyle = 'FixedDialog'
    $dlg.ControlBox = $false
    $dlg.MaximizeBox = $false
    $dlg.MinimizeBox = $false
    $dlg.ClientSize = New-Object System.Drawing.Size(430, 108)
    $dlg.BackColor = $ink
    $dlg.ForeColor = $white
    $dlg.Font = New-Object System.Drawing.Font('Segoe UI', 9)
    $lbl = New-Object System.Windows.Forms.Label
    $lbl.Location = New-Object System.Drawing.Point(14, 16)
    $lbl.Size = New-Object System.Drawing.Size(402, 42)
    $lbl.Text = 'The phone is running. It must shut down before its folder can move.'
    $dlg.Controls.Add($lbl)
    $wait = New-Object System.Windows.Forms.Label
    $wait.Location = New-Object System.Drawing.Point(14, 64)
    $wait.Size = New-Object System.Drawing.Size(402, 22)
    $wait.ForeColor = $dim
    $wait.Text = 'Stopping the phone... this can take up to 90 seconds.'
    $dlg.Controls.Add($wait)
    $dlg.Show($f)
    [System.Windows.Forms.Application]::DoEvents()
    $stopProc = $null
    $cmd = Join-Path '__VPHONE_APP__' 'vphone.cmd'
    if (Test-Path -LiteralPath $cmd) {
        try {
            $stopProc = Start-Process -FilePath $cmd -ArgumentList ('-VM "' + $srcNorm + '" -Stop') -WindowStyle Hidden -PassThru
        } catch { $stopProc = $null }
    }
    # vphone.cmd -Stop waits up to 90 s for iOS to shut down; stop early when it has finished.
    $deadline = (Get-Date).AddSeconds(105)
    while ($true) {
        if (-not (Get-Process -Name 'qemu-system-aarch64' -ErrorAction SilentlyContinue)) { break }
        if (-not $stopProc) { break }
        try { $stopProc.Refresh() } catch { $stopProc = $null }
        if ($stopProc -and $stopProc.HasExited) {
            Start-Sleep -Milliseconds 500
            break
        }
        if ((Get-Date) -gt $deadline) { break }
        [System.Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 300
    }
    $dlg.Close()
    $dlg.Dispose()
    if (Get-Process -Name 'qemu-system-aarch64' -ErrorAction SilentlyContinue) {
        [System.Windows.Forms.MessageBox]::Show(
            'The phone is still running.' + [Environment]::NewLine + [Environment]::NewLine +
            'Close the phone window (Shut down) or stop the game, then press MOVE again.',
            'Pocket-iOS'
        )
        return $false
    }
    return $true
}

# Move an installed phone to another drive or folder, with a progress bar.
function Move-Vm($src) {
    $srcNorm = ''
    try { $srcNorm = [System.IO.Path]::GetFullPath($src).TrimEnd('\') } catch { return }
    if (-not (HasFile $srcNorm 'Disk.img')) {
        [System.Windows.Forms.MessageBox]::Show('The phone folder must hold Disk.img.', 'Pocket-iOS')
        return
    }
    if ($srcNorm.IndexOfAny([char[]]'[]') -ge 0) {
        [System.Windows.Forms.MessageBox]::Show('The old folder path has [ or ] in it. Move that folder with File Explorer first, then pick it in step 2.', 'Pocket-iOS')
        return
    }
    $f.Cursor = 'WaitCursor'
    [System.Windows.Forms.Application]::DoEvents()
    # A running phone holds Disk.img open. Stop it the same way PLAY does.
    if (-not (Stop-PhoneForMove $srcNorm)) {
        $f.Cursor = 'Default'
        return
    }
    # No other app may hold Disk.img open while it is copied.
    try {
        $probe = [System.IO.File]::Open((Join-Path $srcNorm 'Disk.img'), [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
        $probe.Close()
    } catch {
        $f.Cursor = 'Default'
        [System.Windows.Forms.MessageBox]::Show('Disk.img is in use by another app.' + [Environment]::NewLine + [Environment]::NewLine + 'Close the phone and any app that has the phone folder open, then press MOVE again.', 'Pocket-iOS')
        return
    }
    $bytes = [long]0
    try { $bytes = [long]((Get-ChildItem -LiteralPath $srcNorm -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum) } catch { $bytes = 0 }
    $f.Cursor = 'Default'
    $dest = ChooseVmFolder 'move' '' $srcNorm $bytes
    if (-not $dest) { return }
    $res = Move-VmFolder $srcNorm $dest $bytes
    if (-not $res.Ok) {
        if ($res.Message) { [System.Windows.Forms.MessageBox]::Show($res.Message, 'Pocket-iOS') }
        return
    }
    Update-VphonePhonePath $srcNorm $dest
    $tbVm.Text = $dest
    RefreshStatus
    try { Add-Content -LiteralPath (Join-Path '__ROOT__' 'pocket-ios.log') -Value ((Get-Date -Format s) + " vm moved: $srcNorm -> $dest") } catch {}
    $msg = 'The phone is now at:' + [Environment]::NewLine + $dest + [Environment]::NewLine + [Environment]::NewLine + 'The launcher uses this folder from now on.'
    if ($res.OldLeft) {
        $msg += [Environment]::NewLine + [Environment]::NewLine + 'The new copy is saved, but some files in the old folder could not be deleted. Delete the old folder yourself when you can:' + [Environment]::NewLine + $srcNorm
    }
    [System.Windows.Forms.MessageBox]::Show($msg, 'Pocket-iOS')
}

# Pick the drive and folder for a new VM ('new'), or where to move an existing phone ('move').
# Returns the folder, or '' on cancel.
function ChooseVmFolder($mode, $start, $src, $sizeBytes) {
    $isMove = ($mode -eq 'move')
    $script:vmPick = ''
    $script:vmMode = $mode
    $script:vmMoveSrc = $src
    $script:vmMoveBytes = $sizeBytes
    $drives = @()
    try {
        $drives = @([System.IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'Fixed' -and $_.IsReady })
    } catch {}
    if ($drives.Count -eq 0) {
        [System.Windows.Forms.MessageBox]::Show('No fixed drive was found for the iOS 27 VM.', 'Pocket-iOS')
        return ''
    }
    $leaf = 'vphone-ios27'
    if ($isMove) {
        $leaf = Split-Path -Leaf $src
        if (-not $leaf) { $leaf = 'vphone-ios27' }
    }
    $script:vmLeaf = $leaf
    $dlg = New-Object System.Windows.Forms.Form
    if ($isMove) { $dlg.Text = 'Move iOS 27 VM  -  choose a new drive' }
    else { $dlg.Text = 'New iOS 27 VM  -  choose a drive' }
    $dlg.StartPosition = 'CenterParent'
    $dlg.FormBorderStyle = 'FixedDialog'
    $dlg.MaximizeBox = $false
    $dlg.MinimizeBox = $false
    $dlg.ClientSize = New-Object System.Drawing.Size(450, 236)
    $dlg.BackColor = $ink
    $dlg.ForeColor = $white
    $dlg.Font = New-Object System.Drawing.Font('Segoe UI', 9)

    $lblDrive = New-Object System.Windows.Forms.Label
    $lblDrive.Text = 'Drive:'
    $lblDrive.Location = New-Object System.Drawing.Point(14, 18)
    $lblDrive.Size = New-Object System.Drawing.Size(56, 22)
    $dlg.Controls.Add($lblDrive)

    $cbDrive = New-Object System.Windows.Forms.ComboBox
    $cbDrive.DropDownStyle = 'DropDownList'
    $cbDrive.Location = New-Object System.Drawing.Point(76, 14)
    $cbDrive.Size = New-Object System.Drawing.Size(358, 26)
    $dlg.Controls.Add($cbDrive)

    $lblFolder = New-Object System.Windows.Forms.Label
    $lblFolder.Text = 'Folder:'
    $lblFolder.Location = New-Object System.Drawing.Point(14, 54)
    $lblFolder.Size = New-Object System.Drawing.Size(56, 22)
    $dlg.Controls.Add($lblFolder)

    $tbFolder = New-Object System.Windows.Forms.TextBox
    $tbFolder.Location = New-Object System.Drawing.Point(76, 50)
    $tbFolder.Size = New-Object System.Drawing.Size(358, 26)
    $dlg.Controls.Add($tbFolder)

    $hint = New-Object System.Windows.Forms.Label
    $hint.Location = New-Object System.Drawing.Point(14, 84)
    $hint.Size = New-Object System.Drawing.Size(420, 100)
    $hint.ForeColor = $dim
    if ($isMove) {
        $sizeGb = [Math]::Ceiling($sizeBytes / 1GB)
        $hint.Text = "This phone is about $sizeGb GB. The move copies it to the folder below, then deletes the old folder:" + [Environment]::NewLine + $src + [Environment]::NewLine + 'Pick a drive or folder with enough free space (the phone size plus 1 GB).'
    } else {
        $hint.Text = 'Making the VM needs about 150 GB free on this drive. The maker also puts its build files on the same drive.' + [Environment]::NewLine + 'Choose an empty folder, or type a new folder name.'
    }
    $dlg.Controls.Add($hint)

    $browse = New-Object System.Windows.Forms.Button
    $browse.Text = 'Browse...'
    $browse.Location = New-Object System.Drawing.Point(14, 190)
    $browse.Size = New-Object System.Drawing.Size(88, 30)
    $dlg.Controls.Add($browse)

    $ok = New-Object System.Windows.Forms.Button
    if ($isMove) { $ok.Text = 'Move here' } else { $ok.Text = 'Make VM here' }
    $ok.Location = New-Object System.Drawing.Point(236, 190)
    $ok.Size = New-Object System.Drawing.Size(108, 30)
    $ok.BackColor = $green
    $ok.ForeColor = [System.Drawing.Color]::FromArgb(6, 40, 18)
    $ok.FlatStyle = 'Flat'
    $ok.FlatAppearance.BorderSize = 0
    $dlg.Controls.Add($ok)

    $cancel = New-Object System.Windows.Forms.Button
    $cancel.Text = 'Cancel'
    $cancel.Location = New-Object System.Drawing.Point(350, 190)
    $cancel.Size = New-Object System.Drawing.Size(84, 30)
    $cancel.DialogResult = [System.Windows.Forms.DialogResult]::Cancel
    $dlg.Controls.Add($cancel)

    for ($i = 0; $i -lt $drives.Count; $i++) {
        $d = $drives[$i]
        $gb = [Math]::Floor($d.AvailableFreeSpace / 1GB)
        $total = [Math]::Floor($d.TotalSize / 1GB)
        [void]$cbDrive.Items.Add(('{0}   {1:N0} GB free of {2:N0} GB' -f $d.Name, $gb, $total))
    }
    $startDrive = ''
    if ($start -match '^([A-Za-z]:)\\') { $startDrive = $Matches[1].ToUpper() + '\' }
    $srcDrive = ''
    if ($isMove -and $src -match '^([A-Za-z]:)\\') { $srcDrive = $Matches[1].ToUpper() + '\' }
    $pick = -1
    if ($startDrive) {
        for ($i = 0; $i -lt $drives.Count; $i++) {
            if ($drives[$i].Name.ToUpper() -eq $startDrive) { $pick = $i; break }
        }
    }
    if ($pick -lt 0 -and $isMove -and $srcDrive) {
        # Start on another drive when there is one.
        $most = -1
        for ($i = 0; $i -lt $drives.Count; $i++) {
            if ($drives[$i].Name.ToUpper() -ne $srcDrive -and $drives[$i].AvailableFreeSpace -gt $most) { $most = $drives[$i].AvailableFreeSpace; $pick = $i }
        }
    }
    if ($pick -lt 0) {
        # No start drive (or it is not a fixed drive): the drive with the most free space.
        $most = -1
        for ($i = 0; $i -lt $drives.Count; $i++) {
            if ($drives[$i].AvailableFreeSpace -gt $most) { $most = $drives[$i].AvailableFreeSpace; $pick = $i }
        }
    }
    $script:vmUpdating = $false
    $cbDrive.Add_SelectedIndexChanged({
        if ($script:vmUpdating) { return }
        if ($cbDrive.SelectedIndex -ge 0) {
            $script:vmUpdating = $true
            if ($script:vmMode -eq 'move') { $tbFolder.Text = Get-VmFolderSuggestion $drives[$cbDrive.SelectedIndex].Name $script:vmLeaf }
            else { $tbFolder.Text = [System.IO.Path]::Combine($drives[$cbDrive.SelectedIndex].Name, 'vphone-ios27') }
            $script:vmUpdating = $false
        }
    })
    $browse.Add_Click({
        if ($script:vmMode -eq 'move') { $picked = Select-Folder 'Select an empty folder for the phone (a drive with enough free space)' $tbFolder.Text }
        else { $picked = Select-Folder 'Select a folder for the new iOS 27 VM (a drive with 150 GB free)' $tbFolder.Text }
        if ($picked) {
            $script:vmUpdating = $true
            $tbFolder.Text = $picked
            $script:vmUpdating = $false
        }
    })
    $ok.Add_Click({
        # Copy as path puts quotes around the path; take them off.
        $path = $tbFolder.Text.Trim().Trim('"')
        if ($script:vmMode -eq 'move') {
            $err = Test-VmMoveTarget $path $script:vmMoveSrc $script:vmMoveBytes
            if ($err) {
                [System.Windows.Forms.MessageBox]::Show($dlg, $err, 'Pocket-iOS')
                return
            }
            $path = [System.IO.Path]::GetFullPath($path).TrimEnd([System.IO.Path]::DirectorySeparatorChar)
        } else {
            if ($path -notmatch '^[A-Za-z]:\\') {
                [System.Windows.Forms.MessageBox]::Show($dlg, "Choose a folder on a local drive, for example D:\vphone-ios27.", 'Pocket-iOS')
                return
            }
            try { $path = [System.IO.Path]::GetFullPath($path).TrimEnd([System.IO.Path]::DirectorySeparatorChar) } catch {
                [System.Windows.Forms.MessageBox]::Show($dlg, "That folder path is not valid.", 'Pocket-iOS')
                return
            }
            if ($path -match '^[A-Za-z]:$') {
                [System.Windows.Forms.MessageBox]::Show($dlg, "Pick a folder on the drive, not the drive itself. For example D:\vphone-ios27.", 'Pocket-iOS')
                return
            }
            if ($path.IndexOfAny([char[]]'[]') -ge 0) {
                [System.Windows.Forms.MessageBox]::Show($dlg, "Pick a folder path without [ or ]. The phone could not be started from it.", 'Pocket-iOS')
                return
            }
            if (Test-Path -LiteralPath $path) {
                if ((Test-Path -LiteralPath (Join-Path $path 'Disk.img')) -or (Test-Path -LiteralPath (Join-Path $path '.vphone-copy-done'))) {
                    [System.Windows.Forms.MessageBox]::Show($dlg, "This folder already holds a phone:`n$path`n`nPick a new empty folder on another drive, or a folder name that does not exist yet.", 'Pocket-iOS')
                    return
                }
                $kids = @(Get-ChildItem -LiteralPath $path -Force -ErrorAction SilentlyContinue)
                if ($kids.Count -gt 0 -and -not (Test-Path -LiteralPath (Join-Path $path '.vphone-copy-started'))) {
                    [System.Windows.Forms.MessageBox]::Show($dlg, "This folder is not empty:`n$path`n`nPick an empty folder or a new folder name. The maker will not overwrite it.", 'Pocket-iOS')
                    return
                }
            }
            try {
                $di = New-Object System.IO.DriveInfo([System.IO.Path]::GetPathRoot($path))
                $freeGb = [Math]::Floor($di.AvailableFreeSpace / 1GB)
                if ($freeGb -lt 150) {
                    $go = [System.Windows.Forms.MessageBox]::Show($dlg, "Drive $($di.Name) has only $freeGb GB free.`n`nMaking the iOS 27 VM needs about 150 GB free on one drive. Pick another drive, or continue anyway.", 'Pocket-iOS', [System.Windows.Forms.MessageBoxButtons]::YesNo, [System.Windows.Forms.MessageBoxIcon]::Warning)
                    if ($go -ne 'Yes') { return }
                }
            } catch {}
        }
        $script:vmPick = $path
        $dlg.DialogResult = [System.Windows.Forms.DialogResult]::OK
        $dlg.Close()
    })
    $dlg.AcceptButton = $ok
    $dlg.CancelButton = $cancel
    $cbDrive.SelectedIndex = $pick
    $script:vmUpdating = $true
    if (-not $isMove -and $start -match '^[A-Za-z]:\\' -and $start -notmatch '^[A-Za-z]:\\?$') { $tbFolder.Text = $start }
    elseif ($isMove) { $tbFolder.Text = Get-VmFolderSuggestion $drives[$pick].Name $leaf }
    else { $tbFolder.Text = [System.IO.Path]::Combine($drives[$pick].Name, 'vphone-ios27') }
    $script:vmUpdating = $false
    [void]$dlg.ShowDialog($f)
    $dlg.Dispose()
    return $script:vmPick
}

function ChooseNewVmFolder($start) {
    return ChooseVmFolder 'new' $start '' 0
}

function BrowseVm() {
    $picked = Select-Folder 'Select the phone folder  -  it contains Disk.img' $tbVm.Text
    if (-not $picked) { return }
    $f.Cursor = 'WaitCursor'
    $found = FindUpTo $picked 'Disk.img' 2
    $f.Cursor = 'Default'
    if ($found) {
        $tbVm.Text = $found
    } else {
        [System.Windows.Forms.MessageBox]::Show("No Disk.img in:`n$picked`n`nLooked 2 folders deep. Pick the phone folder, or press ... to make a new one.", 'Pocket-iOS')
    }
    RefreshStatus
}

foreach ($c in @($stepGame.Panel, $stepGame.Title, $stepGame.Value, $stepGame.Status, $stepGame.Btn)) {
    $c.Add_Click({ BrowseGame }.GetNewClosure())
}
foreach ($c in @($stepVm.Panel, $stepVm.Title, $stepVm.Value, $stepVm.Status)) {
    $c.Add_Click({ BrowseVm }.GetNewClosure())
}
$stepVm.Btn.Add_Click({
    if (HasFile $tbVm.Text 'Disk.img') {
        $ansMove = [System.Windows.Forms.MessageBox]::Show(
            'Virtual iPhone:' + [Environment]::NewLine + $tbVm.Text + [Environment]::NewLine + [Environment]::NewLine +
            'Yes  = move this phone to another drive or folder (copies all its files, then removes the old folder)' + [Environment]::NewLine +
            'No   = make a new iOS 27 VM instead (needs 150 GB free and a few hours)' + [Environment]::NewLine +
            'Cancel = keep this phone' + [Environment]::NewLine + [Environment]::NewLine +
            'To open a different phone folder, click the phone row.',
            'Pocket-iOS step 2',
            [System.Windows.Forms.MessageBoxButtons]::YesNoCancel,
            [System.Windows.Forms.MessageBoxIcon]::Question
        )
        if ($ansMove -eq 'Yes') { Move-Vm $tbVm.Text }
        elseif ($ansMove -eq 'No') {
            $dest = ChooseNewVmFolder ''
            if (-not $dest) { return }
            $script:newVmFolder = $dest
            $script:action = 'CREATE_VM'; $f.Close()
        }
        return
    }
    $ans = [System.Windows.Forms.MessageBox]::Show(
        'Do you want to make a new iOS 27 VM now?' + [Environment]::NewLine + [Environment]::NewLine +
        'It needs WSL2, 150 GB free on one drive and a few hours.' + [Environment]::NewLine +
        'Windows may ask for a restart. That is normal: restart, then press Start again.' + [Environment]::NewLine + [Environment]::NewLine +
        'Yes  = choose a drive for the new VM, then open the guided VM maker (downloads the iOS firmware from Apple)' + [Environment]::NewLine +
        'No   = browse for a folder that already has Disk.img',
        'Pocket-iOS step 2',
        [System.Windows.Forms.MessageBoxButtons]::YesNoCancel,
        [System.Windows.Forms.MessageBoxIcon]::Question
    )
    if ($ans -eq 'Yes') {
        $dest = ChooseNewVmFolder ''
        if (-not $dest) { return }
        $script:newVmFolder = $dest
        $script:action = 'CREATE_VM'; $f.Close()
    }
    elseif ($ans -eq 'No') { BrowseVm }
})
foreach ($c in @($stepApp.Panel, $stepApp.Title, $stepApp.Value, $stepApp.Status)) {
    $c.Add_Click({
        if ($script:queueCount -gt 0 -or $script:droppedIpas.Count -gt 0) { Install-Queue } else { Show-InstalledApps }
    })
}
$bApp.Add_Click({ $script:action = 'INSTALL_IPA'; $f.Close() })
# Step 4 installs Python 3 for the user. No web page and no PATH checkbox.
foreach ($c in @($stepPy.Panel, $stepPy.Title, $stepPy.Status, $stepPy.Btn)) {
    $c.Add_Click({
        if ($script:pyOk) { return }
        $script:action = 'INSTALL_PYTHON'
        $f.Close()
    })
}

$lnkGuide.Add_Click({ $script:action = 'GUIDE'; $f.Close() })
$lnkIpa.Add_Click({ $script:action = 'OPEN_IPA'; $f.Close() })
$lnkRuntime.Add_Click({ $script:action = 'RUNTIME'; $f.Close() })
$lnkUpdates.Add_Click({ $script:action = 'CHECK'; $f.Close() })
$lnkReleases.Add_Click({ $script:action = 'RELEASES'; $f.Close() })
$lnkRemove.Add_Click({ Show-InstalledApps })
$btnUpdate.Add_Click({ $script:action = 'UPDATE'; $f.Close() })

$btnPlay.Add_Click({
    if (-not (HasFile '__ROOT__' ('bin\' + (BuildExe $script:build)))) {
        [System.Windows.Forms.MessageBox]::Show(
            ('The ' + (BuildName $script:build) + ' build is not installed.' + [Environment]::NewLine + [Environment]::NewLine +
             'Put ' + (BuildExe $script:build) + ' in the bin folder, then press PLAY again.'),
            'Pocket-iOS',
            [System.Windows.Forms.MessageBoxButtons]::OK,
            [System.Windows.Forms.MessageBoxIcon]::Warning
        )
        return
    }
    if (-not (HasFile $tbGame.Text 'game_scarlett_master.exe')) {
        BrowseGame
        if (-not (HasFile $tbGame.Text 'game_scarlett_master.exe')) { return }
    }
    if (-not (HasFile $tbVm.Text 'Disk.img')) {
        $ans = [System.Windows.Forms.MessageBox]::Show(
            'No virtual iPhone (Disk.img) yet.' + [Environment]::NewLine + [Environment]::NewLine +
            'Yes  = choose a drive for the new VM, then open the guided iOS 27 VM maker' + [Environment]::NewLine +
            'No   = browse for an existing Disk.img folder',
            'Pocket-iOS',
            [System.Windows.Forms.MessageBoxButtons]::YesNoCancel,
            [System.Windows.Forms.MessageBoxIcon]::Question
        )
        if ($ans -eq 'Yes') {
            $dest = ChooseNewVmFolder ''
            if (-not $dest) { return }
            $script:newVmFolder = $dest
            $script:action = 'CREATE_VM'; $f.Close(); return
        }
        if ($ans -eq 'No') {
            BrowseVm
            if (-not (HasFile $tbVm.Text 'Disk.img')) { return }
        } else { return }
    }
    $waiting = $script:queueCount + $script:droppedIpas.Count
    if ($waiting -gt 0) {
        $ans = [System.Windows.Forms.MessageBox]::Show(
            "$waiting app(s) are waiting to install." + [Environment]::NewLine + [Environment]::NewLine +
            'Yes = install them now, with a progress bar (this can take minutes)' + [Environment]::NewLine +
            'No  = play now, install later from step 3',
            'Pocket-iOS',
            [System.Windows.Forms.MessageBoxButtons]::YesNoCancel,
            [System.Windows.Forms.MessageBoxIcon]::Question
        )
        if ($ans -eq 'Cancel') { return }
        if ($ans -eq 'Yes') { Install-Queue }
    }
    $script:action = 'PLAY'
    $f.Close()
})

# ---------- drag and drop on every control ----------
$enterHandler = {
    param($s, $e)
    if ($e.Data.GetDataPresent([System.Windows.Forms.DataFormats]::FileDrop)) { $e.Effect = 'Copy' }
}
$dropHandler = {
    param($s, $e)
    $items = $e.Data.GetData([System.Windows.Forms.DataFormats]::FileDrop)
    foreach ($p in $items) {
        if (HasFile $p 'game_scarlett_master.exe') { $tbGame.Text = $p }
        elseif (HasFile $p 'Disk.img') { $tbVm.Text = $p }
        elseif ($p -like '*.ipa') { $script:droppedIpas += $p }
    }
    RefreshStatus
}

function EnableDrop($c) {
    $c.AllowDrop = $true
    $c.Add_DragEnter($enterHandler)
    $c.Add_DragDrop($dropHandler)
    foreach ($child in $c.Controls) { EnableDrop $child }
}

# ---------- update check poll ----------
$script:ticks = 0
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 700
$timer.Add_Tick({
    $script:ticks++
    if (HasPath '__STATE__') {
        $line = ''
        try { $line = (Get-Content -LiteralPath '__STATE__' -TotalCount 1) } catch {}
        if ($line -like 'AVAILABLE *') {
            $updLabel.Text = 'Version ' + ($line -replace '^AVAILABLE ', '') + ' is ready. You have v__VER__.'
            $updCard.Visible = $true
            $timer.Stop()
        } elseif ($line -like 'CURRENT *') {
            $updLabel.Text = 'You have the newest version (v__VER__). Press Runtime to refresh the game files.'
            $updLabel.ForeColor = $green
            $updLabel.Size = New-Object System.Drawing.Size(412, 36)
            $btnUpdate.Visible = $false
            $updCard.BackColor = [System.Drawing.Color]::FromArgb(18, 22, 33)
            $updCard.Visible = $true
            $timer.Stop()
        } elseif ($line -like 'OFFLINE*') {
            $updCard.Visible = $true
            $updLabel.Text = 'Update check skipped (offline). You can still play.'
            $updLabel.ForeColor = $dim
            $updLabel.Size = New-Object System.Drawing.Size(412, 36)
            $btnUpdate.Visible = $false
            $updCard.BackColor = [System.Drawing.Color]::FromArgb(18, 22, 33)
            $timer.Stop()
        }
    } elseif ($script:ticks -gt 25) {
        $updCard.Visible = $true
        $updLabel.Text = 'Could not reach GitHub. You can still play.'
        $updLabel.ForeColor = $dim
        $updLabel.Size = New-Object System.Drawing.Size(412, 36)
        $btnUpdate.Visible = $false
        $updCard.BackColor = [System.Drawing.Color]::FromArgb(18, 22, 33)
        $timer.Stop()
    }
})
$timer.Start()

EnableDrop $f
$prog.BringToFront()

[void]$f.ShowDialog()
Write-Output ('ACTION=' + $script:action)
Write-Output ('BUILD=' + $script:build)
Write-Output ('GAME_DIR=' + $tbGame.Text)
Write-Output ('VPHONE_VM=' + $tbVm.Text)
if ($script:newVmFolder) { Write-Output ('VM_NEW=' + $script:newVmFolder) }
foreach ($ipa in $script:droppedIpas) { Write-Output ('DROP_IPA=' + $ipa) }
