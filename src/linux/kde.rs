//! Gives the program a key in KDE Plasma, with the same calls as KDE's own settings window.
//!
//! M3 arrives as "Microphone Mute", which KDE uses to mute the microphone. Binding it takes
//! only that key away: KDE's other shortcut for it, Meta + Volume Mute, keeps working.

use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::text::Text;

/// Qt's number for a key, with its modifiers added.
type Key = i32;

const MIC_MUTE: Key = 0x0100_0113;
/// Component and action, as KDE names them.
const OURS: [&str; 2] = ["asus-gpu-toggle.desktop", "_launch"];
const KDE_MIC_MUTE: [&str; 2] = ["kmix", "mic_mute"];

/// "M3", or a combination such as "Meta+G", "Ctrl+Alt+F9".
pub fn parse_key(name: &str) -> Option<Key> {
    let mut parts: Vec<String> = name.split('+').map(|p| p.trim().to_uppercase()).collect();
    let last = parts.pop()?;
    let mut key = match last.as_str() {
        "M3" | "MICMUTE" => MIC_MUTE,
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => Key::from(k.as_bytes()[0]),
        k => match k.strip_prefix('F')?.parse::<Key>().ok()? {
            n @ 1..=35 => 0x0100_0030 + n - 1,
            _ => return None,
        },
    };
    let plain = key < 0x0100_0000;
    if plain && !parts.iter().any(|p| p != "SHIFT") {
        return None; // a bare letter would be lost for typing
    }
    for modifier in parts {
        key |= match modifier.as_str() {
            "SHIFT" => 0x0200_0000,
            "CTRL" => 0x0400_0000,
            "ALT" => 0x0800_0000,
            "META" | "SUPER" | "WIN" => 0x1000_0000,
            _ => return None,
        };
    }
    Some(key)
}

