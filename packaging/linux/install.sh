#!/bin/sh
# Installs asus-gpu-toggle:   sudo ./install.sh
# Removes it:                 sudo ./install.sh --uninstall
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=${DESTDIR:-}
id=io.github.ethernalfire58.asus-gpu-toggle

bin=$root/usr/local/bin/asus-gpu-toggle
policy=$root/usr/share/polkit-1/actions/$id.policy
unit=$root/etc/systemd/system/asus-gpu-toggle-boot.service
entry=$root/usr/local/share/applications/asus-gpu-toggle.desktop
state=$root/var/lib/asus-gpu-toggle

if [ -z "$root" ] && [ "$(id -u)" -ne 0 ]; then
    echo "Run this with sudo." >&2
    exit 1
fi

# Runs the program as the person who called sudo, inside their desktop session.
as_user() {
    [ -z "$root" ] && [ -n "${SUDO_USER:-}" ] && [ -x "$bin" ] || return 0
    uid=$(id -u "$SUDO_USER")
    [ -S "/run/user/$uid/bus" ] || return 0
    runuser -u "$SUDO_USER" -- env HOME="$(getent passwd "$SUDO_USER" | cut -d: -f6)" \
        XDG_RUNTIME_DIR="/run/user/$uid" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \
        "$bin" "$@" || true
}

if [ "${1:-}" = --uninstall ]; then
    as_user --unbind-key 2>/dev/null
    [ -n "$root" ] || systemctl disable asus-gpu-toggle-boot.service 2>/dev/null || true
    rm -f "$bin" "$policy" "$unit" "$entry" "$state/eco-at-boot"
    if [ -d "$state" ]; then rmdir "$state"; fi
    [ -n "$root" ] || systemctl daemon-reload
    echo "Removed. The GPU mode stays as it is."
    exit 0
elif [ $# -gt 0 ]; then
    echo "usage: $0 [--uninstall]" >&2
    exit 1
fi

if [ ! -f "$here/asus-gpu-toggle" ]; then
    echo "The program is missing next to this script. Use the archive from the Releases page." >&2
    exit 1
fi

install -D -m 755 "$here/asus-gpu-toggle" "$bin"
install -D -m 644 "$here/$id.policy" "$policy"
install -D -m 644 "$here/asus-gpu-toggle-boot.service" "$unit"
install -D -m 644 "$here/asus-gpu-toggle.desktop" "$entry"

if [ -z "$root" ]; then
    systemctl daemon-reload
    systemctl enable asus-gpu-toggle-boot.service
    for tool in pkexec notify-send; do
        command -v "$tool" >/dev/null || echo "Missing: $tool. Install it with your package manager."
    done
    # polkit notices the new rule after a moment. Until then it would ask for a password.
    tries=0
    while [ $tries -lt 20 ] && ! pkaction --action-id "$id.switch" >/dev/null 2>&1; do
        sleep 0.5
        tries=$((tries + 1))
    done
fi
echo "Installed. This laptop:"
"$bin" --status
echo
as_user --setup-key
