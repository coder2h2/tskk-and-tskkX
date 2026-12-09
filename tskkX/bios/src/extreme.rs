use core::arch::x86_64::__cpuid;
use x86_64::registers::model_specific::Msr;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame};

const IA32_ENERGY_PERF_BIAS: u32 = 0x1B0;
const IA32_SPEC_CTRL: u32 = 0x48;
const IA32_PAT: u32 = 0x277;
const MSR_RAPL_POWER_UNIT: u32 = 0x606;
const MSR_PKG_POWER_LIMIT: u32 = 0x610;

static mut IDT: InterruptDescriptorTable = InterruptDescriptorTable::new();
static mut GP_FAULTED: bool = false;

extern "x86-interrupt" fn gp_handler(mut stack_frame: InterruptStackFrame, _error_code: u64) {
    unsafe {
        GP_FAULTED = true;
        let rip = stack_frame.instruction_pointer.as_u64();
        let bytes = core::slice::from_raw_parts(rip as *const u8, 2);
        let skip = if bytes[0] == 0x0F && (bytes[1] == 0x30 || bytes[1] == 0x32) {
            2
        } else {
            1
        };
        stack_frame.as_mut().update(|frame| {
            frame.instruction_pointer = x86_64::VirtAddr::new(rip + skip);
        });
    }
}

pub unsafe fn install_safe_idt() {
    let idt = &mut *core::ptr::addr_of_mut!(IDT);
    idt.general_protection_fault.set_handler_fn(gp_handler);
    idt.load();
}

unsafe fn is_intel() -> bool {
    let res = __cpuid(0x00);
    res.ebx == 0x756E_6547 && res.edx == 0x4965_6E69 && res.ecx == 0x6C65_746E
}

unsafe fn safe_wrmsr(msr: u32, val: u64) -> bool {
    GP_FAULTED = false;
    Msr::new(msr).write(val);
    !GP_FAULTED
}

unsafe fn safe_rdmsr(msr: u32) -> Option<u64> {
    GP_FAULTED = false;
    let val = Msr::new(msr).read();
    if GP_FAULTED {
        None
    } else {
        Some(val)
    }
}

pub unsafe fn engage_silicon_overdrive() -> u8 {
    let mut flags = 0u8;
    let max_leaf = __cpuid(0x00).eax;
    let intel = is_intel();

    // 1. Lock Energy-Performance Bias to 0 (Maximum Performance)
    if intel && max_leaf >= 0x06 && (__cpuid(0x06).ecx & (1 << 3)) != 0 {
        if safe_wrmsr(IA32_ENERGY_PERF_BIAS, 0) {
            flags |= 1 << 0;
        }
    }

    // 2. Disable Spectre/Meltdown branch prediction flushes for raw compile/game IPC
    if max_leaf >= 0x07 {
        let edx = __cpuid(0x07).edx;
        if (edx & ((1 << 26) | (1 << 27) | (1 << 31))) != 0 {
            if safe_wrmsr(IA32_SPEC_CTRL, 0) {
                flags |= 1 << 1;
            }
        }
    }

    // 3. Configure IA32_PAT entry 1 to Write-Combining (0x01)
    if let Some(val) = safe_rdmsr(IA32_PAT) {
        let wc_val = (val & !0x0000_0000_0000_FF00) | 0x0000_0000_0000_0100;
        if safe_wrmsr(IA32_PAT, wc_val) {
            flags |= 1 << 2;
        }
    }

    // 4. Unlock sustained RAPL package turbo window on Intel if supported & unlocked
    if intel && max_leaf >= 0x06 && (__cpuid(0x06).eax & (1 << 4)) != 0 {
        if let Some(unit) = safe_rdmsr(MSR_RAPL_POWER_UNIT) {
            if unit != 0 {
                if let Some(cur) = safe_rdmsr(MSR_PKG_POWER_LIMIT) {
                    if (cur & (1 << 63)) == 0 {
                        if safe_wrmsr(MSR_PKG_POWER_LIMIT, cur | (1 << 15) | (1 << 47)) {
                            flags |= 1 << 3;
                        }
                    }
                }
            }
        }
    }

    flags
}
