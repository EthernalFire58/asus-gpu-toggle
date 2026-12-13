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

if [ "$(id -u)" -eq 0 ]; then echo "Run this as your normal user, not with sudo."; exit 1; fi
report=$HOME/asus-gpu-toggle-report.txt
since=$(date '+%Y-%m-%d %H:%M:%S')
: > "$report"

say "Installing"
newest() {
    curl -fsSL "https://api.github.com/repos/${repo#https://github.com/}/releases?per_page=30" |
        sed -n 's/.*"tag_name": *"v\([0-9.]*\)".*/\1/p' | sort -V | tail -n 1
}
version=${1:-$(newest)}
if [ -z "$version" ]; then echo "Cannot reach GitHub. Is the internet connected?"; exit 1; fi
echo "Testing version $version"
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

say "2. To Eco, as the key would do it"
echo "With KDE open this is expected to say that the GPU is in use, and to change nothing."
echo "Nothing is closed."
sleep 1
if try $name --eco; then note "RESULT eco from desktop: works"; else note "RESULT eco from desktop: refused"; fi
tail -n 1 "${XDG_STATE_HOME:-$HOME/.local/state}/$name/log.txt" | sed 's/^/   log: /' | tee -a "$report"
sleep 2; state

say "3. The key"
echo "Press the key once: M3, or the one you chose during the installation."
echo "It should show the same notification as step 2. Wait 10 seconds for it."
read -r -p "Did it? [y/n] " a; note "key works: $a"
read -r -p "Did the microphone react to the key? [y/n] " a; note "key still mutes the microphone: $a"

if [ "$before" != "$(eco)" ]; then
    if [ "$before" = 1 ]; then try $name --eco; else try $name --standard; fi
fi
kernel_log "$since"
note "finished, eco=$(eco)"
say "Done. The report is $report"
