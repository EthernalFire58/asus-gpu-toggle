//! Switches an ASUS laptop between Eco (dGPU off) and Standard (dGPU on), shows a notice
//! on screen and exits. Meant to be started by a key; nothing stays in the background.
#![windows_subsystem = "windows"]

mod config;
mod draw;
mod driver;
mod firmware;
mod store;
mod switch;
mod system;
mod text;
mod window;

use std::process::ExitCode;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use config::Config;
use draw::{Icon, Notice};
use driver::AtkAcpi;
use firmware::Laptop;
use store::Store;
use switch::{Request, Situation, Usage, Verdict, judge};
use text::Text;

const HELP: &str = "\
asus-gpu-toggle - switch an ASUS laptop between Eco and Standard GPU mode

  asus-gpu-toggle              switch to the other mode
  asus-gpu-toggle --eco        turn the discrete GPU off
  asus-gpu-toggle --standard   turn the discrete GPU on
  asus-gpu-toggle --status     print what was detected, change nothing
  asus-gpu-toggle --preview eco|standard|warning [file.png]
                               show a notice, or save it as an image, change nothing
  asus-gpu-toggle --version";

/// A key held down starts the program again and again; ignore starts this soon after a switch.
const REPEAT_MS: u128 = 700;
/// How long "press again" stays valid.
const CONFIRM_MS: u128 = 6000;
/// Turning the dGPU off takes 12 s on some laptops.
const SWITCH_LIMIT: Duration = Duration::from_secs(30);

struct App {
    store: Store,
    config: Config,
    text: &'static Text,
}

