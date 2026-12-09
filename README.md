# tskk & tskkX

Pre-boot hardware tuning chainloader (**BIOS Multiboot2** + **UEFI**) and static Linux performance daemon for **x86_64** and **ARM64**.

---

## Versions

### `tskk` (Base — Safe Performance)
* **Pre-boot (`tskk.efi` / `tskk.k`):** Evaluates the `rubyc`-compiled policy and sets `IA32_ENERGY_PERF_BIAS=0` on supported Intel CPUs, keeping all security mitigations enabled.
* **Runtime (`tskkd` via `tskk.service`):**
  * Forces CPU `scaling_governor` to `performance`
  * Sets `vm.swappiness=10`, `net.core.default_qdisc=fq`, and `net.ipv4.tcp_congestion_control=bbr`
  * Auto-detects CPU core count and pins detected games/compilers off Core 0 (`taskset`) with `renice -5`

### `tskkX` (Extreme — Gaming & Compiling)
* **Pre-boot (`tskkX.efi` / `tskkX.k`):**
  * CPU overdrive: `IA32_ENERGY_PERF_BIAS=0`, `IA32_SPEC_CTRL=0`, `IA32_PAT` Write-Combining, and RAPL PL1/PL2 clamp unlock (when unlocked by firmware)
  * GPU PCIe tuning: Bus Master + Memory Write & Invalidate, `MaxReadReq=4096B`, Relaxed Ordering, No Snoop, and ASPM L0s/L1 disabled
  * BIOS Linux boot flags: `nokaslr mitigations=off transparent_hugepage=always`
* **Runtime (`tskkXd` via `tskkX.service`):**
  * GPU tuning: AMD DPM `high` + 3D Full Screen profile, Intel iGPU/Arc min→max clock lock, Nvidia persistence mode (`nvidia-smi -pm 1`)
  * Shader & Proton env vars in `/etc/environment.d/90-tskkX.conf` (`RADV_PERFTEST=gpl`, `__GL_THREADED_OPTIMIZATIONS=1`, `DXVK_ASYNC=1`, `WINE_FSR=1`, `MESA_SHADER_CACHE_MAX_SIZE=4G`)
  * Storage & VM: NVMe scheduler `none` (SATA `mq-deadline`), `transparent_hugepage=always`, `vm.compaction_proactiveness=0`, `kernel.nmi_watchdog=0`, `2G tmpfs` at `/tmp/tskkX-build` (on ≥ 6 GB RAM)
  * Process boosting: pins detected games/compilers off Core 0 with `renice -15` and `ionice -c 1 -n 0`

---

## Install

Download the installer for your architecture from **Releases** (or **Actions** artifacts) and run it as root:

### x86_64
```bash
# Base tskk
sudo bash tskk-install-x86_64.sh

# Extreme tskkX
sudo bash tskkX-install-x86_64.sh
```

### ARM64
```bash
# Base tskk
sudo bash tskk-install-arm64.sh

# Extreme tskkX
sudo bash tskkX-install-arm64.sh
```

The installer will ask you to **select your drive**, then automatically:
1. Install `tskk.efi` / `tskkX.efi` to your EFI System Partition and configure `target.cfg` (auto-detecting `systemd-boot`, `rEFInd`, `GRUB`, or Windows).
2. Add a boot option (`systemd-boot` entry, UEFI NVRAM via `efibootmgr`, and/or GRUB `40_tskk` / `40_tskkX`).
3. Install `tskkd` / `tskkXd`, enable `tskk.service` / `tskkX.service`, and install the **`tskkm`** CLI to `/usr/local/bin/tskkm`.

---

## Updating with `tskkm`

After installing, run `tskkm` anytime to check for new commits/versions via `.tskkm-update` and update your installed version:
```bash
tskkm
```

---

## Verify

```bash
systemctl status tskkX.service        # or tskk.service
cat /run/tskkX-status                 # or /run/tskk-status
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor
```

---

## Uninstall

```bash
sudo systemctl disable --now tskk.service tskkX.service 2>/dev/null || true
sudo rm -f /etc/systemd/system/tskk.service /etc/systemd/system/tskkX.service
sudo rm -f /usr/local/bin/tskkd /usr/local/bin/tskkXd /usr/local/bin/tskkm
sudo systemctl daemon-reload
sudo rm -rf /boot/tskk.k /boot/tskk.m /boot/tskkX.k /boot/tskkX.m /boot/efi/EFI/tskk /boot/efi/EFI/tskkX /etc/tskk /etc/tskkX /etc/grub.d/40_tskk /etc/grub.d/40_tskkX
```
To remove the UEFI boot menu entry, check `efibootmgr` and run `sudo efibootmgr -b XXXX -B`.
