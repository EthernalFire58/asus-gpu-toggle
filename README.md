# asus-gpu-toggle

[Türkçe](README.tr.md)

Switch an ASUS laptop between **Eco** (discrete GPU off) and **Standard** (discrete GPU on) with one key, and see the result on screen.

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

You need Windows 10 or 11, 64-bit, and ASUS System Control Interface, the driver that comes with Armoury Crate and MyASUS.

## Install

1. Download the zip from [Releases](https://github.com/EthernalFire58/asus-gpu-toggle/releases/latest) and extract it.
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

## Settings

Optional. Create `%LOCALAPPDATA%\asus-gpu-toggle\config.ini`:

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

## Known limits

- The notice does not appear over games in exclusive fullscreen.
- Armoury Crate may keep showing the old mode until you reopen it, and may apply its own mode after a restart.
- On some models the discrete GPU does not come back cleanly after Eco. G-Helper has fixes for a few of them; this program does not. Restarting the laptop normally helps.

## Build

With [Rust](https://rustup.rs) 1.89 or later and the Visual Studio C++ build tools:

```powershell
cargo test
cargo build --release
```

`unsafe` is denied for the whole project except one call in [`src/driver.rs`](src/driver.rs): Windows' `DeviceIoControl` has no safe equivalent.

To add a language, add a `Text` in [`src/text.rs`](src/text.rs).

## Credits and license

The firmware device IDs and the knowledge of how each series behaves come from [G-Helper](https://github.com/seerge/g-helper) by seerge. If you want fans, power limits and lighting as well, use G-Helper.

[GPL-3.0-or-later](LICENSE), in line with G-Helper. There is no warranty: this program changes a firmware setting, and you use it at your own risk.

This project is not affiliated with ASUS. ASUS, ROG, TUF and Armoury Crate are trademarks of ASUSTeK Computer Inc.
