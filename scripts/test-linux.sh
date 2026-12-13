#!/bin/bash
# Tests asus-gpu-toggle on a real laptop and writes a report you can share.
# Made for a live USB session, but works on an installed system too.
#
#   curl -fLO https://raw.githubusercontent.com/EthernalFire58/asus-gpu-toggle/main/scripts/test-linux.sh
#   bash test-linux.sh            tests the newest version, also a pre-release
#   bash test-linux.sh 1.1.2      tests that version
#
# It closes no programs, and at the end it puts back the GPU mode it found.
set -u

repo=https://github.com/EthernalFire58/asus-gpu-toggle
name=asus-gpu-toggle

say() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
# Picks the wording: L "English" "Turkish"
lang=en
L() { if [ $lang = tr ]; then printf '%s\n' "$2"; else printf '%s\n' "$1"; fi; }
# Asks until the answer is clear, and records it in the report as y or n.
ask() {
    local a
    while :; do
        read -r -p "$(L "$2 [y/n] " "$3 [e/h] ") " a || { a=-; break; }
        case $a in
            [yYeE]*) a=y; break ;;
            [nNhH]*) a=n; break ;;
        esac
    done
    note "$1: $a"
}
note() { printf '%s\n' "$*" | tee -a "$report"; }
eco() {
    local f
    for f in /sys/class/firmware-attributes/asus-armoury/attributes/dgpu_disable/current_value \
        /sys/devices/platform/asus-nb-wmi/dgpu_disable; do
        [ -r "$f" ] && { cat "$f"; return; }
    done
    echo none
}
# Graphics cards on the bus and loaded GPU modules. No serial numbers.
state() {
    note "   eco=$(eco)"
    lspci -nn | grep -E 'VGA|3D|Display' | sed 's/^/   /' | tee -a "$report"
    note "   modules: $(lsmod | awk '$1 ~ /^(nvidia|nouveau|amdgpu|i915|xe)/ {printf "%s(%s) ", $1, $3}')"
}
# Runs a command and records how long it took and how it ended.
try() {
    local start code
    note "\$ $*"
    start=$(date +%s%N)
    "$@" 2>&1 | sed 's/^/   /' | tee -a "$report"
    code=${PIPESTATUS[0]}
    note "   exit=$code ms=$((($(date +%s%N) - start) / 1000000))"
    return "$code"
}
kernel_log() {
    note "kernel messages:"
    journalctl -k --since "$1" --no-pager -o cat 2>/dev/null | grep -iE 'asus|nvidia|nouveau|amdgpu|pci 0000|BUG|Oops|Call Trace' | uniq -c | tail -60 | sed 's/^/   /' >> "$report"
}

case ${LC_ALL:-${LC_MESSAGES:-${LANG:-}}} in
    tr*) lang=tr ;;
    *)
        read -r -p "Türkçe için t yazıp Enter'a bas. For English just press Enter: " a
        # The program and its notifications follow LANG, the installer too.
        case $a in [tT]*) lang=tr; unset LC_ALL LC_MESSAGES; export LANG=tr_TR.UTF-8 ;; esac
        ;;
esac
if [ "$(id -u)" -eq 0 ]; then L "Run this as your normal user, not with sudo." "Bunu sudo olmadan, normal kullanıcınla çalıştır."; exit 1; fi
L "This test closes no programs and deletes nothing. It takes about two minutes." \
    "Bu test hiçbir programı kapatmaz, hiçbir şeyi silmez. Yaklaşık iki dakika sürer."
report=$HOME/asus-gpu-toggle-report.txt
since=$(date '+%Y-%m-%d %H:%M:%S')
: > "$report"

