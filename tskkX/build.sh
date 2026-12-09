#!/usr/bin/env bash
set -euo pipefail
unset CARGO_TARGET_DIR
cd "$(dirname "$0")"
mkdir -p dist

# 1. Compile Ruby policy via rubyc
rubyc policy/policy.rb -o policy/policy.rubyc
rubyc policy/policy.rb --emit-asm -o policy/policy_kernel.s
sed -i 's/\.globl main/.globl rubyc_main/; s/^main:/rubyc_main:/; s/@PLT//g; s/\.intel_syntax noprefix//g; s/\.section \.note\.GNU-stack.*//g' policy/policy_kernel.s

# 2. Build BIOS Multiboot2 kernel (tskkX.k)
(cd bios && cargo +nightly build --release --offline)
cp bios/target/x86_64-unknown-none/release/tskkX dist/tskkX.k

# 3. Build UEFI universal chainloader (tskkX.efi)
(cd uefi && cargo build --release --offline)
cp uefi/target/x86_64-unknown-uefi/release/tskkX-uefi.efi dist/tskkX.efi

# 4. Build static Linux daemon (tskkXd) and pack into tskkX.m
(cd daemon && cargo build --release --target x86_64-unknown-linux-musl --offline)
rustc daemon/pack.rs -o /tmp/tskkx_pack && /tmp/tskkx_pack && rm /tmp/tskkx_pack

ls -lh dist/
