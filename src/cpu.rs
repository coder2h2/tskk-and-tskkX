use core::arch::x86_64::__cpuid;
use x86_64::registers::model_specific::Msr;

const IA32_ENERGY_PERF_BIAS: u32 = 0x1B0;

pub unsafe fn supports_epb() -> bool {
    let res = __cpuid(0x06);
    (res.ecx & (1 << 3)) != 0
}

pub unsafe fn engage_max_throughput() {
    Msr::new(IA32_ENERGY_PERF_BIAS).write(0);
}
