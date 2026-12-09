#!/usr/bin/env bash
set -e

# 1. Compile policy.rb -> native ELF64 binary for /tskk.m
rubyc manager/policy.rb -o manager/policy.rubyc

# 2. Emit x86-64 assembly for /boot/tskk.k (renaming `main` and stripping @PLT for static kernel)
rubyc manager/policy.rb --emit-asm -o manager/policy_kernel.s
sed -i 's/\.globl main/.globl rubyc_main/; s/^main:/rubyc_main:/; s/@PLT//g; s/\.intel_syntax noprefix//g; s/\.section \.note\.GNU-stack.*//g' manager/policy_kernel.s

# 3. Compile Kotlin manager daemon if kotlinc is available
if command -v kotlinc >/dev/null; then
    kotlinc manager/daemon.kt -include-runtime -d manager/daemon.jar
fi

# 4. Build pure-Rust tskk.k and pack tskk.m
cargo +nightly build --release
cp target/x86_64-unknown-none/release/tskk tskk.k
rustc manager/pack.rs -o /tmp/tskk_pack && /tmp/tskk_pack && rm /tmp/tskk_pack
