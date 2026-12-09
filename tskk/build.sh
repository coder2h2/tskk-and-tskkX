#!/usr/bin/env bash
set -euo pipefail
unset CARGO_TARGET_DIR
cd "$(dirname "$0")"
mkdir -p dist

# 1. Compile Ruby policy via rubyc
rubyc policy/policy.rb -o policy/policy.rubyc
rubyc policy/policy.rb --emit-asm -o policy/policy_kernel.s
sed -i 's/\.globl main/.globl rubyc_main/; s/^main:/rubyc_main:/; s/@PLT//g; s/\.intel_syntax noprefix//g; s/\.section \.note\.GNU-stack.*//g' policy/policy_kernel.s

# 2. Build BIOS Multiboot2 kernel (tskk.k)
(cd bios && cargo +nightly build --release --offline)
cp bios/target/x86_64-unknown-none/release/tskk dist/tskk.k

# 3. Build UEFI universal chainloader (tskk.efi)
(cd uefi && cargo build --release --offline)
cp uefi/target/x86_64-unknown-uefi/release/tskk-uefi.efi dist/tskk.efi

# 4. Build static Linux daemon and pack it into tskk.m
(cd daemon && cargo build --release --target x86_64-unknown-linux-musl --offline)
rustc daemon/pack.rs -o /tmp/tskk_pack && /tmp/tskk_pack && rm /tmp/tskk_pack
rm -f dist/tskkd

ls -lh dist/
