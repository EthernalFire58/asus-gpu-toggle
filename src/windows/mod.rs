//! Windows: ASUS's own driver, and a notice window like Armoury Crate's.

mod driver;
mod firmware;
mod shortcut;
mod system;
mod window;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::draw::{Icon, Notice};
use crate::switch::{Request, Situation, Usage, Verdict, judge};
use crate::{App, Show};
use driver::AtkAcpi;
use firmware::Laptop;

pub use system::locale;

/// Commands that exist only on Windows.
pub fn extra_command(args: &[&str]) -> Option<Result<String, String>> {
    let result = match args {
        ["--add-shortcut"] => shortcut::add(),
        ["--remove-shortcut"] => shortcut::remove(),
        _ => return None,
    };
    Some(result.map_err(|e| e.to_string()))
}

/// Turning the dGPU off takes 12 s on some laptops.
const SWITCH_LIMIT: Duration = Duration::from_secs(30);

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("asus-gpu-toggle")
}

pub fn config_file() -> PathBuf {
    data_dir().join("config.ini")
}

pub fn time_text() -> String {
    let t = winsafe::GetLocalTime();
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

/// A windowed program has no terminal of its own: print to the one it was started from.
pub fn attach_terminal() {
    let _ = winsafe::AttachConsole(winsafe::PidParent::Parent);
}

pub fn show_notices(incoming: Receiver<Notice>, config: &Config, replaced: Box<dyn Fn() -> bool>) -> Result<(), String> {
    window::run(incoming, config.position, replaced).map_err(|e| e.to_string())
}

pub fn status() -> String {
    let model = system::model();
    let found = match AtkAcpi::open() {
        Err(e) => format!("driver: {e}"),
        Ok(driver) => match Laptop::detect(driver, &model) {
            None => "driver: ok\nsupported: no".into(),
            Some(l) => format!(
                "driver: ok\nsupported: yes ({:?} device IDs)\neco: {:?}\nmux: {:?}\ndisplay on dGPU: firmware {}, Windows {}\nXG Mobile: {}\nprograms on dGPU: {:?}",
                l.family, l.eco(), l.mux(), l.display_on_dgpu(), system::display_on_nvidia(), l.xg_mobile_active(), system::dgpu_usage()
            ),
        },
    };
    format!("model: {model}\n{found}")
}

pub fn perform(app: &App, request: Request, confirmed: bool, show: Show) -> bool {
    let t = app.text;
    let driver = match AtkAcpi::open() {
        Ok(d) => d,
        Err(e) => return app.fail(show, t.no_driver, &format!("cannot open the ASUS driver: {e}")),
    };
    let Some(laptop) = Laptop::detect(driver, &system::model()) else {
        return app.fail(show, t.unsupported, "no Eco switch on this laptop");
    };
    let Some(eco) = laptop.eco() else {
        return app.fail(show, t.unreadable, "unexpected Eco value");
    };
    let target = request.target(eco);
    let (icon, title, done) = app.mode(target);

    let situation = Situation {
        eco,
        target,
        mux: laptop.mux(),
        display_on_dgpu: laptop.display_on_dgpu() || system::display_on_nvidia(),
        xg_mobile: laptop.xg_mobile_active(),
        confirmed,
        confirm: app.config.confirm,
    };
    match judge(&situation, system::dgpu_usage) {
        Verdict::Go => {}
        Verdict::AlreadyThere => {
            show(icon, title, done, app.config.duration_ms);
            return true;
        }
        Verdict::UltimateActive => return app.refuse(show, t.ultimate, t.ultimate_hint, "Ultimate mode"),
        Verdict::DisplayOnDgpu => return app.refuse(show, t.display, t.display_hint, "a display is connected to the dGPU"),
        Verdict::XgMobile => return app.refuse(show, t.xgm, t.xgm_hint, "XG Mobile in use"),
        Verdict::Confirm(usage) => {
            app.store.log(&format!("asking to confirm: {usage:?}"));
            app.store.stamp("confirm");
            let (title, first) = match &usage {
                Usage::Busy(names) if names.len() > 1 => (t.busy, format!("{} +{}", names[0], names.len() - 1)),
                Usage::Busy(names) => (t.busy, names.concat()),
                Usage::Idle | Usage::Unknown => (t.unknown_use, t.close_apps.to_owned()),
            };
            show(Icon::Warning, title, &format!("{first}\n{}", t.press_again), 5000);
            return false;
        }
    }

    show(icon, title, t.switching, SWITCH_LIMIT.as_millis() as u64 + 5000);
    let start = Instant::now();
    let reply = laptop.set_eco(target);
    let mut changed = laptop.eco() == Some(target);
    while !changed && reply.is_ok() && start.elapsed() < SWITCH_LIMIT {
        thread::sleep(Duration::from_millis(200));
        changed = laptop.eco() == Some(target);
    }
    app.store.log(&format!(
        "{} -> {}: changed={changed} reply={reply:?} ms={}",
        if eco { "eco" } else { "standard" },
        if target { "eco" } else { "standard" },
        start.elapsed().as_millis()
    ));
    if !changed {
        show(Icon::Warning, t.failed, t.unchanged, 3500);
        return false;
    }
    show(icon, title, done, app.config.duration_ms);
    true
}
