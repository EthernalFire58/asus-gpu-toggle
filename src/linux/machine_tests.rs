use super::*;
use std::cell::RefCell;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicU32, Ordering};

const ARMOURY: &str = "sys/class/firmware-attributes/asus-armoury/attributes";
const WMI: &str = "sys/devices/platform/asus-nb-wmi";

/// A laptop made of files, which reacts to writes and commands the way the kernel does.
struct Fake {
    root: PathBuf,
    log: RefCell<Vec<String>>,
    active: Vec<&'static str>,
    /// A module that refuses to unload.
    stuck: Option<&'static str>,
    firmware_refuses: bool,
    card_returns: bool,
    /// KDE closes the card when told that it was unplugged.
    kde_lets_go: bool,
}

impl Fake {
    fn put(&self, path: &str, value: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("{value}\n")).unwrap();
    }

    fn card(&self) {
        for (f, class) in [("0", "0x030000"), ("1", "0x040300")] {
            let d = format!("sys/bus/pci/devices/0000:01:00.{f}");
            self.put(&format!("{d}/class"), class);
            self.put(&format!("{d}/vendor"), "0x10de");
            self.put(&format!("{d}/remove"), "");
        }
        self.put("sys/bus/pci/devices/0000:01:00.0/boot_vga", "0");
        self.put("sys/bus/pci/devices/0000:01:00.0/drm/card1/card1-HDMI-A-1/status", "disconnected");
        self.put("sys/bus/pci/devices/0000:01:00.0/drm/card1/card1-eDP-2/status", "connected");
        self.put("sys/bus/pci/devices/0000:01:00.0/drm/renderD129/dev", "226:129");
        for node in ["card1", "renderD129"] {
            self.put(&format!("sys/bus/pci/devices/0000:01:00.0/drm/{node}/uevent"), "");
        }
    }

    fn process(&self, pid: u32, name: &str, opens: &str) {
        self.put(&format!("proc/{pid}/comm"), name);
        fs::create_dir_all(self.root.join(format!("proc/{pid}/fd"))).unwrap();
        symlink(opens, self.root.join(format!("proc/{pid}/fd/7"))).unwrap();
    }

    /// What was found on a real laptop with KDE Plasma on Wayland.
    fn kde(&self) {
        for (pid, name) in [(1, "systemd"), (700, "systemd-logind"), (701, "kwin_wayland"), (702, "Xwayland")] {
            self.process(pid, name, "/dev/dri/card1");
        }
    }

    fn disabled(&self) -> bool {
        [format!("{ARMOURY}/dgpu_disable/current_value"), format!("{WMI}/dgpu_disable")]
            .iter()
            .any(|f| text(&self.root.join(f)).as_deref() == Some("1"))
    }
}

impl Os for Fake {
    fn write(&self, path: &Path, value: &str) -> io::Result<()> {
        let short = path.strip_prefix(&self.root).unwrap().to_string_lossy().into_owned();
        self.log.borrow_mut().push(format!("{value} > {short}"));
        if short.ends_with("/remove") {
            return fs::remove_dir_all(path.parent().unwrap());
        }
        if short.ends_with("/uevent") {
            if value == "remove" && self.kde_lets_go {
                for pid in [1, 700, 701, 702] {
                    let _ = fs::remove_dir_all(self.root.join(format!("proc/{pid}")));
                }
            }
            return Ok(());
        }
        if short == "sys/bus/pci/rescan" {
            if !self.disabled() && self.card_returns {
                self.card();
            }
            return Ok(());
        }
        if self.firmware_refuses {
            return Err(io::Error::from_raw_os_error(16));
        }
        fs::write(path, value)
    }

    fn run(&self, command: &str, args: &[&str]) -> bool {
        if args[0].starts_with("is-") {
            return self.active.contains(&args[2]);
        }
        self.log.borrow_mut().push(format!("{command} {}", args.join(" ")));
        let module = self.root.join("sys/module").join(args[0]);
        match command {
            "rmmod" if self.stuck == Some(args[0]) => false,
            "rmmod" => fs::remove_dir_all(module).is_ok(),
            "modprobe" => fs::create_dir_all(module).is_ok(),
            _ => true,
        }
    }

