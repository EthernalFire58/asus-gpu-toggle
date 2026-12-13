//! The laptop as the kernel shows it, and the steps that power the dGPU off and on.
//!
//! The order of the steps follows supergfxctl (<https://gitlab.com/asus-linux/supergfxctl>):
//! cutting the power while a driver still holds the GPU can hang the system.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::switch::Mux;

/// The `asus-armoury` driver of newer kernels first, then `asus-nb-wmi`, which it replaces.
const ATTRIBUTES: [(&str, &str); 2] =
    [("/sys/class/firmware-attributes/asus-armoury/attributes", "/current_value"), ("/sys/devices/platform/asus-nb-wmi", "")];
const PCI: &str = "/sys/bus/pci/devices";
const NVIDIA: &str = "0x10de";
const AMD: &str = "0x1002";
/// In the order they can be unloaded.
const NVIDIA_MODULES: [&str; 5] = ["nvidia_peermem", "nvidia_drm", "nvidia_modeset", "nvidia_uvm", "nvidia"];
const NVIDIA_SERVICES: [&str; 2] = ["nvidia-persistenced", "nvidia-powerd"];
/// KDE's compositor opens every graphics card, and closes one that is unplugged.
const KWIN: &str = "kwin_wayland";
/// These hold a card only on behalf of the compositor, and let go together with it.
pub const DESKTOP_HELPERS: [&str; 3] = ["Xwayland", "systemd", "systemd-logind"];

/// Everything that changes the system goes through here, so tests can watch it.
pub trait Os {
    fn write(&self, path: &Path, value: &str) -> io::Result<()>;
    /// `true` if the command ran and succeeded.
    fn run(&self, command: &str, args: &[&str]) -> bool;
    fn sleep(&self, time: Duration);
}

pub struct Machine<O> {
    /// `/`, except in tests.
    pub root: PathBuf,
    pub os: O,
}

#[derive(Debug, PartialEq)]
pub struct Gpu {
    vendor: String,
    /// All PCI functions of the card (graphics, audio, USB), last one first.
    functions: Vec<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub enum Stop {
    Unsupported(String),
    Ultimate,
    XgMobile,
    Display,
    Supergfxd,
    Busy(Vec<String>),
    /// Nothing changed, or everything was put back.
    Failed(String),
    /// The dGPU is on but did not show up.
    NeedsRestart,
}

impl<O: Os> Machine<O> {
    fn path(&self, absolute: &str) -> PathBuf {
        self.root.join(absolute.trim_start_matches('/'))
    }

    fn attribute(&self, name: &str) -> Option<PathBuf> {
        ATTRIBUTES.iter().map(|(dir, file)| self.path(&format!("{dir}/{name}{file}"))).find(|p| p.is_file())
    }

    fn flag(&self, name: &str) -> Option<u32> {
        text(&self.attribute(name)?)?.parse().ok()
    }

    /// `true` = Eco. `None` if this laptop or kernel has no such switch.
    pub fn eco(&self) -> Option<bool> {
        match self.flag("dgpu_disable") {
            Some(v @ (0 | 1)) => Some(v == 1),
            _ => None,
        }
    }

    pub fn mux(&self) -> Mux {
        match self.flag("gpu_mux_mode") {
            None => Mux::Absent,
            Some(0) => Mux::Ultimate,
            Some(_) => Mux::Hybrid,
        }
    }

    pub fn xg_mobile_active(&self) -> bool {
        self.flag("egpu_enable").is_some_and(|v| v != 0)
    }

    pub fn model(&self) -> String {
        text(&self.path("/sys/class/dmi/id/product_name")).unwrap_or_default()
    }

