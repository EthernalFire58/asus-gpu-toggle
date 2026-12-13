//! On-screen wording. To add a language: write another `Text` and list it in `for_locale`.

/// Each system uses its own subset.
#[allow(dead_code)]
pub struct Text {
    pub eco: &'static str,
    pub standard: &'static str,
    pub gpu_off: &'static str,
    pub gpu_on: &'static str,
    pub switching: &'static str,
    pub failed: &'static str,
    pub no_driver: &'static str,
    pub unsupported: &'static str,
    pub unchanged: &'static str,
    pub unreadable: &'static str,
    pub ultimate: &'static str,
    pub ultimate_hint: &'static str,
    pub display: &'static str,
    pub display_hint: &'static str,
    pub xgm: &'static str,
    pub xgm_hint: &'static str,
    pub busy: &'static str,
    pub unknown_use: &'static str,
    pub close_apps: &'static str,
    pub press_again: &'static str,
    // Linux
    pub no_attribute: &'static str,
    pub no_permission: &'static str,
    pub supergfxd: &'static str,
    pub supergfxd_hint: &'static str,
    pub at_restart: &'static str,
    pub queued: &'static str,
    pub queued_hint: &'static str,
    pub needs_restart: &'static str,
    pub closes_everything: &'static str,
    pub nothing_changed: &'static str,
    pub needs_terminal: &'static str,
}

pub static EN: Text = Text {
    eco: "Eco Mode",
    standard: "Standard Mode",
    gpu_off: "Graphics card off",
    gpu_on: "Graphics card on",
    switching: "Switching…",
    failed: "Could not switch",
    no_driver: "ASUS driver not found",
    unsupported: "This laptop is not supported",
    unchanged: "The GPU mode did not change",
    unreadable: "The GPU mode is unreadable",
    ultimate: "Ultimate is on",
    ultimate_hint: "Change to Standard first",
    display: "Display connected",
    display_hint: "Unplug it to use Eco",
    xgm: "XG Mobile is on",
    xgm_hint: "Turn it off to use Eco",
    busy: "GPU in use",
    unknown_use: "Turn the GPU off?",
    close_apps: "Close games and 3D apps",
    press_again: "Press again to turn off",
    no_attribute: "No Eco switch found in the kernel",
    no_permission: "Permission was not given",
    supergfxd: "supergfxd is running",
    supergfxd_hint: "Use supergfxctl, or turn it off first",
    at_restart: "Press again to switch at the next restart",
    queued: "Eco at next restart",
    queued_hint: "The GPU stays on until then",
    needs_restart: "Restart to use the graphics card",
    closes_everything: "This closes the desktop and EVERY OPEN PROGRAM, without saving. Go on? [y/N]",
    nothing_changed: "Nothing was changed.",
    needs_terminal: "Run --eco-now in a terminal: it has to ask you first.",
};

pub static TR: Text = Text {
    eco: "Eco Mod",
    standard: "Standart Mod",
    gpu_off: "Ekran kartı kapalı",
    gpu_on: "Ekran kartı açık",
    switching: "Geçiliyor…",
    failed: "Geçiş yapılamadı",
    no_driver: "ASUS sürücüsü bulunamadı",
    unsupported: "Bu bilgisayar desteklenmiyor",
    unchanged: "GPU modu değişmedi",
    unreadable: "GPU modu okunamadı",
    ultimate: "Ultimate mod açık",
    ultimate_hint: "Önce Standart moda geç",
    display: "Harici ekran bağlı",
    display_hint: "Eco için kabloyu çıkar",
    xgm: "XG Mobile açık",
    xgm_hint: "Eco için onu kapat",
    busy: "GPU kullanımda",
    unknown_use: "GPU kapatılsın mı?",
    close_apps: "Oyun ve 3B programları kapat",
    press_again: "Kapatmak için tekrar bas",
    no_attribute: "Çekirdekte Eco anahtarı bulunamadı",
    no_permission: "İzin verilmedi",
    supergfxd: "supergfxd çalışıyor",
    supergfxd_hint: "supergfxctl kullan ya da önce onu kapat",
    at_restart: "Yeniden başlatınca geçmek için tekrar bas",
    queued: "Yeniden başlatınca Eco",
    queued_hint: "Ekran kartı o zamana kadar açık kalır",
    needs_restart: "Ekran kartı için yeniden başlat",
    closes_everything: "Bu, masaüstünü ve AÇIK OLAN TÜM PROGRAMLARI kaydetmeden kapatır. Devam edilsin mi? [e/H]",
    nothing_changed: "Hiçbir şey değişmedi.",
    needs_terminal: "--eco-now komutunu terminalde çalıştır: önce sana sorması gerekiyor.",
};

pub fn for_locale(locale: &str) -> &'static Text {
    if locale.to_lowercase().starts_with("tr") { &TR } else { &EN }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_language() {
        assert_eq!(for_locale("tr-TR").eco, TR.eco);
        assert_eq!(for_locale("de-DE").eco, EN.eco);
        assert_eq!(for_locale("").eco, EN.eco);
    }
}
