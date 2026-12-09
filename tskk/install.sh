#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
    echo "Please run as root: sudo $0"
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="$SCRIPT_DIR/dist"
if [[ ! -f "$DIST_DIR/tskk.k" && -f "$SCRIPT_DIR/boot/tskk.k" ]]; then
    # Running directly from mounted tskk.iso
    DIST_DIR="$SCRIPT_DIR"
    TSKK_K="$SCRIPT_DIR/boot/tskk.k"
    TSKK_M="$SCRIPT_DIR/boot/tskk.m"
    TSKK_EFI="$SCRIPT_DIR/EFI/tskk/tskk.efi"
else
    TSKK_K="$DIST_DIR/tskk.k"
    TSKK_M="$DIST_DIR/tskk.m"
    TSKK_EFI="$DIST_DIR/tskk.efi"
fi

if [[ ! -f "$TSKK_M" || ! -f "$TSKK_EFI" ]]; then
    echo "Error: tskk build files not found. Run ./build.sh first."
    exit 1
fi

echo "=========================================="
echo "  tskk Installer (All OSes / BIOS & UEFI)"
echo "=========================================="
echo ""
echo "Available drives:"
lsblk -dpno NAME,SIZE,MODEL,TRAN | nl -w2 -s') '
echo ""

mapfile -t DRIVES < <(lsblk -dpno NAME)
if [[ ${#DRIVES[@]} -eq 0 ]]; then
    echo "No drives found."
    exit 1
fi

read -rp "Select drive number to install tskk to [1-${#DRIVES[@]}]: " CHOICE
if ! [[ "$CHOICE" =~ ^[0-9]+$ ]] || (( CHOICE < 1 || CHOICE > ${#DRIVES[@]} )); then
    echo "Invalid selection."
    exit 1
fi

DRIVE="${DRIVES[$((CHOICE - 1))]}"
echo "Selected drive: $DRIVE"
echo ""
lsblk -o NAME,SIZE,FSTYPE,PARTTYPENAME,MOUNTPOINT "$DRIVE"
echo ""

# Find EFI System Partition (PARTTYPE c12a7328-f81f-11d2-ba4b-00a0c93ec93b or vfat /boot/efi)
ESP_PART="$(lsblk -rno NAME,PARTTYPE,FSTYPE "$DRIVE" | awk 'tolower($2)=="c12a7328-f81f-11d2-ba4b-00a0c93ec93b" || ($3=="vfat" && $2=="0xef") {print "/dev/"$1; exit}')"
if [[ -z "$ESP_PART" ]]; then
    ESP_PART="$(lsblk -rno NAME,FSTYPE,MOUNTPOINT "$DRIVE" | awk '$2=="vfat" && ($3=="/boot/efi" || $3=="/efi" || $3=="/boot") {print "/dev/"$1; exit}')"
fi

# Find Linux root partition (if any)
ROOT_PART="$(lsblk -rno NAME,FSTYPE,MOUNTPOINT "$DRIVE" | awk '$3=="/" {print "/dev/"$1; exit}')"
if [[ -z "$ROOT_PART" ]]; then
    ROOT_PART="$(lsblk -rno NAME,FSTYPE "$DRIVE" | awk '$2 ~ /^(ext4|btrfs|xfs|f2fs)$/ {print "/dev/"$1; exit}')"
fi

# Mount helper
MNT_ESP=""
MNT_ROOT=""
cleanup() {
    if [[ -n "$MNT_ESP" ]] && mountpoint -q "$MNT_ESP"; then umount "$MNT_ESP" || true; rmdir "$MNT_ESP" || true; fi
    if [[ -n "$MNT_ROOT" ]] && mountpoint -q "$MNT_ROOT"; then umount "$MNT_ROOT" || true; rmdir "$MNT_ROOT" || true; fi
}
trap cleanup EXIT

# ---------------------------------------------------------
# 1. UEFI Installation (if ESP exists on selected drive)
# ---------------------------------------------------------
if [[ -n "$ESP_PART" ]]; then
    echo "[UEFI] Found EFI System Partition: $ESP_PART"
    ESP_DIR="$(lsblk -rno MOUNTPOINT "$ESP_PART" | head -n1)"
    if [[ -z "$ESP_DIR" ]]; then
        MNT_ESP="$(mktemp -d /tmp/tskk-esp.XXXXXX)"
        mount "$ESP_PART" "$MNT_ESP"
        ESP_DIR="$MNT_ESP"
    fi

    mkdir -p "$ESP_DIR/EFI/tskk"
    cp "$TSKK_EFI" "$ESP_DIR/EFI/tskk/tskk.efi"
    echo "[UEFI] Installed $ESP_DIR/EFI/tskk/tskk.efi"

    # Auto-detect existing OS bootloader on this ESP for target.cfg
    TARGET_EFI=""
    for cand in \
        "/EFI/systemd/systemd-bootx64.efi" \
        "/EFI/pika/grubx64.efi" \
        "/EFI/kali/grubx64.efi" \
        "/EFI/ubuntu/grubx64.efi" \
        "/EFI/debian/grubx64.efi" \
        "/EFI/fedora/grubx64.efi" \
        "/EFI/arch/grubx64.efi" \
        "/EFI/refind/refind_x64.efi" \
        "/EFI/Microsoft/Boot/bootmgfw.efi"; do
        if [[ -f "$ESP_DIR$cand" ]]; then
            TARGET_EFI="${cand//\//\\}"
            break
        fi
    done

    if [[ -z "$TARGET_EFI" ]]; then
        FOUND_EFI="$(find "$ESP_DIR/EFI" -maxdepth 2 \( -iname "systemd-bootx64.efi" -o -iname "grubx64.efi" \) ! -path "*/tskk/*" 2>/dev/null | head -n1 || true)"
        if [[ -n "$FOUND_EFI" ]]; then
            REL_EFI="${FOUND_EFI#$ESP_DIR}"
            TARGET_EFI="${REL_EFI//\//\\}"
        fi
    fi

    if [[ -n "$TARGET_EFI" ]]; then
        echo "$TARGET_EFI" > "$ESP_DIR/EFI/tskk/target.cfg"
        echo "[UEFI] Configured target.cfg -> $TARGET_EFI"
    fi

    # Add systemd-boot menu entry if systemd-boot is used
    if [[ -d "$ESP_DIR/loader/entries" ]]; then
        cat > "$ESP_DIR/loader/entries/tskk.conf" << 'EOF'
title tskk (Performance Boot)
efi /EFI/tskk/tskk.efi
EOF
        echo "[UEFI] Added systemd-boot menu entry: $ESP_DIR/loader/entries/tskk.conf"
    fi

    # Add UEFI NVRAM boot option if efibootmgr is available and running in UEFI mode
    if [[ -d /sys/firmware/efi ]] && command -v efibootmgr >/dev/null 2>&1; then
        PART_NUM="$(lsblk -no PARTN "$ESP_PART" | tr -d ' ')"
        if [[ -n "$PART_NUM" ]]; then
            efibootmgr -B -L "tskk" >/dev/null 2>&1 || true
            efibootmgr -c -d "$DRIVE" -p "$PART_NUM" -L "tskk" -l '\EFI\tskk\tskk.efi' >/dev/null 2>&1 && \
                echo "[UEFI] Added 'tskk' to UEFI firmware boot menu (efibootmgr)" || \
                echo "[UEFI] Note: could not update NVRAM via efibootmgr (you can still pick tskk from GRUB/systemd-boot)"
        fi
    fi
fi

# ---------------------------------------------------------
# 2. Linux Root / GRUB Boot Option Installation
# ---------------------------------------------------------
if [[ -n "$ROOT_PART" ]]; then
    echo "[OS] Found Linux root partition: $ROOT_PART"
    ROOT_DIR="$(lsblk -rno MOUNTPOINT "$ROOT_PART" | head -n1)"
    if [[ -z "$ROOT_DIR" ]]; then
        MNT_ROOT="$(mktemp -d /tmp/tskk-root.XXXXXX)"
        mount "$ROOT_PART" "$MNT_ROOT"
        ROOT_DIR="$MNT_ROOT"
        # Handle Btrfs subvolumes (e.g. PikaOS / Ubuntu @ subvolume)
        if [[ ! -d "$ROOT_DIR/etc" && -d "$ROOT_DIR/@/etc" ]]; then
            ROOT_DIR="$ROOT_DIR/@"
        elif [[ ! -d "$ROOT_DIR/etc" && -d "$ROOT_DIR/root/etc" ]]; then
            ROOT_DIR="$ROOT_DIR/root"
        fi
    fi

    mkdir -p "$ROOT_DIR/boot"
    if [[ -f "$TSKK_K" ]]; then
        cp "$TSKK_K" "$ROOT_DIR/boot/tskk.k"
    fi
    cp "$TSKK_M" "$ROOT_DIR/boot/tskk.m"
    echo "[OS] Installed $ROOT_DIR/boot/tskk.m"

    # Unpack tskkd from tskk.m and install systemd service if systemd exists
    if [[ -d "$ROOT_DIR/etc/systemd/system" ]]; then
        python3 - "$TSKK_M" "$ROOT_DIR/usr/local/bin/tskkd" << 'PYEOF' 2>/dev/null || true
import struct, sys
with open(sys.argv[1], "rb") as f:
    data = f.read()
if data[:8] == b"TSKKMGR\0":
    rb_len, kt_len = struct.unpack("<II", data[8:16])
    daemon = data[16 + rb_len : 16 + rb_len + kt_len]
    with open(sys.argv[2], "wb") as out:
        out.write(daemon)
PYEOF
        if [[ -f "$ROOT_DIR/usr/local/bin/tskkd" ]]; then
            chmod 755 "$ROOT_DIR/usr/local/bin/tskkd"
            cat > "$ROOT_DIR/etc/systemd/system/tskk.service" << 'EOF'
[Unit]
Description=tskk Performance Daemon
After=multi-user.target

[Service]
Type=simple
ExecStart=/usr/local/bin/tskkd
Restart=always

[Install]
WantedBy=multi-user.target
EOF
            mkdir -p "$ROOT_DIR/etc/systemd/system/multi-user.target.wants"
            ln -sf /etc/systemd/system/tskk.service "$ROOT_DIR/etc/systemd/system/multi-user.target.wants/tskk.service"
            echo "[OS] Installed & enabled tskk.service (tskkd)"
        fi
    fi

    if [[ -f "$SCRIPT_DIR/.tskkm-update" ]]; then
        mkdir -p "$ROOT_DIR/etc/tskk"
        cp "$SCRIPT_DIR/.tskkm-update" "$ROOT_DIR/etc/tskk/.tskkm-update"
    fi
    if [[ -f "$SCRIPT_DIR/tskkm" ]]; then
        mkdir -p "$ROOT_DIR/usr/local/bin"
        cp "$SCRIPT_DIR/tskkm" "$ROOT_DIR/usr/local/bin/tskkm"
        chmod 755 "$ROOT_DIR/usr/local/bin/tskkm"
        echo "[OS] Installed tskkm CLI to $ROOT_DIR/usr/local/bin/tskkm"
    fi

    # Add GRUB boot entry if GRUB is installed on the target OS
    if [[ -d "$ROOT_DIR/etc/grub.d" ]]; then
        ROOT_UUID="$(blkid -s UUID -o value "$ROOT_PART" || true)"
        VMLINUZ_REL="$(ls "$ROOT_DIR"/boot/vmlinuz* 2>/dev/null | head -n1 | sed "s|^$ROOT_DIR||" || true)"
        INITRD_REL="$(ls "$ROOT_DIR"/boot/initrd.img* "$ROOT_DIR"/boot/initramfs-*.img 2>/dev/null | head -n1 | sed "s|^$ROOT_DIR||" || true)"

        cat > "$ROOT_DIR/etc/grub.d/40_tskk" << EOF
#!/bin/sh
exec tail -n +3 \$0
menuentry "tskk (Performance Boot)" {
    if [ "\$grub_platform" = "efi" ]; then
        search --no-floppy --file --set=root /EFI/tskk/tskk.efi
        chainloader /EFI/tskk/tskk.efi
    else
        search --no-floppy --file --set=root /boot/tskk.k
        multiboot2 /boot/tskk.k
        module2 /boot/tskk.m
        ${VMLINUZ_REL:+module2 $VMLINUZ_REL root=UUID=$ROOT_UUID ro quiet}
        ${INITRD_REL:+module2 $INITRD_REL}
        boot
    fi
}
EOF
        chmod +x "$ROOT_DIR/etc/grub.d/40_tskk"
        echo "[OS] Added GRUB entry: $ROOT_DIR/etc/grub.d/40_tskk"

        if [[ "$ROOT_DIR" == "/" ]]; then
            if [[ -d /boot/grub ]] && command -v update-grub >/dev/null 2>&1; then
                update-grub
            elif [[ -d /boot/grub ]] && command -v grub-mkconfig >/dev/null 2>&1; then
                grub-mkconfig -o /boot/grub/grub.cfg
            elif [[ -d /boot/grub2 ]] && command -v grub2-mkconfig >/dev/null 2>&1; then
                grub2-mkconfig -o /boot/grub2/grub.cfg
            fi
        else
            echo "[OS] Note: target root is not currently booted (/); run 'update-grub' inside that OS if GRUB menu wasn't regenerated."
        fi
    fi
fi

echo ""
echo "Done! 'tskk (Performance Boot)' has been added as a boot option on $DRIVE."