say "$(L "Installing" "Kuruluyor")"
newest() {
    curl -fsSL "https://api.github.com/repos/${repo#https://github.com/}/releases?per_page=30" |
        sed -n 's/.*"tag_name": *"v\([0-9.]*\)".*/\1/p' | sort -V | tail -n 1
}
version=${1:-$(newest)}
if [ -z "$version" ]; then L "Cannot reach GitHub. Is the internet connected?" "GitHub'a ulaşılamıyor. İnternet bağlı mı?"; exit 1; fi
L "Testing version $version" "Denenen sürüm: $version"
if [ "$($name --version 2>/dev/null)" != "$version" ]; then
    work=$(mktemp -d)
    cd "$work" || exit 1
    archive=$name-$version-linux-x64.tar.gz
    if ! curl -fLO "$repo/releases/download/v$version/$archive" || ! curl -fsSLO "$repo/releases/download/v$version/$archive.sha256"; then
        L "Download failed. Is the internet connected?" "İndirilemedi. İnternet bağlı mı?"; exit 1
    fi
    sha256sum -c "$archive.sha256" || exit 1
    tar xf "$archive"
    sudo LANG="${LANG:-}" ./$name/install.sh || exit 1
fi

say "$(L "This laptop" "Bu bilgisayar")"
# shellcheck disable=SC1091
note "system: $(. /etc/os-release; echo "$PRETTY_NAME"), ${XDG_CURRENT_DESKTOP:-no desktop} on ${XDG_SESSION_TYPE:-?}"
note "plasma: $(plasmashell --version 2>/dev/null || echo none)"
$name --status | tee -a "$report"
state
before=$(eco)
if [ "$before" = none ]; then
    note "RESULT not supported: this kernel offers no dgpu_disable"
    L "Nothing to test. The report is $report" "Denenecek bir şey yok. Rapor: $report"
    exit 1
fi

say "$(L "1. Turning the graphics card on (Standard)" "1. Ekran kartı açılıyor (Standart)")"
L "A notification should appear in a corner of the screen." "Ekranın bir köşesinde bildirim çıkması lazım."
if [ "$before" = 0 ]; then note "(already in Standard)"; fi
if try $name --standard; then note "RESULT standard from desktop: works"; else note "RESULT standard from desktop: FAILED"; fi
sleep 5; state
ask "notification seen" "Did a notification appear?" "Bildirim çıktı mı?"

say "$(L "2. Turning the graphics card off (Eco)" "2. Ekran kartı kapatılıyor (Eco)")"
L "With KDE open it will probably say that the GPU is in use, and change nothing. That is fine." \
    "KDE açıkken büyük ihtimalle \"GPU kullanımda\" der ve hiçbir şeyi değiştirmez. Bu normal."
sleep 1
if try $name --eco; then note "RESULT eco from desktop: works"; else note "RESULT eco from desktop: refused"; fi
tail -n 1 "${XDG_STATE_HOME:-$HOME/.local/state}/$name/log.txt" | sed 's/^/   log: /' | tee -a "$report"
sleep 2; state

say "$(L "3. The key" "3. Tuş")"
L "Now press M3 once (or the key you chose) and wait 10 seconds." "Şimdi M3'e (veya seçtiğin tuşa) bir kez bas ve 10 saniye bekle."
ask "key works" "Did a notification about the graphics card appear?" "Ekran kartıyla ilgili bir bildirim çıktı mı?"
ask "key still mutes the microphone" "Did the key also mute the microphone?" "Tuş mikrofonu da kapattı mı?"

if [ "$before" != "$(eco)" ]; then
    if [ "$before" = 1 ]; then try $name --eco; else try $name --standard; fi
fi
kernel_log "$since"
note "finished, eco=$(eco)"
say "$(L "Done. Thank you!" "Bitti, teşekkürler!")"
if command -v wl-copy >/dev/null && wl-copy < "$report" 2>/dev/null ||
    busctl --user call org.kde.klipper /klipper org.kde.klipper.klipper setClipboardContents s "$(cat "$report")" >/dev/null 2>&1; then
    L "The report has been copied: paste it with Ctrl+V where you want to send it." \
        "Rapor kopyalandı: göndereceğin yere Ctrl+V ile yapıştır."
fi
L "It is also in this file: $report" "Şu dosyada da duruyor: $report"
L "On a live USB the file is gone after a restart, so send it first." "Canlı USB'de bu dosya yeniden başlatınca silinir, önce raporu gönder."
