#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
    echo "Please run as root: sudo bash $0"
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)"
DEST="/usr/local/bin/tskkm"
RAW_URL="https://raw.githubusercontent.com/coder2h2/tskk-and-tskkX/main/tskkm"

mkdir -p /usr/local/bin

if [[ -n "$SCRIPT_DIR" && -f "$SCRIPT_DIR/tskkm" ]]; then
    cp "$SCRIPT_DIR/tskkm" "$DEST"
elif command -v curl >/dev/null 2>&1; then
    curl -fsSL "$RAW_URL" -o "$DEST"
elif command -v wget >/dev/null 2>&1; then
    wget -qO "$DEST" "$RAW_URL"
else
    echo "Error: tskkm not found locally and neither curl nor wget is installed."
    exit 1
fi

chmod 755 "$DEST"
echo "Installed tskkm to $DEST"
echo "Run 'tskkm' anytime to check for and install updates."
