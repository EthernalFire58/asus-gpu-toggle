# Installs asus-gpu-toggle for the current user. No administrator rights needed.
#
#   .\install.ps1                        install, with a Start menu entry
#   .\install.ps1 -Hotkey Ctrl+Alt+G     also start it with a keyboard shortcut
#   .\install.ps1 -Uninstall             remove it
param([string]$Hotkey, [switch]$Uninstall)

$ErrorActionPreference = 'Stop'
$target = Join-Path $env:LOCALAPPDATA 'Programs\asus-gpu-toggle'
$data = Join-Path $env:LOCALAPPDATA 'asus-gpu-toggle'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'GPU Toggle.lnk'
$exe = Join-Path $target 'asus-gpu-toggle.exe'

if ($Uninstall) {
    if (Test-Path $shortcut) { Remove-Item $shortcut }
    if (Test-Path $exe) { Remove-Item $exe }
    if ((Test-Path $target) -and -not (Get-ChildItem $target -Force)) { Remove-Item $target }
    foreach ($name in 'config.ini', 'log.txt', 'lock', 'last', 'notice', 'confirm') {
        $file = Join-Path $data $name
        if (Test-Path $file) { Remove-Item $file }
    }
    if ((Test-Path $data) -and -not (Get-ChildItem $data -Force)) { Remove-Item $data }
    'Removed.'
    return
}

$source = Join-Path $PSScriptRoot 'asus-gpu-toggle.exe'
if (-not (Test-Path $source)) { throw 'asus-gpu-toggle.exe must be next to this script. Download the zip from the Releases page.' }
New-Item -ItemType Directory -Force $target | Out-Null
Copy-Item $source $exe -Force

$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
$link.WorkingDirectory = $target
$link.Description = 'Switch between Eco and Standard GPU mode'
if ($Hotkey) { $link.Hotkey = $Hotkey }
$link.Save()

"Installed: $exe"
if ($Hotkey) { "Shortcut:  $Hotkey" }
''
& $exe --status | Out-String
