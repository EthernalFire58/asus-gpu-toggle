//! What Windows knows: model name, language, attached displays, programs on the dGPU.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use winsafe::{self as w, co};

use crate::switch::Usage;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Parts of Windows and the drivers. They cope with the dGPU disappearing.
const HARMLESS: &[&str] = &[
    "applicationframehost", "asussmartdisplaycontrol", "crossdeviceresume", "csrss", "dwm", "explorer", "lockapp",
    "nvcontainer", "searchhost", "shellexperiencehost", "shellhost", "startmenuexperiencehost", "systemsettings",
    "textinputhost",
];

fn registry_text(root: &w::HKEY, key: &str, value: &str) -> Option<String> {
    match root.RegGetValue(Some(key), Some(value), co::RRF::RT_REG_SZ).ok()? {
        w::RegistryValue::Sz(s) => Some(s),
        _ => None,
    }
}

pub fn model() -> String {
    registry_text(&w::HKEY::LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName").unwrap_or_default()
}

pub fn locale() -> String {
    registry_text(&w::HKEY::CURRENT_USER, r"Control Panel\International", "LocaleName").unwrap_or_default()
}

/// Second opinion next to the firmware's own display status.
pub fn display_on_nvidia() -> bool {
    // `map_while`: at the end of the list winsafe may return the same error forever.
    w::EnumDisplayDevices(None, None)
        .map_while(Result::ok)
        .any(|d| d.StateFlags.has(co::DISPLAY_DEVICE::ATTACHED_TO_DESKTOP) && d.DeviceString().to_uppercase().contains("NVIDIA"))
}

pub fn dgpu_usage() -> Usage {
    let windows = std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    run(windows.join(r"System32\nvidia-smi.exe"), &["-q", "-d", "PIDS"], Duration::from_secs(5)).map_or(Usage::Unknown, |out| parse(&out))
}

/// Output of a program that succeeded within `limit`.
fn run(exe: PathBuf, args: &[&str], limit: Duration) -> Option<String> {
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut out = Vec::new();
        pipe.read_to_end(&mut out).map(|_| out)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let out = reader.join().ok()?.ok()?;
    status.success().then(|| String::from_utf8_lossy(&out).into_owned())
}

fn parse(text: &str) -> Usage {
    let fields = || text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim(), v.trim()));
    if !fields().any(|(k, _)| k == "Processes" || k == "Process ID") {
        return Usage::Unknown; // no GPU found, or a format we do not know
    }
    let mut names: Vec<String> = Vec::new();
    for (_, path) in fields().filter(|(k, _)| *k == "Name") {
        let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
        let name = file.strip_suffix(".exe").unwrap_or(file);
        // "[Insufficient Permissions]" stands for system processes.
        if name.is_empty() || name.starts_with('[') || HARMLESS.contains(&name.to_lowercase().as_str()) || names.iter().any(|n| n == name) {
            continue;
        }
        names.push(name.to_owned());
    }
    if names.is_empty() { Usage::Idle } else { Usage::Busy(names) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_gpu() {
        assert_eq!(parse("Attached GPUs   : 1\nGPU 00000000:01:00.0\n    Processes        : None\n"), Usage::Idle);
    }

    #[test]
    fn unknown_output() {
        assert_eq!(parse(""), Usage::Unknown);
        assert_eq!(parse("No devices were found"), Usage::Unknown);
    }

    #[test]
    fn lists_programs_once_and_skips_windows() {
        let t = r"
    Processes
        Process ID            : 4120
            Type              : C+G
            Name              : C:\Program Files\Blender Foundation\blender.exe
        Process ID            : 900
            Name              : C:\Windows\explorer.exe
        Process ID            : 12
            Name              : [Insufficient Permissions]
        Process ID            : 4121
            Name              : C:\Program Files\Blender Foundation\blender.exe";
        assert_eq!(parse(t), Usage::Busy(vec!["blender".into()]));
    }

    #[test]
    fn slow_or_missing_program() {
        assert_eq!(run("no-such-program.exe".into(), &[], Duration::from_secs(1)), None);
        let start = Instant::now();
        assert_eq!(run("ping.exe".into(), &["-n", "10", "127.0.0.1"], Duration::from_millis(200)), None);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
