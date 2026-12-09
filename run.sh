#!/usr/bin/env bash
qemu-system-x86_64 \
  -enable-kvm \
  -cpu host \
  -m 4G \
  -smp 4 \
  -drive file=/home/gideon/tskk/kali-linux-2026.3-qemu-amd64.qcow2,format=qcow2 \
  -nic user,hostfwd=tcp::2222-:22 \
  -serial tcp:127.0.0.1:4444,server