    /// The discrete GPU, `None` if it is not on the PCI bus. An error when it is unclear
    /// which card that is: then nothing may be switched off.
    pub fn dgpu(&self) -> Result<Option<Gpu>, String> {
        let devices = entries(&self.path(PCI));
        let (mut discrete, mut others) = (Vec::new(), 0);
        for device in &devices {
            let read = |name| text(&device.join(name)).unwrap_or_default();
            if !read("class").starts_with("0x03") || read("removable") == "removable" {
                continue;
            }
            // In hybrid mode the firmware starts on the iGPU.
            if read("boot_vga") != "1" && [NVIDIA, AMD].contains(&read("vendor").as_str()) {
                discrete.push(device);
            } else {
                others += 1;
            }
        }
        let slots: BTreeSet<&str> = discrete.iter().filter_map(|d| slot(d)).collect();
        match (slots.len(), others) {
            (0, _) => Ok(None),
            (1, 1..) => {
                let card = slots.first().copied();
                let mut functions: Vec<PathBuf> = devices.iter().filter(|d| slot(d) == card).cloned().collect();
                functions.sort();
                functions.reverse();
                Ok(Some(Gpu { vendor: text(&discrete[0].join("vendor")).unwrap_or_default(), functions }))
            }
            (1, _) => Err("the discrete GPU is the only one".into()),
            (n, _) => Err(format!("{n} discrete GPUs found")),
        }
    }

    /// DRM nodes of the card: `card1`, `renderD129`.
    fn drm(gpu: &Gpu) -> Vec<PathBuf> {
        let is_node = |d: &PathBuf| name(d).starts_with("card") || name(d).starts_with("renderD");
        gpu.functions.iter().flat_map(|f| entries(&f.join("drm"))).filter(is_node).collect()
    }

    pub fn display_on(&self, gpu: &Gpu) -> bool {
        Self::drm(gpu)
            .iter()
            .flat_map(|card| entries(card))
            .any(|connector| !name(&connector).contains("eDP") && text(&connector.join("status")).as_deref() == Some("connected"))
    }

    /// Programs holding the card open. Only root sees those of other users.
    pub fn users(&self, gpu: &Gpu) -> Vec<String> {
        let nodes: Vec<PathBuf> = Self::drm(gpu).iter().map(|d| Path::new("/dev/dri").join(name(d))).collect();
        let on_card = |target: PathBuf| nodes.contains(&target) || gpu.vendor == NVIDIA && target.to_string_lossy().starts_with("/dev/nvidia");
        let mut users = BTreeSet::new();
        for process in entries(&self.path("/proc")) {
            if !name(&process).bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if entries(&process.join("fd")).iter().filter_map(|fd| fs::read_link(fd).ok()).any(on_card) {
                users.insert(text(&process.join("comm")).unwrap_or_else(|| name(&process)));
            }
        }
        // These are stopped before the switch. The kernel cuts names to 15 characters.
        users.into_iter().filter(|u| !NVIDIA_SERVICES.iter().any(|s| s[..s.len().min(15)] == **u)).collect()
    }

    /// Checks that hold for both directions.
    fn may_switch(&self) -> Result<(), Stop> {
        if self.eco().is_none() {
            return Err(Stop::Unsupported("no dgpu_disable attribute".into()));
        }
        if self.mux() == Mux::Ultimate {
            return Err(Stop::Ultimate);
        }
        if self.xg_mobile_active() {
            return Err(Stop::XgMobile);
        }
        if self.os.run("systemctl", &["is-active", "--quiet", "supergfxd"]) {
            return Err(Stop::Supergfxd);
        }
        Ok(())
    }

    /// Whether Eco is possible once nothing uses the card. Changes nothing.
    pub fn may_go_eco(&self) -> Result<Option<Gpu>, Stop> {
        self.may_switch()?;
        match self.dgpu().map_err(Stop::Unsupported)? {
            Some(gpu) if self.display_on(&gpu) => Err(Stop::Display),
            gpu => Ok(gpu),
        }
    }

    pub fn to_eco(&self) -> Result<(), Stop> {
        let gpu = self.may_go_eco()?;
        if self.eco() == Some(true) {
            return Ok(());
        }
        let Some(gpu) = gpu else {
            return self.set_disabled(true).map_err(Stop::Failed); // already off the bus
        };
        self.free(&gpu)?;
        self.detach(&gpu).and_then(|()| self.set_disabled(true)).map_err(|reason| {
            self.attach(gpu.vendor == NVIDIA);
            self.announce(&gpu, "add");
            Stop::Failed(reason)
        })
    }

