//! Switches an ASUS laptop between Eco (dGPU off) and Standard (dGPU on), shows a notice
//! on screen and exits. Meant to be started by a key; nothing stays in the background.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod config;
mod draw;
mod store;
mod switch;
mod text;

#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
mod platform;

use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::thread;

use config::Config;
use draw::{Icon, Notice};
use store::Store;
use switch::Request;
use text::Text;

const HELP: &str = "\
asus-gpu-toggle - switch an ASUS laptop between Eco and Standard GPU mode

  asus-gpu-toggle              switch to the other mode
  asus-gpu-toggle --eco        turn the discrete GPU off
  asus-gpu-toggle --standard   turn the discrete GPU on
  asus-gpu-toggle --status     print what was detected, change nothing
  asus-gpu-toggle --preview eco|standard|warning [file.png]
                               show a notice, or save it as an image, change nothing
  asus-gpu-toggle --eco-now    close the desktop, turn the GPU off, open the desktop again;
                               asks first (Linux, for when --eco finds the GPU in use)
  asus-gpu-toggle --setup-key  ask which key to use, and set it up (Linux with KDE)
  asus-gpu-toggle --bind-key M3, --unbind-key
                               the same without asking; also Meta+G, Ctrl+Alt+F9, ...
  asus-gpu-toggle --add-shortcut, --remove-shortcut
                               Start menu entry, for linking a key (Windows)
  asus-gpu-toggle --version";

/// A key held down starts the program again and again; ignore starts this soon after a switch.
const REPEAT_MS: u128 = 700;
/// How long "press again" stays valid.
const CONFIRM_MS: u128 = 6000;

pub struct App {
    store: Store,
    config: Config,
    text: &'static Text,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    #[cfg(target_os = "linux")]
    if let Some(code) = platform::root_command(&args) {
        return code;
    }

    #[cfg(windows)]
    if let Some(result) = platform::extra_command(&args) {
        print(result.as_ref().unwrap_or_else(|e| e));
        return if result.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }

    let store = Store::open();
    let config = Config::parse(&store.config());
    let text = text::for_locale(&config.language.clone().unwrap_or_else(platform::locale));
    let app = App { store, config, text };
    let ok = match args[..] {
        [] | ["--toggle"] => app.switch(Request::Toggle),
        ["--eco"] => app.switch(Request::Eco),
        ["--standard"] => app.switch(Request::Standard),
        #[cfg(target_os = "linux")]
        ["--eco-now"] => platform::eco_now(&app),
        #[cfg(target_os = "linux")]
        ["--setup-key"] => platform::setup_key(&app),
        #[cfg(target_os = "linux")]
        ["--bind-key", key] => platform::bind_key(&app, key),
        #[cfg(target_os = "linux")]
        ["--unbind-key"] => platform::unbind_key(&app),
        ["--status"] => {
            let status = format!("asus-gpu-toggle {}\n{}", env!("CARGO_PKG_VERSION"), platform::status());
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

fn print(message: &str) {
    platform::attach_terminal();
    println!("{message}");
}

impl App {
    /// Icon, title and text for a mode that is now on.
    fn mode(&self, eco: bool) -> (Icon, &'static str, &'static str) {
        if eco { (Icon::Eco, self.text.eco, self.text.gpu_off) } else { (Icon::Standard, self.text.standard, self.text.gpu_on) }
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
        self.report(platform::show_notices(rx, &self.config, Box::new(|| false)))
    }

    fn report(&self, shown: Result<(), String>) -> bool {
        if let Err(e) = &shown {
            self.store.log(&format!("cannot show the notice: {e}"));
        }
        shown.is_ok()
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
        let store = self.store.clone();
        let replaced = move || mine.is_some() && store.stamped("notice").is_some_and(|s| Some(s) != mine);

        let confirmed = self.store.stamped_within("confirm", CONFIRM_MS);
        self.store.forget("confirm");

        let (tx, rx) = channel();
        thread::scope(|scope| {
            let app = &self;
            let worker = scope.spawn(move || {
                let show = |icon, title: &str, body: &str, ms| {
                    let _ = tx.send(Notice { icon, title: title.into(), body: body.into(), ms });
                };
                let ok = platform::perform(app, request, confirmed, &show);
                app.store.stamp("last");
                drop(lock); // accept the next press while the notice is still fading
                ok
            });
            self.report(platform::show_notices(rx, &self.config, Box::new(replaced)));
            worker.join().unwrap_or(false) // finish the switch even if nothing could be shown
        })
    }

    fn fail(&self, show: Show, reason: &str, detail: &str) -> bool {
        self.store.log(&format!("failed: {detail}"));
        show(Icon::Warning, self.text.failed, reason, 3500);
        false
    }

    fn refuse(&self, show: Show, title: &str, hint: &str, why: &str) -> bool {
        self.store.log(&format!("refused: {why}"));
        show(Icon::Warning, title, hint, 3500);
        false
    }
}

/// Puts a notice on screen: icon, title, text, milliseconds.
pub type Show<'a> = &'a dyn Fn(Icon, &str, &str, u64);
