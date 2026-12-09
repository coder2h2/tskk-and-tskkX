#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

if [[ ! -f dist/tskkX.k || ! -f dist/tskkX.efi || ! -f dist/tskkX.m ]]; then
    ./build.sh
fi

OUT="dist/tskkX-install.sh"
TMP_TAR="/tmp/tskkx-bundle.tar.gz"
tar -czf "$TMP_TAR" -C . dist/tskkX.k dist/tskkX.m dist/tskkX.efi install.sh .tskkm-update -C .. tskkm

cat > "$OUT" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
if [[ $EUID -ne 0 ]]; then
    echo "Please run as root: sudo bash $0"
    exit 1
fi
TMP_DIR="$(mktemp -d /tmp/tskkx-pkg.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT
ARCHIVE_LINE="$(awk '/^__ARCHIVE_BELOW__$/ {print NR + 1; exit 0}' "$0")"
tail -n +"$ARCHIVE_LINE" "$0" | base64 -d | tar -xz -C "$TMP_DIR"
bash "$TMP_DIR/install.sh"
exit 0
__ARCHIVE_BELOW__
EOF

base64 "$TMP_TAR" >> "$OUT"
rm -f "$TMP_TAR"
chmod +x "$OUT"
ls -lh "$OUT"
