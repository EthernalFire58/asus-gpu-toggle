//! The part that needs root. Started through pkexec, or by systemd at boot:
//!
//!   asus-gpu-toggle --root eco|standard     switch now
//!   asus-gpu-toggle --root eco-at-boot      switch at the next boot, before the desktop starts
//!   asus-gpu-toggle --root boot             do what eco-at-boot asked for
//!   asus-gpu-toggle --root eco-now          close the desktop, switch, and open it again
//!   asus-gpu-toggle --root eco-now-run UID  the part of eco-now that outlives the desktop
//!
//! It takes nothing else from the caller, and answers with an exit code and a text on stdout.

use std::fs::{self, File};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::Duration;

use super::machine::{Machine, Os, Stop};

const STATE_DIR: &str = "/var/lib/asus-gpu-toggle";
const AT_BOOT: &str = "/var/lib/asus-gpu-toggle/eco-at-boot";
const LOCK: &str = "/run/asus-gpu-toggle.lock";
/// The caller's PATH is not trusted.
const PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin:/run/current-system/sw/bin";

pub struct Real;

impl Os for Real {
    fn write(&self, path: &Path, value: &str) -> io::Result<()> {
        fs::write(path, value)
    }

    fn run(&self, command: &str, args: &[&str]) -> bool {
        let mut c = Command::new(command);
        c.args(args).env_clear().env("PATH", PATH);
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        c.status().is_ok_and(|s| s.success())
    }

    fn sleep(&self, time: Duration) {
        thread::sleep(time);
    }
}

pub fn real() -> Machine<Real> {
    Machine { root: PathBuf::from("/"), os: Real }
}

fn is_root() -> bool {
    fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

/// A switch to Eco waits for the next boot.
pub fn queued() -> bool {
    Path::new(AT_BOOT).exists()
}

fn forget() {
    let _ = fs::remove_file(AT_BOOT);
}

/// Runs `--root ...`. `None` when the arguments are something else.
pub fn command(args: &[&str]) -> Option<ExitCode> {
    let ["--root", rest @ ..] = args else { return None };
    if !is_root() {
        eprintln!("--root needs root");
        return Some(ExitCode::FAILURE);
    }
    let Some(_lock) = lock() else {
        return Some(answer(Err(Stop::Failed("another switch is running".into()))));
    };
    Some(answer(match rest {
        ["eco"] => real().to_eco().inspect(|()| forget()),
        ["standard"] => {
            forget();
            real().to_standard()
        }
        ["eco-at-boot"] => fs::create_dir_all(STATE_DIR)
            .and_then(|()| fs::write(AT_BOOT, ""))
            .map_err(|e| Stop::Failed(format!("cannot write {AT_BOOT}: {e}"))),
        ["boot"] => at_boot(),
        ["eco-now"] => eco_now(),
        ["eco-now-run", uid] => eco_now_run(uid),
        _ => Err(Stop::Failed("unknown command".into())),
    }))
}

/// Waits a moment: `eco-now` still holds the lock when `eco-now-run` starts.
fn lock() -> Option<File> {
    let file = File::create(LOCK).ok()?;
    for _ in 0..20 {
        if file.try_lock().is_ok() {
            return Some(file);
        }
        thread::sleep(Duration::from_millis(100));
    }
    None
}

/// Hands over to systemd, because everything in the session ends with the desktop.
/// systemd also opens the desktop again, even if the switch fails, crashes or hangs.
fn eco_now() -> Result<(), Stop> {
    let m = real();
    m.may_go_eco()?;
    let exe = std::env::current_exe().map_err(|e| Stop::Failed(e.to_string()))?;
    let caller = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|v| user_id(&std::env::var(v).ok()?));
    let uid = caller.ok_or_else(|| Stop::Failed("cannot tell whose desktop this is".into()))?.to_string();
    let args = [
        "--unit=asus-gpu-toggle-eco-now",
        "--collect",
        "--property=RuntimeMaxSec=90",
        "--property=ExecStopPost=systemctl --no-block start display-manager.service",
        &exe.to_string_lossy(),
        "--root",
        "eco-now-run",
        &uid,
    ];
    if m.os.run("systemd-run", &args) { Ok(()) } else { Err(Stop::Failed("systemd-run failed".into())) }
}

