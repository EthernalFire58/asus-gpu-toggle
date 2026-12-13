#!/bin/bash
# Tests asus-gpu-toggle on a real laptop and writes a report you can share.
# Made for a live USB session, but works on an installed system too.
#
#   curl -fLO https://raw.githubusercontent.com/EthernalFire58/asus-gpu-toggle/main/scripts/test-linux.sh
#   bash test-linux.sh            tests the latest release
#   bash test-linux.sh 1.2.0      tests that version, such as a pre-release
#
# At the end it puts back the GPU mode it found. With --after-desktop it is the second
# half of the test, which the script starts by itself.
set -u

repo=https://github.com/EthernalFire58/asus-gpu-toggle
name=asus-gpu-toggle

say() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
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

if [ "${1:-}" = --after-desktop ]; then
    # Started as root by systemd-run: the desktop is closed, so nothing should hold the card.
    report=$2 before=$3 since=$4
    note ""; note "### with the desktop closed"
    systemctl stop display-manager.service
    sleep 4
    try $name --root standard; sleep 3
    if try $name --root eco; then note "RESULT eco without desktop: works"; else note "RESULT eco without desktop: FAILED"; fi
    state; sleep 2
    if try $name --root standard; then note "RESULT standard without desktop: works"; else note "RESULT standard without desktop: FAILED"; fi
    state
    if [ "$before" = 1 ]; then try $name --root eco; fi
    kernel_log "$since"
    note "finished, eco=$(eco)"
    sync
    systemctl start display-manager.service
    exit
fi

if [ "$(id -u)" -eq 0 ]; then echo "Run this as your normal user, not with sudo."; exit 1; fi
self=$(readlink -f "$0") # before any cd
report=$HOME/asus-gpu-toggle-report.txt
since=$(date '+%Y-%m-%d %H:%M:%S')
: > "$report"

say "Installing"
version=${1:-$(curl -fsSLo /dev/null -w '%{url_effective}' $repo/releases/latest | sed 's/.*\/v//')}
if [ "$($name --version 2>/dev/null)" != "$version" ]; then
    work=$(mktemp -d)
    cd "$work" || exit 1
    archive=$name-$version-linux-x64.tar.gz
    if ! curl -fLO "$repo/releases/download/v$version/$archive" || ! curl -fsSLO "$repo/releases/download/v$version/$archive.sha256"; then
        echo "Download failed. Is the internet connected?"; exit 1
    fi
    sha256sum -c "$archive.sha256" || exit 1
    tar xf "$archive"
    sudo ./$name/install.sh || exit 1
fi

say "This laptop"
# shellcheck disable=SC1091
note "system: $(. /etc/os-release; echo "$PRETTY_NAME"), ${XDG_CURRENT_DESKTOP:-no desktop} on ${XDG_SESSION_TYPE:-?}"
note "plasma: $(plasmashell --version 2>/dev/null || echo none)"
$name --status | tee -a "$report"
state
before=$(eco)
if [ "$before" = none ]; then
    note "RESULT not supported: this kernel offers no dgpu_disable"
    echo "Nothing to test. The report is $report"
    exit 1
fi

say "1. To Standard, as the key would do it"
echo "A notification should appear, and no password prompt."
if [ "$before" = 0 ]; then note "(already in Standard)"; fi
if try $name --standard; then note "RESULT standard from desktop: works"; else note "RESULT standard from desktop: FAILED"; fi
sleep 5; state
read -r -p "Did a notification appear? [y/n] " a; note "notification seen: $a"
read -r -p "Were you asked for a password in this step, after the installation? [y/n] " a; note "password asked: $a"

say "2. To Eco, as the key would do it, with the desktop open"
echo "The screen may flicker once. Your open programs should stay open."
echo "To be safe, save your work first."
read -r -p "Press Enter to go on " _
eco_works=no
if try $name --eco; then eco_works=yes; note "RESULT eco from desktop: works"; else note "RESULT eco from desktop: refused or failed"; fi
tail -n 1 "${XDG_STATE_HOME:-$HOME/.local/state}/$name/log.txt" | sed 's/^/   log: /' | tee -a "$report"
sleep 2; state
read -r -p "Are the desktop and your programs still open and working? [y/n] " a; note "desktop still works: $a"

if [ $eco_works = yes ]; then
    say "3. Both ways once more"
    if try $name --standard; then note "RESULT standard, second time: works"; else note "RESULT standard, second time: FAILED"; fi
    sleep 5; state
    if try $name --eco; then note "RESULT eco, second time: works"; else note "RESULT eco, second time: FAILED"; fi
    sleep 2; state
    read -r -p "Is everything still working? [y/n] " a; note "still works after the second time: $a"
    say "4. The key"
    echo "Press M3 (or the key you chose) once and wait 10 seconds. Nothing to press? Just go on."
    key_before=$(eco)
    read -r -p "Then press Enter " _
    note "key: eco was $key_before, is now $(eco)"
    if [ "$(eco)" != "$before" ]; then
        if [ "$before" = 0 ]; then try $name --standard; else try $name --eco; fi
    fi
    kernel_log "$since"
    note "finished, eco=$(eco)"
    say "Done, and everything worked. The report is $report"
    exit
fi

say "3. Both ways with the desktop closed"
echo "The screen goes dark for up to a minute, then the desktop comes back."
echo "EVERY OPEN PROGRAM IS CLOSED. Save your work first."
read -r -p "Go on? [y/N] " a
if [ "$a" != y ]; then
    note "(step 3 skipped)"
    if [ "$before" != "$(eco)" ]; then
        if [ "$before" = 1 ]; then try $name --eco; else try $name --standard; fi
    fi
    kernel_log "$since"
    echo "The report is $report"
    exit
fi
sudo install -m 755 "$self" /run/$name-test.sh
echo "When the desktop is back, open: $report"
sleep 3
sudo systemd-run --unit=$name-test --collect bash /run/$name-test.sh --after-desktop "$report" "$before" "$since"