    /// Makes sure nothing holds the card. Programs are never closed, but KDE can be asked
    /// to let go: it is told that the card was unplugged, as happens with external cards.
    fn free(&self, gpu: &Gpu) -> Result<(), Stop> {
        let users = self.users(gpu);
        let (desktop, programs): (Vec<_>, Vec<_>) = users.into_iter().partition(|u| u == KWIN || DESKTOP_HELPERS.contains(&u.as_str()));
        if !programs.is_empty() {
            return Err(Stop::Busy(programs));
        }
        if desktop.is_empty() {
            return Ok(());
        }
        if !desktop.iter().any(|u| u == KWIN) {
            return Err(Stop::Busy(desktop));
        }
        self.announce(gpu, "remove");
        for _ in 0..50 {
            self.os.sleep(Duration::from_millis(100));
            if self.users(gpu).is_empty() {
                return Ok(());
            }
        }
        self.announce(gpu, "add"); // it did not let go: take the message back
        Err(Stop::Busy(self.users(gpu)))
    }

    /// Sends the event that programs get when a graphics card is plugged in or out.
    fn announce(&self, gpu: &Gpu, event: &str) {
        let mut nodes = Self::drm(gpu);
        nodes.sort(); // card1 before renderD129
        for node in nodes {
            let _ = self.os.write(&node.join("uevent"), event);
        }
    }

    pub fn to_standard(&self) -> Result<(), Stop> {
        self.may_switch()?;
        if self.eco() == Some(false) {
            return Ok(());
        }
        self.set_disabled(false).map_err(Stop::Failed)?;
        for _ in 0..20 {
            self.os.sleep(Duration::from_millis(500));
            self.rescan();
            if let Ok(Some(gpu)) = self.dgpu() {
                self.attach(gpu.vendor == NVIDIA);
                return Ok(());
            }
        }
        Err(Stop::NeedsRestart)
    }

    /// Takes the drivers off the card and the card off the bus.
    fn detach(&self, gpu: &Gpu) -> Result<(), String> {
        if gpu.vendor == NVIDIA {
            for service in NVIDIA_SERVICES {
                if self.os.run("systemctl", &["is-active", "--quiet", service]) {
                    self.os.run("systemctl", &["stop", service]);
                }
            }
            for module in NVIDIA_MODULES {
                self.unload(module)?;
            }
        }
        for function in &gpu.functions {
            self.os.write(&function.join("remove"), "1").map_err(|e| format!("cannot remove {}: {e}", name(function)))?;
        }
        self.os.sleep(Duration::from_millis(100));
        match self.dgpu() {
            Ok(None) => Ok(()),
            _ => Err("the card is still on the PCI bus".into()),
        }
    }

    fn unload(&self, module: &str) -> Result<(), String> {
        let loaded = self.path("/sys/module").join(module);
        for _ in 0..10 {
            if !loaded.exists() || self.os.run("rmmod", &[module]) {
                return Ok(());
            }
            self.os.sleep(Duration::from_millis(100));
        }
        Err(format!("the driver module {module} is in use"))
    }

    /// Brings the card back with its drivers. Also undoes a `detach` that stopped halfway.
    fn attach(&self, nvidia: bool) {
        self.rescan();
        if nvidia && !self.path("/sys/module/nouveau").exists() {
            for module in ["nvidia_drm", "nvidia_uvm"] {
                self.os.run("modprobe", &[module]);
            }
            for service in NVIDIA_SERVICES {
                if self.os.run("systemctl", &["is-enabled", "--quiet", service]) {
                    self.os.run("systemctl", &["start", service]);
                }
            }
        }
    }

    fn rescan(&self) {
        let _ = self.os.write(&self.path("/sys/bus/pci/rescan"), "1");
    }

    /// The only firmware write this program can make. The MUX is never touched.
    fn set_disabled(&self, disabled: bool) -> Result<(), String> {
        let path = self.attribute("dgpu_disable").ok_or("no dgpu_disable attribute")?;
        self.os.write(&path, if disabled { "1" } else { "0" }).map_err(|e| format!("the firmware refused: {e}"))?;
        if self.eco() == Some(disabled) { Ok(()) } else { Err("the GPU mode did not change".into()) }
    }
}

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// `0000:01:00.1` is function 1 of slot `0000:01:00`.
fn slot(device: &Path) -> Option<&str> {
    device.file_name()?.to_str()?.rsplit_once('.').map(|(slot, _)| slot)
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect()).unwrap_or_default()
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
