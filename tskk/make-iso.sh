#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

if [[ ! -f dist/tskk.k || ! -f dist/tskk.efi || ! -f dist/tskk.m ]]; then
    ./build.sh
fi

# Build static live-installer /init for the ISO
(cd installer && cargo build --release --target x86_64-unknown-linux-musl --offline)

VMLINUZ="${1:-}"
if [[ -z "$VMLINUZ" ]]; then
    VMLINUZ="$(ls -1 /boot/vmlinuz* 2>/dev/null | head -n1 || true)"
fi

if [[ -z "$VMLINUZ" || ! -f "$VMLINUZ" ]]; then
    echo "ERROR: No Linux kernel (vmlinuz) found to pack the live installer ISO."
    echo "Run this on your Linux host or pass a kernel path:"
    echo "  ./make-iso.sh /path/to/vmlinuz"
    exit 1
fi

INITRD_DIR="/tmp/tskk-initrd-root"
ISO_DIR="/tmp/tskk-iso-root"
rm -rf "$INITRD_DIR" "$ISO_DIR"
mkdir -p "$INITRD_DIR/tskk" "$INITRD_DIR/modules" "$ISO_DIR/boot/grub"

# Pack decompressed storage/fs kernel modules (nvme, vfat, virtio_blk) if present
KVER="$(basename "$VMLINUZ" | sed 's/^vmlinuz-//')"
MOD_DIR="/usr/lib/modules/$KVER/kernel"
if [[ -d "$MOD_DIR" ]]; then
    for mod in nvme-auth nvme-keyring nvme-core nvme fat vfat nls_cp437 nls_ascii virtio_blk; do
        FOUND="$(find "$MOD_DIR" -name "${mod}.ko*" 2>/dev/null | head -n1 || true)"
        if [[ -n "$FOUND" ]]; then
            if [[ "$FOUND" == *.zst ]] && command -v zstd >/dev/null 2>&1; then
                zstd -dq "$FOUND" -o "$INITRD_DIR/modules/${mod}.ko"
            elif [[ "$FOUND" == *.ko ]]; then
                cp "$FOUND" "$INITRD_DIR/modules/${mod}.ko"
            fi
        fi
    done
fi

cp installer/target/x86_64-unknown-linux-musl/release/init "$INITRD_DIR/init"
chmod 755 "$INITRD_DIR/init"
cp dist/tskk.k "$INITRD_DIR/tskk/tskk.k"
cp dist/tskk.m "$INITRD_DIR/tskk/tskk.m"
cp dist/tskk.efi "$INITRD_DIR/tskk/tskk.efi"
cp daemon/target/x86_64-unknown-linux-musl/release/tskkd "$INITRD_DIR/tskk/tskkd"
chmod 755 "$INITRD_DIR/tskk/tskkd"

(cd "$INITRD_DIR" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -9 > "$ISO_DIR/boot/initrd.img")
cp "$VMLINUZ" "$ISO_DIR/boot/vmlinuz"

cat > "$ISO_DIR/boot/grub/grub.cfg" << 'EOF'
set timeout=0
set default=0

menuentry "tskk Installer" {
    linux /boot/vmlinuz quiet loglevel=3
    initrd /boot/initrd.img
}
EOF

grub-mkrescue -o dist/tskk.iso "$ISO_DIR"
rm -rf "$INITRD_DIR" "$ISO_DIR"
ls -lh dist/tskk.iso
