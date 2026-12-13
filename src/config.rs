//! Optional settings, read from `config.ini`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Confirm {
    /// Ask for a second press only when programs use the dGPU, or when that is unknown.
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Position {
    Bottom,
    Center,
    Top,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// `None` follows Windows.
    pub language: Option<String>,
    pub confirm: Confirm,
    /// Windows only. On Linux the desktop places notifications.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub position: Position,
    pub duration_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self { language: None, confirm: Confirm::Auto, position: Position::Bottom, duration_ms: 2000 }
    }
}

impl Config {
    /// Unknown keys and bad values keep their defaults.
    pub fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim().to_lowercase();
            match (key.trim().to_lowercase().as_str(), value.as_str()) {
                ("language", "en" | "tr") => c.language = Some(value),
                ("confirm", "always") => c.confirm = Confirm::Always,
                ("confirm", "never") => c.confirm = Confirm::Never,
                ("position", "center") => c.position = Position::Center,
                ("position", "top") => c.position = Position::Top,
                ("duration_ms", v) => c.duration_ms = v.parse().map_or(c.duration_ms, |ms: u64| ms.clamp(500, 10_000)),
                _ => {}
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(Config::parse(""), Config::default());
        assert_eq!(Config::parse("; note\nconfirm = maybe\nduration_ms=abc\nlanguage=xx"), Config::default());
        let c = Config::parse("Language = TR\r\nconfirm=never\nposition = top\nduration_ms=99999");
        assert_eq!(c, Config { language: Some("tr".into()), confirm: Confirm::Never, position: Position::Top, duration_ms: 10_000 });
    }
}
