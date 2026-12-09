use core::arch::x86_64::__cpuid;
use x86_64::registers::model_specific::Msr;

const IA32_ENERGY_PERF_BIAS: u32 = 0x1B0;
const IA32_SPEC_CTRL: u32 = 0x48;
const IA32_PAT: u32 = 0x277;
const MSR_RAPL_POWER_UNIT: u32 = 0x606;
const MSR_PKG_POWER_LIMIT: u32 = 0x610;

pub unsafe fn engage_silicon_overdrive() -> u8 {
    let mut flags = 0u8;

    // 1. Lock Energy-Performance Bias to 0 (Maximum Performance)
    if (__cpuid(0x06).ecx & (1 << 3)) != 0 {
        Msr::new(IA32_ENERGY_PERF_BIAS).write(0);
        flags |= 1 << 0;
    }

    // 2. Disable Spectre/Meltdown branch prediction flushes for raw compile/game IPC
    if __cpuid(0x00).eax >= 0x07 {
        let edx = __cpuid(0x07).edx;
        if (edx & ((1 << 26) | (1 << 27) | (1 << 31))) != 0 {
            Msr::new(IA32_SPEC_CTRL).write(0);
            flags |= 1 << 1;
        }
    }

    // 3. Configure IA32_PAT entry 1 to Write-Combining (0x01) for GPU VRAM bursts
    let mut pat = Msr::new(IA32_PAT);
    let val = pat.read();
    let wc_val = (val & !0x0000_0000_0000_FF00) | 0x0000_0000_0000_0100;
    pat.write(wc_val);
    flags |= 1 << 2;

    // 4. Unlock sustained RAPL package turbo window if supported (non-locked bit 63)
    if (__cpuid(0x06).eax & (1 << 4)) != 0 {
        let unit = Msr::new(MSR_RAPL_POWER_UNIT).read();
        if unit != 0 {
            let mut pkg_lim = Msr::new(MSR_PKG_POWER_LIMIT);
            let cur = pkg_lim.read();
            if (cur & (1 << 63)) == 0 {
                // Enable PL1 & PL2 clamp overrides while keeping safe thermal limits
                pkg_lim.write(cur | (1 << 15) | (1 << 47));
                flags |= 1 << 3;
            }
        }
    }

    flags
}