/// A normal user, never root.
fn user_id(text: &str) -> Option<u32> {
    text.parse().ok().filter(|uid| *uid != 0)
}

fn eco_now_run(uid: &str) -> Result<(), Stop> {
    let uid = user_id(uid).ok_or_else(|| Stop::Failed("not a user".into()))?;
    let m = real();
    m.may_go_eco()?;
    if !m.os.run("systemctl", &["stop", "display-manager.service"]) {
        return Err(Stop::Failed("cannot close the desktop".into()));
    }
    // The user's services live on for some seconds after the desktop. A new desktop that
    // starts in that time shares them with the old one, whose cleanup then takes away its
    // settings: KDE came back without any applications. So wait until they have ended.
    m.os.run("systemctl", &["stop", &format!("user@{uid}.service")]);
    retry(30, Duration::from_millis(500)).inspect(|()| forget())
}

/// Tries again while something still holds the card.
fn retry(times: u32, pause: Duration) -> Result<(), Stop> {
    let mut result = real().to_eco();
    for _ in 0..times {
        if !matches!(result, Err(Stop::Busy(_) | Stop::Failed(_))) {
            break;
        }
        thread::sleep(pause);
        result = real().to_eco();
    }
    result
}

fn at_boot() -> Result<(), Stop> {
    if !queued() {
        return Ok(());
    }
    forget(); // first, so that trouble here cannot repeat at every boot
    retry(5, Duration::from_secs(1))
}

fn answer(result: Result<(), Stop>) -> ExitCode {
    let (code, detail) = match result {
        Ok(()) => (0, String::new()),
        Err(Stop::Failed(why)) => (10, why),
        Err(Stop::Unsupported(why)) => (11, why),
        Err(Stop::Ultimate) => (12, String::new()),
        Err(Stop::XgMobile) => (13, String::new()),
        Err(Stop::Display) => (14, String::new()),
        Err(Stop::Supergfxd) => (15, String::new()),
        Err(Stop::Busy(names)) => (16, names.join("\n")),
        Err(Stop::NeedsRestart) => (17, String::new()),
    };
    if !detail.is_empty() {
        println!("{detail}");
    }
    ExitCode::from(code)
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    Done(Result<(), Stop>),
    /// The password prompt was dismissed, or nothing could show one.
    Denied,
}

/// Has root carry out `command`.
pub fn ask(command: &str) -> Reply {
    let failed = |why: String| Reply::Done(Err(Stop::Failed(why)));
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return failed(e.to_string()),
    };
    let mut c = if is_root() {
        Command::new(exe)
    } else {
        let mut c = Command::new("pkexec");
        c.arg(exe);
        c
    };
    match c.args(["--root", command]).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(out) => parse(out.status.code(), String::from_utf8_lossy(&out.stdout).trim()),
        Err(e) => failed(format!("cannot start pkexec: {e}")),
    }
}

fn parse(code: Option<i32>, detail: &str) -> Reply {
    Reply::Done(Err(match code {
        Some(0) => return Reply::Done(Ok(())),
        Some(126 | 127) => return Reply::Denied,
        Some(10) => Stop::Failed(detail.into()),
        Some(11) => Stop::Unsupported(detail.into()),
        Some(12) => Stop::Ultimate,
        Some(13) => Stop::XgMobile,
        Some(14) => Stop::Display,
        Some(15) => Stop::Supergfxd,
        Some(16) => Stop::Busy(detail.lines().map(str::to_owned).collect()),
        Some(17) => Stop::NeedsRestart,
        other => Stop::Failed(format!("the root helper ended with {other:?}")),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_answers() {
        assert_eq!(parse(Some(0), ""), Reply::Done(Ok(())));
        assert_eq!(parse(Some(126), ""), Reply::Denied);
        assert_eq!(parse(Some(16), "a\nb c"), Reply::Done(Err(Stop::Busy(vec!["a".into(), "b c".into()]))));
        assert!(matches!(parse(None, ""), Reply::Done(Err(Stop::Failed(_)))));
    }

    #[test]
    fn only_normal_users() {
        assert_eq!(user_id("1000"), Some(1000));
        for bad in ["0", "", "-1", "1000.service", "a"] {
            assert_eq!(user_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn leaves_other_arguments_alone() {
        assert!(command(&["--eco"]).is_none() && command(&[]).is_none());
    }
}