    fn sleep(&self, _: Duration) {}
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn laptop(dir: &str, file: &str) -> Machine<Fake> {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!("agt-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let os = Fake {
        root: root.clone(),
        log: RefCell::default(),
        active: vec![],
        stuck: None,
        firmware_refuses: false,
        card_returns: true,
        kde_lets_go: true,
    };
    os.put(&format!("{dir}/dgpu_disable{file}"), "0");
    os.put(&format!("{dir}/gpu_mux_mode{file}"), "1");
    os.put("sys/bus/pci/devices/0000:00:02.0/class", "0x030000");
    os.put("sys/bus/pci/devices/0000:00:02.0/vendor", "0x8086");
    os.put("sys/bus/pci/devices/0000:00:02.0/boot_vga", "1");
    os.card();
    for m in ["nvidia", "nvidia_uvm", "nvidia_modeset", "nvidia_drm"] {
        fs::create_dir_all(root.join("sys/module").join(m)).unwrap();
    }
    Machine { root, os }
}

fn new_kernel() -> Machine<Fake> {
    laptop(ARMOURY, "/current_value")
}

fn log(m: &Machine<Fake>) -> Vec<String> {
    m.os.log.take()
}

#[test]
fn eco_and_back_in_the_safe_order() {
    let mut m = new_kernel();
    m.os.active = vec!["nvidia-powerd"];
    assert_eq!((m.eco(), m.mux()), (Some(false), Mux::Hybrid));
    assert_eq!(m.to_eco(), Ok(()));
    assert_eq!(
        log(&m),
        [
            "systemctl stop nvidia-powerd",
            "rmmod nvidia_drm",
            "rmmod nvidia_modeset",
            "rmmod nvidia_uvm",
            "rmmod nvidia",
            "1 > sys/bus/pci/devices/0000:01:00.1/remove",
            "1 > sys/bus/pci/devices/0000:01:00.0/remove",
            "1 > sys/class/firmware-attributes/asus-armoury/attributes/dgpu_disable/current_value",
        ]
    );
    assert_eq!((m.eco(), m.dgpu()), (Some(true), Ok(None)));
    assert!(m.path("/sys/bus/pci/devices/0000:00:02.0").exists(), "the iGPU stays");
    assert_eq!(m.to_eco(), Ok(()));
    assert!(log(&m).is_empty(), "already there");

    assert_eq!(m.to_standard(), Ok(()));
    let l = log(&m);
    assert_eq!(l[0], "0 > sys/class/firmware-attributes/asus-armoury/attributes/dgpu_disable/current_value");
    assert_eq!(l[1], "1 > sys/bus/pci/rescan");
    assert_eq!(l.last().unwrap(), "systemctl start nvidia-powerd");
    assert_eq!(m.eco(), Some(false));
    assert!(m.dgpu().unwrap().is_some());
}

#[test]
fn older_kernel() {
    let m = laptop(WMI, "");
    assert_eq!(m.to_eco(), Ok(()));
    assert_eq!(log(&m).last().unwrap(), "1 > sys/devices/platform/asus-nb-wmi/dgpu_disable");
    assert_eq!(m.to_standard(), Ok(()));
}

#[test]
fn never_touches_a_card_in_use() {
    for opens in ["/dev/nvidia0", "/dev/dri/card1", "/dev/dri/renderD129"] {
        let m = new_kernel();
        m.os.process(50, "nvidia-persiste", "/dev/nvidia0");
        m.os.process(51, "bash", "/dev/dri/card0");
        m.os.process(52, "blender", opens);
        assert_eq!(m.to_eco(), Err(Stop::Busy(vec!["blender".into()])));
        assert!(log(&m).is_empty());
    }
}

const CARD: &str = "sys/bus/pci/devices/0000:01:00.0/drm/card1/uevent";
const RENDER: &str = "sys/bus/pci/devices/0000:01:00.0/drm/renderD129/uevent";

#[test]
fn kde_lets_go_without_closing() {
    let m = new_kernel();
    m.os.kde();
    assert_eq!(m.to_eco(), Ok(()));
    let l = log(&m);
    assert_eq!(l[..2], [format!("remove > {CARD}"), format!("remove > {RENDER}")]);
    assert!(l[2].starts_with("rmmod"), "{l:?}");
    assert_eq!(m.eco(), Some(true));
}

#[test]
fn kde_that_does_not_let_go() {
    let mut m = new_kernel();
    m.os.kde_lets_go = false;
    m.os.kde();
    assert!(matches!(m.to_eco(), Err(Stop::Busy(u)) if u.contains(&"kwin_wayland".to_owned())));
    let expected = [("remove", CARD), ("remove", RENDER), ("add", CARD), ("add", RENDER)].map(|(e, n)| format!("{e} > {n}"));
    assert_eq!(log(&m), expected, "the message is taken back and nothing else happens");
}

#[test]
fn kde_is_left_alone_while_a_program_uses_the_card() {
    let m = new_kernel();
    m.os.kde();
    m.os.process(800, "blender", "/dev/dri/renderD129");
    refuses(&m, Stop::Busy(vec!["blender".into()]));
}

#[test]
fn kde_gets_the_card_back_after_a_failure() {
    let mut m = new_kernel();
    m.os.stuck = Some("nvidia_drm");
    m.os.kde();
    assert!(matches!(m.to_eco(), Err(Stop::Failed(_))));
    assert!(log(&m).ends_with(&[format!("add > {CARD}"), format!("add > {RENDER}")]));
}

#[test]
fn other_desktops_are_not_sent_events() {
    let m = new_kernel();
    m.os.process(701, "gnome-shell", "/dev/dri/card1");
    m.os.process(700, "systemd-logind", "/dev/dri/card1");
    refuses(&m, Stop::Busy(vec!["gnome-shell".into()]));
    assert!(m.may_go_eco().is_ok(), "closing the desktop would help");
}

#[track_caller]
fn refuses(m: &Machine<Fake>, stop: Stop) {
    assert_eq!(m.to_eco(), Err(stop));
    assert!(log(m).is_empty());
}

#[test]
fn refuses_unsafe_situations() {
    let m = new_kernel();
    m.os.put(&format!("{ARMOURY}/gpu_mux_mode/current_value"), "0");
    refuses(&m, Stop::Ultimate);

    let m = new_kernel();
    m.os.put(&format!("{ARMOURY}/egpu_enable/current_value"), "1");
    refuses(&m, Stop::XgMobile);

    let m = new_kernel();
    m.os.put("sys/bus/pci/devices/0000:01:00.0/drm/card1/card1-HDMI-A-1/status", "connected");
    refuses(&m, Stop::Display);

    let mut m = new_kernel();
    m.os.active = vec!["supergfxd"];
    refuses(&m, Stop::Supergfxd);
}

#[test]
fn refuses_when_the_card_is_unclear() {
    let m = new_kernel();
    fs::remove_dir_all(m.root.join(ARMOURY)).unwrap();
    refuses(&m, Stop::Unsupported("no dgpu_disable attribute".into()));

    let m = new_kernel();
    fs::remove_dir_all(m.path("/sys/bus/pci/devices/0000:00:02.0")).unwrap();
    refuses(&m, Stop::Unsupported("the discrete GPU is the only one".into()));

    let m = new_kernel();
    m.os.put("sys/bus/pci/devices/0000:05:00.0/class", "0x030000");
    m.os.put("sys/bus/pci/devices/0000:05:00.0/vendor", AMD);
    refuses(&m, Stop::Unsupported("2 discrete GPUs found".into()));
    // A Thunderbolt card does not count.
    m.os.put("sys/bus/pci/devices/0000:05:00.0/removable", "removable");
    assert_eq!(m.to_eco(), Ok(()));
}

#[test]
fn puts_everything_back_when_a_step_fails() {
    let mut m = new_kernel();
    m.os.stuck = Some("nvidia_modeset");
    assert_eq!(m.to_eco(), Err(Stop::Failed("the driver module nvidia_modeset is in use".into())));
    let l = log(&m);
    assert!(!l.iter().any(|s| s.contains("remove") || s.contains("dgpu_disable")), "{l:?}");
    assert!(m.path("/sys/module/nvidia_drm").exists());

    let mut m = new_kernel();
    m.os.firmware_refuses = true;
    assert!(matches!(m.to_eco(), Err(Stop::Failed(_))));
    assert_eq!(m.eco(), Some(false));
    assert!(m.dgpu().unwrap().is_some() && m.path("/sys/module/nvidia_drm").exists());
}

#[test]
fn card_that_does_not_return() {
    let mut m = new_kernel();
    m.os.card_returns = false;
    assert_eq!(m.to_eco(), Ok(()));
    assert_eq!(m.to_standard(), Err(Stop::NeedsRestart));
}

#[test]
fn amd_card_next_to_amd_igpu() {
    let m = new_kernel();
    for d in ["0000:00:02.0", "0000:01:00.0", "0000:01:00.1"] {
        m.os.put(&format!("sys/bus/pci/devices/{d}/vendor"), AMD);
    }
    assert_eq!(m.to_eco(), Ok(()));
    let l = log(&m);
    assert!(l[0].ends_with("0000:01:00.1/remove") && l.len() == 3, "no module is unloaded: {l:?}");
}
