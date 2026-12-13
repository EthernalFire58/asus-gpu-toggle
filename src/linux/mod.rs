//! Linux: the kernel's ASUS drivers, and desktop notifications.

mod kde;
mod machine;
mod notify;
mod root;

use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::{Config, Confirm};
use crate::draw::{Icon, Notice};
use crate::switch::{Request, Situation, Usage, Verdict, judge};
use crate::{App, Show};
use machine::{DESKTOP_HELPERS, Stop};
use root::Reply;

pub use root::command as root_command;

fn home(variable: &str, fallback: &str) -> PathBuf {
    let base = match std::env::var_os(variable).map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir,
        _ => std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from).join(fallback),
    };
    base.join("asus-gpu-toggle")
}

pub fn data_dir() -> PathBuf {
    home("XDG_STATE_HOME", ".local/state")
}

pub fn config_file() -> PathBuf {
    home("XDG_CONFIG_HOME", ".config").join("config.ini")
}

pub fn locale() -> String {
    let set = |v: &&str| std::env::var(v).ok().filter(|s| !s.is_empty());
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(set).unwrap_or_default()
}

pub fn attach_terminal() {}

/// UTC: the standard library does not know the time zone.
pub fn time_text() -> String {
    utc(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

fn utc(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Days to date, after Howard Hinnant's `civil_from_days`.
    let z = days + 719_468;
    let (era, day_of_era) = (z / 146_097, z % 146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let m = (5 * day_of_year + 2) / 153;
    let (day, month) = (day_of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

pub fn show_notices(incoming: Receiver<Notice>, _: &Config, _: Box<dyn Fn() -> bool>) -> Result<(), String> {
    notify::run(incoming)
}

pub fn status() -> String {
    let m = root::real();
    let supported = match m.eco() {
        None => "supported: no (the kernel offers no dgpu_disable)".into(),
        Some(eco) => format!("supported: yes\neco: {eco}"),
    };
    let card = match m.dgpu() {
        Err(e) => format!("unclear, {e}"),
        Ok(None) => "not on the PCI bus".into(),
        Ok(Some(gpu)) => {
            format!("{gpu:?}\ndisplay on dGPU: {}\nyour programs on dGPU: {:?}", m.display_on(&gpu), m.users(&gpu))
        }
    };
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    format!(
        "model: {}\nkernel: {}\n{supported}\nmux: {:?}\nXG Mobile: {}\ndGPU: {card}\nEco at next restart: {}",
        m.model(),
        kernel.trim(),
        m.mux(),
        m.xg_mobile_active(),
        root::queued()
    )
}

pub fn perform(app: &App, request: Request, confirmed: bool, show: Show) -> bool {
    let t = app.text;
    let m = root::real();
    let Some(eco) = m.eco() else {
        return app.fail(show, t.no_attribute, "the kernel offers no dgpu_disable");
    };
    let target = request.target(eco);
    let (icon, title, done) = app.mode(target);
    let situation = Situation {
        eco,
        target,
        mux: m.mux(),
        display_on_dgpu: matches!(m.dgpu(), Ok(Some(gpu)) if m.display_on(&gpu)),
        xg_mobile: m.xg_mobile_active(),
        confirmed,
        // The root part never switches off a card in use, so usage needs no question here.
        confirm: if app.config.confirm == Confirm::Always { Confirm::Always } else { Confirm::Never },
    };
    match judge(&situation, || Usage::Idle) {
        Verdict::Go => {}
        Verdict::AlreadyThere => {
            if request == Request::Standard && root::queued() {
                root::ask("standard"); // cancels the switch waiting for a restart
            }
            show(icon, title, done, app.config.duration_ms);
            return true;
        }
        Verdict::UltimateActive => return stopped(app, show, Stop::Ultimate),
        Verdict::DisplayOnDgpu => return stopped(app, show, Stop::Display),
        Verdict::XgMobile => return stopped(app, show, Stop::XgMobile),
        Verdict::Confirm(_) => {
            app.store.stamp("confirm");
            show(Icon::Warning, t.unknown_use, t.press_again, 5000);
            return false;
        }
    }

    show(icon, title, t.switching, 60_000);
    match root::ask(if target { "eco" } else { "standard" }) {
        Reply::Denied => app.fail(show, t.no_permission, "pkexec was refused"),
        Reply::Done(Ok(())) => {
            app.store.log(if target { "standard -> eco" } else { "eco -> standard" });
            show(icon, title, done, app.config.duration_ms);
            true
        }
        // The second press on a card in use: leave it to the next boot.
        Reply::Done(Err(Stop::Busy(_))) if confirmed => match root::ask("eco-at-boot") {
            Reply::Done(Ok(())) => {
                app.store.log("eco queued for the next boot");
                show(Icon::Eco, t.queued, t.queued_hint, 4000);
                true
            }
            other => app.fail(show, t.unchanged, &format!("cannot queue: {other:?}")),
        },
        Reply::Done(Err(stop)) => stopped(app, show, stop),
    }
}

fn ask_user(question: &str) -> Option<String> {
    if !std::io::stdin().is_terminal() {
        return None;
    }
    print!("{question} ");
    let _ = std::io::stdout().flush();
    let mut reply = String::new();
    // Zero bytes mean that the input has ended, unlike a bare Enter.
    let read = std::io::stdin().lock().read_line(&mut reply).ok()?;
    (read > 0).then(|| reply.trim().to_owned())
}

fn say(result: Result<String, String>) -> bool {
    match &result {
        Ok(m) => println!("{m}"),
        Err(m) => eprintln!("{m}"),
    }
    result.is_ok()
}

/// `--bind-key`, `--unbind-key`
pub fn bind_key(app: &App, key: &str) -> bool {
    say(kde::bind(key, app.text))
}

pub fn unbind_key(app: &App) -> bool {
    say(kde::unbind(app.text))
}

/// `--setup-key`: the installer's question. Anything but KDE is set up by hand.
pub fn setup_key(app: &App) -> bool {
    let t = app.text;
    if !kde::running() {
        println!("{}", t.key_by_hand);
        return true;
    }
    for _ in 0..3 {
        let Some(reply) = ask_user(t.key_question) else { break };
        let key = match reply.to_lowercase().as_str() {
            "n" | "no" | "h" | "hayır" => break,
            "" => "M3",
            _ => &reply,
        };
        if bind_key(app, key) {
            return true;
        }
    }
    println!("{}", t.key_by_hand);
    true
}

/// `--eco-now`: for when the desktop does not let go of the card. Asks first, because closing
/// the desktop closes every program in it.
pub fn eco_now(app: &App) -> bool {
    let t = app.text;
    let m = root::real();
    if m.eco() == Some(true) {
        println!("{}: {}", t.eco, t.gpu_off);
        return true;
    }
    let Some(reply) = ask_user(t.closes_everything) else {
        eprintln!("{}", t.needs_terminal);
        return false;
    };
    if !["y", "yes", "e", "evet"].contains(&reply.to_lowercase().as_str()) {
        println!("{}", t.nothing_changed);
        return false;
    }
    let result = root::ask("eco-now");
    app.store.log(&format!("eco-now: {result:?}"));
    match result {
        Reply::Done(Ok(())) => true,
        other => {
            eprintln!("{}: {other:?}", t.failed);
            false
        }
    }
}

/// Leaves out helpers that hold the card on behalf of the desktop, unless there is nothing else to name.
fn telling(names: &[String]) -> Vec<&str> {
    let helper = |n: &&str| DESKTOP_HELPERS.contains(n);
    let all = || names.iter().map(String::as_str);
    if all().all(|n| helper(&n)) { all().collect() } else { all().filter(|n| !helper(n)).collect() }
}

/// Explains why nothing was switched.
fn stopped(app: &App, show: Show, stop: Stop) -> bool {
    let t = app.text;
    let why = format!("{stop:?}");
    match stop {
        Stop::Ultimate => app.refuse(show, t.ultimate, t.ultimate_hint, &why),
        Stop::XgMobile => app.refuse(show, t.xgm, t.xgm_hint, &why),
        Stop::Display => app.refuse(show, t.display, t.display_hint, &why),
        Stop::Supergfxd => app.refuse(show, t.supergfxd, t.supergfxd_hint, &why),
        Stop::Busy(names) => {
            app.store.stamp("confirm");
            app.refuse(show, t.busy, &format!("{}\n{}", telling(&names).join(", "), t.at_restart), &why)
        }
        Stop::Unsupported(_) => app.fail(show, t.unsupported, &why),
        Stop::Failed(_) => app.fail(show, t.unchanged, &why),
        Stop::NeedsRestart => app.refuse(show, t.standard, t.needs_restart, &why),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_the_programs_that_matter() {
        // Seen on KDE Plasma 6 with Wayland.
        let names = ["Xwayland", "kwin_wayland", "systemd", "systemd-logind"].map(String::from);
        assert_eq!(super::telling(&names), ["kwin_wayland"]);
        assert_eq!(super::telling(&names[2..]), ["systemd", "systemd-logind"]);
    }

    #[test]
    fn dates() {
        assert_eq!(super::utc(0), "1970-01-01 00:00:00Z");
        assert_eq!(super::utc(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(super::utc(1_796_169_599), "2026-12-01 23:59:59Z");
    }
}
