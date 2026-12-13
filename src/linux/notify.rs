//! Desktop notifications through `notify-send`.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::Receiver;

use crate::draw::{Fonts, Icon, Notice, render_icon};

/// Shows each notice in place of the one before.
pub fn run(incoming: Receiver<Notice>) -> Result<(), String> {
    let mut fonts = None;
    let mut id = None;
    let mut result = Ok(());
    for notice in incoming {
        let icon = icon_file(notice.icon, fonts.get_or_insert_with(Fonts::load));
        match send(&notice, icon.as_deref(), id.as_deref()) {
            Ok(new) => id = new.or(id),
            Err(e) => result = Err(e),
        }
    }
    result
}

fn icon_file(icon: Icon, fonts: &Fonts) -> Option<String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    let file = dir.join(format!("asus-gpu-toggle-{icon:?}.png").to_lowercase());
    render_icon(icon, fonts)?.save_png(&file).ok()?;
    file.into_os_string().into_string().ok()
}

/// Returns the notification's ID when `notify-send` can tell it (libnotify 0.8 and later).
fn send(notice: &Notice, icon: Option<&str>, replace: Option<&str>) -> Result<Option<String>, String> {
    let time = notice.ms.to_string();
    let mut args = vec!["--app-name=asus-gpu-toggle", "--expire-time", &time, "--hint=int:transient:1"];
    args.push("--hint=string:x-canonical-private-synchronous:asus-gpu-toggle");
    if let Some(icon) = icon {
        args.extend(["--icon", icon]);
    }
    let call = |extra: &[&str]| -> Result<Output, String> {
        let mut c = Command::new("notify-send");
        c.args(&args).args(extra).args(["--", &notice.title, &notice.body]);
        c.stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| format!("notify-send: {e}"))
    };
    let modern = match replace {
        Some(id) => call(&["--print-id", "--replace-id", id])?,
        None => call(&["--print-id"])?,
    };
    if modern.status.success() {
        let id = String::from_utf8_lossy(&modern.stdout).trim().to_owned();
        return Ok((!id.is_empty()).then_some(id));
    }
    if call(&[])?.status.success() { Ok(None) } else { Err("notify-send failed".into()) }
}
