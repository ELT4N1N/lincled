#!/usr/bin/env bash
set -euo pipefail

PACKAGE="lincled"
VERSION=$(grep '^version' Cargo.toml | head -1 | sed 's/.*= "\(.*\)"/\1/')
CARGO_TARGET="${1:-}"

# ── Build ─────────────────────────────────────────────────────────────────────

if [ -n "$CARGO_TARGET" ]; then
    cargo build --release --target "$CARGO_TARGET"
    BINARY="target/$CARGO_TARGET/release/lincled"
    case "$CARGO_TARGET" in
        aarch64-*) DEB_ARCH="arm64"  ;;
        x86_64-*)  DEB_ARCH="amd64"  ;;
        armv7-*)   DEB_ARCH="armhf"  ;;
        *)         DEB_ARCH="$CARGO_TARGET" ;;
    esac
else
    cargo build --release
    BINARY="target/release/lincled"
    case "$(uname -m)" in
        x86_64)  DEB_ARCH="amd64"  ;;
        aarch64) DEB_ARCH="arm64"  ;;
        armv7l)  DEB_ARCH="armhf"  ;;
        *)       DEB_ARCH="$(uname -m)" ;;
    esac
fi

command -v dpkg-deb >/dev/null 2>&1 || { echo "dpkg-deb not found — install dpkg" >&2; exit 1; }

strip "$BINARY" 2>/dev/null || true

# ── Package tree ──────────────────────────────────────────────────────────────

PKG_DIR="${PACKAGE}_${VERSION}_${DEB_ARCH}"
rm -rf "$PKG_DIR"

install -Dm755 "$BINARY"                    "$PKG_DIR/usr/local/bin/lincled"
install -Dm644 contrib/lincled.service      "$PKG_DIR/lib/systemd/system/lincled.service"

# ── DEBIAN/control ────────────────────────────────────────────────────────────

mkdir -p "$PKG_DIR/DEBIAN"

cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: $PACKAGE
Version: $VERSION
Section: utils
Priority: optional
Architecture: $DEB_ARCH
Depends: libc6
Maintainer: ELT4N1N
Description: Lincstation N2 LED controller
 CLI tool and systemd daemon for controlling the status LEDs and RGB
 strip on the Lincstation N2 via I2C (bus 0, device 0x26).
 Supports solid/breath/loop RGB modes, per-LED white/yellow control,
 and a daemon mode that flashes LEDs on device activity.
EOF

# ── DEBIAN/postinst ───────────────────────────────────────────────────────────

cat > "$PKG_DIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
case "$1" in
    configure)
        systemctl daemon-reload || true
        ;;
esac
EOF
chmod 755 "$PKG_DIR/DEBIAN/postinst"

# ── DEBIAN/prerm ──────────────────────────────────────────────────────────────

cat > "$PKG_DIR/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
case "$1" in
    remove|upgrade|deconfigure)
        systemctl stop    lincled || true
        systemctl disable lincled || true
        ;;
esac
EOF
chmod 755 "$PKG_DIR/DEBIAN/prerm"

# ── DEBIAN/postrm ─────────────────────────────────────────────────────────────

cat > "$PKG_DIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
case "$1" in
    remove|purge)
        systemctl daemon-reload || true
        ;;
esac
EOF
chmod 755 "$PKG_DIR/DEBIAN/postrm"

# ── Build package ─────────────────────────────────────────────────────────────

dpkg-deb --root-owner-group --build "$PKG_DIR"
echo "Built: ${PKG_DIR}.deb"
