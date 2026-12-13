//! Which firmware switches a laptop has, and what they say.
//!
//! Device IDs come from G-Helper (<https://github.com/seerge/g-helper>, `AsusACPI.cs`).

use std::io;

/// Set by the firmware on the value of every device it knows.
const SUPPORTED: u32 = 0x0001_0000;

/// Displays wired to the dGPU. Same ID on both families.
const DISPLAY_STATUS: u32 = 0x0009_0030;
/// XG Mobile external GPU: 1 = in use.
const XG_MOBILE: u32 = 0x0009_0019;

pub trait Firmware {
    fn read_raw(&self, device: u32) -> io::Result<u32>;
    fn write_raw(&self, device: u32, value: u32) -> io::Result<u32>;

    /// The device's value, or `None` when this laptop does not have it.
    fn read(&self, device: u32) -> Option<u32> {
        self.read_raw(device).ok()?.checked_sub(SUPPORTED)
    }
}

/// ASUS uses two sets of IDs for the same two switches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Family {
    /// ROG and TUF
    Rog,
    /// Vivobook, Zenbook, ProArt, ExpertBook
    Vivo,
}

impl Family {
    /// 1 = dGPU off (Eco), 0 = dGPU on.
    const fn eco(self) -> u32 {
        match self {
            Self::Rog => 0x0009_0020,
            Self::Vivo => 0x0009_0120,
        }
    }

    /// 0 = display wired to the dGPU (Ultimate), 1 = hybrid.
    const fn mux(self) -> u32 {
        match self {
            Self::Rog => 0x0009_0016,
            Self::Vivo => 0x0009_0026,
        }
    }
}

const VIVO_MODELS: &[&str] = &["VIVOBOOK", "ZENBOOK", "PROART", "EXPERTBOOK", " V16", "ASUSLAPTOP"];

/// Laptops that report an Eco switch but have no discrete GPU.
const NO_DGPU: &[&str] = &["UX540", "UX5606", "M560", "GZ302", "FA401EA", "HN7306EA"];

fn model_in(model: &str, list: &[&str]) -> bool {
    let model = model.to_uppercase();
    list.iter().any(|m| model.contains(m))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mux {
    Absent,
    Hybrid,
    Ultimate,
}

pub struct Laptop<F> {
    fw: F,
    pub family: Family,
}

impl<F: Firmware> Laptop<F> {
    /// Finds the switches. The model name only decides which family is tried first;
    /// the firmware has the last word. Returns `None` when there is no usable Eco switch.
    pub fn detect(fw: F, model: &str) -> Option<Self> {
        if model_in(model, NO_DGPU) {
            return None;
        }
        let order = if model_in(model, VIVO_MODELS) { [Family::Vivo, Family::Rog] } else { [Family::Rog, Family::Vivo] };
        let family = order.into_iter().find(|f| matches!(fw.read(f.eco()), Some(0 | 1)))?;
        Some(Self { fw, family })
    }

    /// `true` = Eco. `None` if the firmware gives no clear answer.
    pub fn eco(&self) -> Option<bool> {
        match self.fw.read(self.family.eco()) {
            Some(v @ (0 | 1)) => Some(v == 1),
            _ => None,
        }
    }

    pub fn mux(&self) -> Mux {
        match self.fw.read(self.family.mux()) {
            None => Mux::Absent,
            Some(0) => Mux::Ultimate,
            Some(_) => Mux::Hybrid,
        }
    }

    /// An external display is plugged into a port that belongs to the dGPU.
    pub fn display_on_dgpu(&self) -> bool {
        // High nibble: ports wired to the dGPU. Low nibble: ports with a display.
        self.fw.read(DISPLAY_STATUS).is_some_and(|s| (s >> 4) & s & 0xF != 0)
    }

    pub fn xg_mobile_active(&self) -> bool {
        self.fw.read(XG_MOBILE) == Some(1)
    }

    /// The only write this program can make. The MUX is never touched.
    pub fn set_eco(&self, eco: bool) -> io::Result<u32> {
        self.fw.write_raw(self.family.eco(), u32::from(eco))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct Fake(RefCell<HashMap<u32, u32>>);

    impl Fake {
        pub fn with(devices: &[(u32, u32)]) -> Self {
            Self(RefCell::new(devices.iter().copied().collect()))
        }
    }

    impl Firmware for Fake {
        fn read_raw(&self, device: u32) -> io::Result<u32> {
            Ok(self.0.borrow().get(&device).map_or(0, |v| v + SUPPORTED))
        }
        fn write_raw(&self, device: u32, value: u32) -> io::Result<u32> {
            assert!([0x0009_0020, 0x0009_0120].contains(&device), "wrote to {device:#x}");
            self.0.borrow_mut().insert(device, value);
            Ok(1)
        }
    }

    #[test]
    fn rog_strix() {
        let l = Laptop::detect(Fake::with(&[(0x90020, 0), (0x90016, 1), (0x90030, 0x50)]), "ROG Strix G614JZ_G614JZ").unwrap();
        assert_eq!((l.family, l.eco(), l.mux()), (Family::Rog, Some(false), Mux::Hybrid));
        assert!(!l.display_on_dgpu() && !l.xg_mobile_active());
        l.set_eco(true).unwrap();
        assert_eq!(l.eco(), Some(true));
    }

    #[test]
    fn vivobook_uses_its_own_ids() {
        let l = Laptop::detect(Fake::with(&[(0x90120, 1), (0x90026, 0)]), "ASUS Vivobook Pro 16 N7601").unwrap();
        assert_eq!((l.family, l.eco(), l.mux()), (Family::Vivo, Some(true), Mux::Ultimate));
    }

    #[test]
    fn firmware_overrules_model_name() {
        let l = Laptop::detect(Fake::with(&[(0x90120, 0)]), "Some Future Model").unwrap();
        assert_eq!((l.family, l.mux()), (Family::Vivo, Mux::Absent));
        // Both answer: the name decides.
        let both = [(0x90020, 0), (0x90120, 0)];
        assert_eq!(Laptop::detect(Fake::with(&both), "ProArt P16 H7606").unwrap().family, Family::Vivo);
        assert_eq!(Laptop::detect(Fake::with(&both), "ASUS TUF Gaming A15").unwrap().family, Family::Rog);
    }

    #[test]
    fn unsupported_laptops() {
        assert!(Laptop::detect(Fake::default(), "ThinkPad").is_none());
        assert!(Laptop::detect(Fake::with(&[(0x90020, 7)]), "ROG").is_none(), "unknown value");
        assert!(Laptop::detect(Fake::with(&[(0x90020, 0)]), "ROG Flow Z13 GZ302EA").is_none(), "no dGPU");
    }

    #[test]
    fn external_display() {
        let on = |s| Laptop::detect(Fake::with(&[(0x90020, 0), (0x90030, s)]), "ROG").unwrap().display_on_dgpu();
        assert!(!on(0x50)); // ports exist, nothing plugged in
        assert!(on(0x51));
        assert!(!on(0x12)); // display is on a port of the iGPU
    }
}