/// Calls KDE's shortcut service. `None` if it is not running or refuses.
fn call(method: &str, signature: &str, args: &[String]) -> Option<String> {
    let mut c = Command::new("busctl");
    c.args(["--user", "--timeout=5", "call", "org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel", method, signature]);
    let out = c.arg("--").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn id(action: [&str; 2], friendly: &str) -> Vec<String> {
    ["4", action[0], action[1], friendly, friendly].map(String::from).to_vec()
}

fn keys(action: [&str; 2]) -> Option<Vec<Key>> {
    Some(parse_keys(&call("shortcutKeys", "as", &id(action, ""))?))
}

fn set_keys(action: [&str; 2], keys: &[Key]) -> Option<()> {
    let mut args = id(action, "");
    args.push(keys.len().to_string());
    for key in keys {
        args.extend(["4".into(), key.to_string(), "0".into(), "0".into(), "0".into()]);
    }
    call("setForeignShortcutKeys", "asa(ai)", &args).map(|_| ())
}

/// Component and action that have the key now.
fn owner(key: Key) -> Option<Vec<String>> {
    let args = ["4".to_owned(), key.to_string(), "0".into(), "0".into(), "0".into()];
    Some(parse_strings(&call("actionList", "(ai)", &args)?))
}

/// `a(ai) 2 4 16777491 0 0 0 4 285212785 0 0 0`: two shortcuts of four keys. Only the
/// first key counts, because KDE's own window offers no sequences either.
fn parse_keys(reply: &str) -> Vec<Key> {
    let numbers: Vec<Key> = reply.split_whitespace().skip(2).filter_map(|n| n.parse().ok()).collect();
    let mut rest = numbers.as_slice();
    let mut keys = Vec::new();
    while let [len, tail @ ..] = rest {
        let len = usize::try_from(*len).unwrap_or(0).min(tail.len());
        keys.extend(tail[..len].first().copied().filter(|k| *k != 0));
        rest = &tail[len..];
    }
    keys
}

/// `as 2 "kmix" "mic_mute"`
fn parse_strings(reply: &str) -> Vec<String> {
    reply.split('"').skip(1).step_by(2).map(str::to_owned).collect()
}

/// Makes KDE aware of the menu entry, which may have been installed only a moment ago.
fn register() -> bool {
    let _ = Command::new("kbuildsycoca6").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    (0..20).any(|attempt| {
        if attempt > 0 {
            thread::sleep(Duration::from_millis(500));
        }
        call("doRegister", "as", &id(OURS, "GPU Toggle"));
        call("getComponent", "s", &[OURS[0].to_owned()]).is_some()
    })
}

/// Binds the key and says what happened.
pub fn bind(name: &str, t: &Text) -> Result<String, String> {
    let key = parse_key(name).ok_or_else(|| t.key_unknown.replace("{}", name))?;
    let Some(had) = keys(OURS) else {
        return Err(t.not_kde.into());
    };
    if !register() {
        return Err(t.key_refused.replace("{}", name));
    }

    let owner = owner(key).unwrap_or_default();
    let is = |action: [&str; 2]| owner.first().is_some_and(|c| c == action[0]) && owner.get(1).is_some_and(|a| a == action[1]);
    let mut mic = None;
    if is(KDE_MIC_MUTE) {
        let before = keys(KDE_MIC_MUTE).unwrap_or_default();
        let without: Vec<Key> = before.iter().copied().filter(|k| *k != key).collect();
        set_keys(KDE_MIC_MUTE, &without);
        mic = Some(before);
    } else if !owner.is_empty() && !is(OURS) {
        return Err(t.key_taken.replace("{}", name).replace("{by}", &owner.iter().rev().take(2).rev().cloned().collect::<Vec<_>>().join(": ")));
    }
    set_keys(OURS, &[key]);
    if keys(OURS).is_some_and(|k| k.contains(&key)) {
        if key != MIC_MUTE && had.contains(&MIC_MUTE) {
            give_back_mic_mute();
        }
        return Ok(t.key_bound.replace("{}", name));
    }
    if let Some(before) = mic {
        set_keys(KDE_MIC_MUTE, &before);
    }
    Err(t.key_refused.replace("{}", name))
}

/// Takes our key away and gives M3 back to the microphone.
pub fn unbind(t: &Text) -> Result<String, String> {
    if keys(OURS).is_none() {
        return Err(t.not_kde.into());
    }
    set_keys(OURS, &[]);
    give_back_mic_mute();
    Ok(t.key_released.into())
}

/// Unless something else has taken M3 in the meantime.
fn give_back_mic_mute() {
    if owner(MIC_MUTE).is_some_and(|o| o.is_empty())
        && let Some(mut mic) = keys(KDE_MIC_MUTE)
    {
        mic.push(MIC_MUTE);
        set_keys(KDE_MIC_MUTE, &mic);
    }
}

/// Whether KDE's shortcut service answers.
pub fn running() -> bool {
    keys(OURS).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names() {
        assert_eq!(parse_key("M3"), Some(MIC_MUTE));
        assert_eq!(parse_key("meta + g"), Some(0x1000_0047));
        assert_eq!(parse_key("Ctrl+Alt+F9"), Some(0x0D00_0038));
        assert_eq!(parse_key("F12"), Some(0x0100_003B));
        for bad in ["", "g", "Shift+G", "Meta+", "Foo+G", "F99", "Meta+ğ"] {
            assert_eq!(parse_key(bad), None, "{bad}");
        }
    }

    #[test]
    fn replies() {
        assert_eq!(parse_keys("a(ai) 2 4 16777491 0 0 0 4 285212785 0 0 0\n"), [MIC_MUTE, 285_212_785]);
        assert!(parse_keys("a(ai) 0\n").is_empty() && parse_keys("a(ai) 1 4 0 0 0 0").is_empty() && parse_keys("").is_empty());
        assert_eq!(parse_strings("as 4 \"kmix\" \"mic_mute\" \"Audio Volume\" \"Mute Microphone\"\n")[..2], ["kmix", "mic_mute"]);
        assert!(parse_strings("as 0\n").is_empty());
    }
}
