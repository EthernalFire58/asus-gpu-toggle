//! Decides whether a switch may go ahead.

use crate::config::Confirm;

/// Which GPU the built-in display is wired to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mux {
    /// No such switch: the display always belongs to the iGPU.
    Absent,
    Hybrid,
    Ultimate,
}

/// What is running on the dGPU.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_os = "linux", allow(dead_code))] // there the root helper finds out
pub enum Usage {
    Idle,
    Busy(Vec<String>),
    /// No way to tell, e.g. on AMD dGPUs.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Toggle,
    Eco,
    Standard,
}

impl Request {
    pub fn target(self, eco_now: bool) -> bool {
        match self {
            Self::Toggle => !eco_now,
            Self::Eco => true,
            Self::Standard => false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Go,
    AlreadyThere,
    UltimateActive,
    DisplayOnDgpu,
    XgMobile,
    /// Ask for a second press.
    Confirm(Usage),
}

pub struct Situation {
    pub eco: bool,
    pub target: bool,
    pub mux: Mux,
    pub display_on_dgpu: bool,
    pub xg_mobile: bool,
    pub confirmed: bool,
    pub confirm: Confirm,
}

/// `usage` is only called when the answer matters: it takes a moment.
pub fn judge(s: &Situation, usage: impl FnOnce() -> Usage) -> Verdict {
    if s.mux == Mux::Ultimate {
        return Verdict::UltimateActive;
    }
    if s.eco == s.target {
        return Verdict::AlreadyThere;
    }
    if !s.target {
        return Verdict::Go; // turning the dGPU on disturbs nobody
    }
    if s.xg_mobile {
        return Verdict::XgMobile;
    }
    if s.display_on_dgpu {
        return Verdict::DisplayOnDgpu;
    }
    if s.confirmed || s.confirm == Confirm::Never {
        return Verdict::Go;
    }
    match usage() {
        Usage::Idle if s.confirm == Confirm::Auto => Verdict::Go,
        u => Verdict::Confirm(u),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_eco() -> Situation {
        Situation { eco: false, target: true, mux: Mux::Hybrid, display_on_dgpu: false, xg_mobile: false, confirmed: false, confirm: Confirm::Auto }
    }
    fn not_asked() -> Usage {
        panic!("usage should not be checked")
    }

    #[test]
    fn toggles_when_idle() {
        assert_eq!(judge(&to_eco(), || Usage::Idle), Verdict::Go);
        assert_eq!(judge(&Situation { mux: Mux::Absent, ..to_eco() }, || Usage::Idle), Verdict::Go);
        assert_eq!(judge(&Situation { eco: true, target: false, ..to_eco() }, not_asked), Verdict::Go);
    }

    #[test]
    fn asks_before_cutting_power_to_running_programs() {
        let busy = Usage::Busy(vec!["game".into()]);
        assert_eq!(judge(&to_eco(), || busy.clone()), Verdict::Confirm(busy));
        assert_eq!(judge(&to_eco(), || Usage::Unknown), Verdict::Confirm(Usage::Unknown));
        assert_eq!(judge(&Situation { confirmed: true, ..to_eco() }, not_asked), Verdict::Go);
        assert_eq!(judge(&Situation { confirm: Confirm::Never, ..to_eco() }, not_asked), Verdict::Go);
        assert_eq!(judge(&Situation { confirm: Confirm::Always, ..to_eco() }, || Usage::Idle), Verdict::Confirm(Usage::Idle));
    }

    #[test]
    fn hard_stops_ignore_confirmation() {
        let sure = || Situation { confirmed: true, confirm: Confirm::Never, ..to_eco() };
        assert_eq!(judge(&Situation { mux: Mux::Ultimate, ..sure() }, not_asked), Verdict::UltimateActive);
        assert_eq!(judge(&Situation { display_on_dgpu: true, ..sure() }, not_asked), Verdict::DisplayOnDgpu);
        assert_eq!(judge(&Situation { xg_mobile: true, ..sure() }, not_asked), Verdict::XgMobile);
    }

    #[test]
    fn requests() {
        assert!(Request::Toggle.target(false) && !Request::Toggle.target(true));
        assert_eq!(judge(&Situation { eco: true, ..to_eco() }, not_asked), Verdict::AlreadyThere);
    }
}