fn main() -> ExitCode {
    let store = Store::open();
    let config = Config::parse(&store.config());
    let text = text::for_locale(&config.language.clone().unwrap_or_else(system::locale));
    let app = App { store, config, text };

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ok = match args[..] {
        [] | ["--toggle"] => app.switch(Request::Toggle),
        ["--eco"] => app.switch(Request::Eco),
        ["--standard"] => app.switch(Request::Standard),
        ["--status"] => {
            let status = app.status();
            app.store.log(&status.replace('\n', "; "));
            print(&status);
            true
        }
        ["--preview", kind] => app.preview(kind, None),
        ["--preview", kind, file] => app.preview(kind, Some(file)),
        ["--version"] => {
            print(env!("CARGO_PKG_VERSION"));
            true
        }
        _ => {
            print(HELP);
            matches!(args[..], ["--help" | "-h"])
        }
    };
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Prints to the terminal this was started from, if there is one.
fn print(message: &str) {
    let _ = winsafe::AttachConsole(winsafe::PidParent::Parent);
    println!("{message}");
}

impl App {
    fn mode(&self, eco: bool) -> (Icon, &'static str, &'static str) {
        if eco { (Icon::Eco, self.text.eco, self.text.gpu_off) } else { (Icon::Standard, self.text.standard, self.text.gpu_on) }
    }

    fn status(&self) -> String {
        let model = system::model();
        let mut out = format!("asus-gpu-toggle {}\nmodel: {model}", env!("CARGO_PKG_VERSION"));
        match AtkAcpi::open() {
            Err(e) => out += &format!("\ndriver: {e}"),
            Ok(driver) => match Laptop::detect(driver, &model) {
                None => out += "\ndriver: ok\nsupported: no",
                Some(l) => {
                    out += &format!(
                        "\ndriver: ok\nsupported: yes ({:?} device IDs)\neco: {:?}\nmux: {:?}\ndisplay on dGPU: firmware {}, Windows {}\nXG Mobile: {}\nprograms on dGPU: {:?}",
                        l.family, l.eco(), l.mux(), l.display_on_dgpu(), system::display_on_nvidia(), l.xg_mobile_active(), system::dgpu_usage()
                    );
                }
            },
        }
        out
    }

    fn preview(&self, kind: &str, file: Option<&str>) -> bool {
        let (icon, title, body) = match kind {
            "eco" => self.mode(true),
            "standard" => self.mode(false),
            _ => (Icon::Warning, self.text.busy, self.text.press_again),
        };
        let body = if icon == Icon::Warning { format!("blender\n{body}") } else { body.to_owned() };
        let notice = Notice { icon, title: title.into(), body, ms: self.config.duration_ms };
        if let Some(file) = file {
            return draw::render(&notice, &draw::Fonts::load(), 1.5).is_some_and(|p| p.save_png(file).is_ok());
        }
        let (tx, rx) = channel();
        let _ = tx.send(notice);
        drop(tx);
        window::run(rx, self.config.position, Box::new(|| false)).is_ok()
    }

    fn switch(self, request: Request) -> bool {
        let lock = match self.store.lock() {
            Ok(Some(lock)) => lock,
            Ok(None) => {
                self.store.log("ignored: a switch is already running");
                return false;
            }
            Err(e) => {
                self.store.log(&format!("cannot create the lock file: {e}"));
                return false;
            }
        };
        if self.store.stamped_within("last", REPEAT_MS) {
            return false;
        }

        // A notice still on screen from an earlier run closes itself when this stamp changes.
        let mine = self.store.stamp("notice");
        let (store, position) = (self.store.clone(), self.config.position);
        let replaced = move || mine.is_some() && store.stamped("notice").is_some_and(|s| Some(s) != mine);

        let (tx, rx) = channel();
        let log = self.store.clone();
        let worker = thread::spawn(move || {
            let ok = self.perform(request, &tx);
            self.store.stamp("last");
            drop(lock); // accept the next press while the notice is still fading
            ok
        });
        if let Err(e) = window::run(rx, position, Box::new(replaced)) {
            log.log(&format!("cannot show the notice: {e}"));
        }
        worker.join().unwrap_or(false) // finish the switch even if there was no window
    }

    fn perform(&self, request: Request, tx: &Sender<Notice>) -> bool {
        let t = self.text;
        let show = |icon, title: &str, body: &str, ms| {
            let _ = tx.send(Notice { icon, title: title.into(), body: body.into(), ms });
        };
        let fail = |reason: &str, detail: &str| {
            self.store.log(&format!("failed: {detail}"));
            show(Icon::Warning, t.failed, reason, 3500);
            false
        };
        let refuse = |title: &str, hint: &str, why: &str| {
            self.store.log(&format!("refused: {why}"));
            show(Icon::Warning, title, hint, 3500);
            false
        };

        let confirmed = self.store.stamped_within("confirm", CONFIRM_MS);
        self.store.forget("confirm");

        let driver = match AtkAcpi::open() {
            Ok(d) => d,
            Err(e) => return fail(t.no_driver, &format!("cannot open the ASUS driver: {e}")),
        };
        let Some(laptop) = Laptop::detect(driver, &system::model()) else {
            return fail(t.unsupported, "no Eco switch on this laptop");
        };
        let Some(eco) = laptop.eco() else {
            return fail(t.unreadable, "unexpected Eco value");
        };
        let target = request.target(eco);
        let (icon, title, done) = self.mode(target);

        let situation = Situation {
            eco,
            target,
            mux: laptop.mux(),
            display_on_dgpu: laptop.display_on_dgpu() || system::display_on_nvidia(),
            xg_mobile: laptop.xg_mobile_active(),
            confirmed,
            confirm: self.config.confirm,
        };
        match judge(&situation, system::dgpu_usage) {
            Verdict::Go => {}
            Verdict::AlreadyThere => {
                show(icon, title, done, self.config.duration_ms);
                return true;
            }
            Verdict::UltimateActive => return refuse(t.ultimate, t.ultimate_hint, "Ultimate mode"),
            Verdict::DisplayOnDgpu => return refuse(t.display, t.display_hint, "a display is connected to the dGPU"),
            Verdict::XgMobile => return refuse(t.xgm, t.xgm_hint, "XG Mobile in use"),
            Verdict::Confirm(usage) => {
                self.store.log(&format!("asking to confirm: {usage:?}"));
                self.store.stamp("confirm");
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
        self.store.log(&format!(
            "{} -> {}: changed={changed} reply={reply:?} ms={}",
            if eco { "eco" } else { "standard" },
            if target { "eco" } else { "standard" },
            start.elapsed().as_millis()
        ));
        if changed {
            show(icon, title, done, self.config.duration_ms);
        } else {
            show(Icon::Warning, t.failed, t.unchanged, 3500);
        }
        changed
    }
}
