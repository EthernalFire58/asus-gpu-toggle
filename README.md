# asus-gpu-toggle

[Türkçe](README.tr.md)

Switch an ASUS laptop between **Eco** (discrete GPU off) and **Standard** (discrete GPU on) with one key, and see the result on screen. For Windows, and experimentally for [Linux](#linux).

![The notices: Eco, Standard, GPU in use](docs/notices.png)

Armoury Crate can do this too, but you have to open it and click through. This is a 1 MB program that starts when you press a key, switches, shows a notice and exits. Nothing stays in the background, it needs no administrator rights, and it leaves the ASUS services alone.

## Will it work on my laptop?

It should work on ASUS laptops with a discrete GPU whose firmware has ASUS's Eco switch, with or without a MUX. It asks the firmware what is there and stops if it finds no switch it knows.

| Series | Status |
| --- | --- |
| ROG Strix G16 G614JZ (2023, RTX 4080) | Tested |
| Other ROG and TUF | Uses the same device IDs; not tested |
| Vivobook, Zenbook, ProArt, ExpertBook | Uses that family's own IDs, taken from G-Helper; not tested |
| Laptops without a discrete GPU | Not supported |

To check yours without changing anything, run this in PowerShell:

```powershell
.\asus-gpu-toggle.exe --status | Out-String
```

Please [open an issue](https://github.com/EthernalFire58/asus-gpu-toggle/issues) with that output and whether switching worked, so the table can grow.

On Windows you need Windows 10 or 11, 64-bit, and ASUS System Control Interface, the driver that comes with Armoury Crate and MyASUS. The table is about Windows; see [Linux](#linux) for the state there.

## Install

1. Download the Windows zip from [Releases](https://github.com/EthernalFire58/asus-gpu-toggle/releases/latest) and extract it.
2. In that folder, run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install.ps1
   ```

The program is not code-signed, so Windows may warn you about it. The SHA-256 of the zip is on the release page, and you can [build it yourself](#build).

## Assign a key

**A ROG key (M1 to M5), through Armoury Crate**

1. Open the customizable hotkeys page in Armoury Crate's system settings.
2. Open the list for the key you want and scroll to **Quick launch app** at the bottom.
3. Choose **Select App to link**, then **GPU Toggle**. If you are asked for a file, pick `%LOCALAPPDATA%\Programs\asus-gpu-toggle\asus-gpu-toggle.exe`.

Do not pick "Do nothing": the key then sends nothing at all.

**Any keyboard shortcut**

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Hotkey Ctrl+Alt+G
```

## When it refuses to switch

Going to Eco cuts the power to the discrete GPU. These checks come first:

- **Programs are using the GPU:** it names one and asks you to press again within 6 seconds.
- **It cannot tell what is using the GPU:** it also asks for a second press. This is the case on AMD graphics cards, because the check uses NVIDIA's `nvidia-smi`.
- **A display is connected to the discrete GPU, or XG Mobile is on:** it does not switch.
- **Ultimate mode is on:** it does not switch. Leaving Ultimate needs a restart, so do that in Armoury Crate.

The program only ever writes to the Eco switch. It never changes the MUX.

## Commands

| Command | What it does |
| --- | --- |
| `asus-gpu-toggle` | Switches to the other mode |
| `--eco`, `--standard` | Switches to that mode |
| `--status` | Prints what was detected |
| `--preview eco`, `standard` or `warning` | Shows a notice without switching |
| `--add-shortcut`, `--remove-shortcut` | Windows: the Start menu entry that Armoury Crate needs. `install.ps1` adds it for you |

## Settings

Optional. On Windows, create `%LOCALAPPDATA%\asus-gpu-toggle\config.ini`:

```ini
; en or tr. Leave it out to follow Windows.
language = en
; auto: ask when the GPU is in use or that is unknown. always, never
confirm = auto
; bottom, center, top
position = bottom
; how long the notice stays, 500 to 10000
duration_ms = 2000
```

The log is `log.txt` in the same folder.

## Linux

> **Experimental.** Save your work before the first switch, and please [report how it goes](https://github.com/EthernalFire58/asus-gpu-toggle/issues/new/choose).

| Laptop | System | Driver | Result |
| --- | --- | --- | --- |
| ROG Strix G16 G614JZ (RTX 4080) | CachyOS, kernel 7.1, KDE Plasma on Wayland | nouveau | To Standard: works from the desktop. To Eco: works with the desktop closed; with it open, KDE holds the card |
| Any | Any | NVIDIA's own driver | Tested only against a simulated laptop |

It uses the switch that the kernel's ASUS drivers offer (`asus-armoury`, or `asus-nb-wmi` on older kernels), so any distribution with systemd should do. It also needs `pkexec` (polkit) and `notify-send` (libnotify), which most desktops have.

```sh
tar xf asus-gpu-toggle-*-linux-x64.tar.gz
cd asus-gpu-toggle
sudo ./install.sh
```

The installer prints what it found. `supported: yes` means your kernel offers the switch.

**The key.** To Linux, M3 is a "mute microphone" key. In KDE Plasma the installer asks what you want:

- **M3:** press Enter. The installer moves the key from the microphone to this program. Meta + Volume Mute still mutes the microphone.
- **Another key:** type it, for example `Meta+G`. It does not take keys that something else uses.
- **By hand:** type `n`, then add a shortcut for the command `/usr/local/bin/asus-gpu-toggle` in System Settings yourself.

To change it later, run `asus-gpu-toggle --setup-key`. `asus-gpu-toggle --unbind-key` gives M3 back to the microphone. On other desktops, add the shortcut by hand.

To help with testing, run [`scripts/test-linux.sh`](scripts/test-linux.sh) instead. It installs the program, switches both ways, and writes a report without serial numbers that you can attach to an issue:

```sh
curl -fLO https://raw.githubusercontent.com/EthernalFire58/asus-gpu-toggle/main/scripts/test-linux.sh
bash test-linux.sh
```

What differs from Windows:

- The graphics driver has to be unloaded before the card loses power, which is only possible while nothing uses the card. The program never closes anything for you. It names what is using the card, and a second press leaves the switch to the next restart.
- KDE holds every graphics card. When nothing else uses the discrete one, the program tells KDE that the card was unplugged, so that KDE lets go of it while your programs stay open. **This is new and has not been tested on a real desktop yet**, so save your work first. If KDE does not let go, nothing changes.
- If that is not enough, `asus-gpu-toggle --eco-now` closes the desktop, switches, and opens it again, without a restart. It asks first, because every open program is closed. A second press of the key leaves the switch to the next restart instead.
- The person logged in at the laptop can switch without a password. The [polkit rule](packaging/linux/io.github.ethernalfire58.asus-gpu-toggle.policy) covers this program only.
- It does not run next to `supergfxd`. If you already use [supergfxctl](https://gitlab.com/asus-linux/supergfxctl), you do not need this.

Settings are in `~/.config/asus-gpu-toggle/config.ini` and the log is `~/.local/state/asus-gpu-toggle/log.txt`. To remove it, run `sudo ./install.sh --uninstall`.

## Known limits

On Windows:


- The notice does not appear over games in exclusive fullscreen.
- Armoury Crate may keep showing the old mode until you reopen it, and may apply its own mode after a restart.
- On some models the discrete GPU does not come back cleanly after Eco. G-Helper has fixes for a few of them; this program does not. Restarting the laptop normally helps.

## Build

With [Rust](https://rustup.rs) 1.89 or later and the Visual Studio C++ build tools:

```powershell
cargo test
cargo build --release
```

On Linux only Rust is needed. `python scripts/package.py linux` builds the Linux archive, on Windows too.

`unsafe` is denied for the whole project except one call in [`src/windows/driver.rs`](src/windows/driver.rs): Windows' `DeviceIoControl` has no safe equivalent.

To add a language, add a `Text` in [`src/text.rs`](src/text.rs).

## Credits and license

The firmware device IDs and the knowledge of how each series behaves come from [G-Helper](https://github.com/seerge/g-helper) by seerge. The safe order of steps on Linux follows [supergfxctl](https://gitlab.com/asus-linux/supergfxctl) by the asus-linux project. If you want fans, power limits and lighting as well, use G-Helper.

[GPL-3.0-or-later](LICENSE), in line with G-Helper. There is no warranty: this program changes a firmware setting, and you use it at your own risk.

This project is not affiliated with ASUS. ASUS, ROG, TUF and Armoury Crate are trademarks of ASUSTeK Computer Inc.
