# Builds dist\asus-gpu-toggle-<version>-windows-x64.zip without local folder names inside the program.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$sep = [string][char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargoHome=cargo$sep--remap-path-prefix=$root=src$sep-Ctarget-feature=+crt-static"
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'build failed' }
} finally {
    Pop-Location
    Remove-Item Env:\CARGO_ENCODED_RUSTFLAGS
}
$version = (Select-String (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist 'asus-gpu-toggle'
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item (Join-Path $target 'release\asus-gpu-toggle.exe'), (Join-Path $root 'install.ps1'), (Join-Path $root 'LICENSE'), (Join-Path $root 'README.md'), (Join-Path $root 'README.tr.md') $stage -Force
$zip = Join-Path $dist "asus-gpu-toggle-$version-windows-x64.zip"
Compress-Archive -Path $stage -DestinationPath $zip -Force
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$hash  $(Split-Path $zip -Leaf)" | Set-Content "$zip.sha256" -Encoding ascii
Get-Item $zip, "$zip.sha256" | Select-Object Name, Length