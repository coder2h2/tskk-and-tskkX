use core::arch::x86_64::__cpuid;
use x86_64::registers::model_specific::Msr;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame};

const IA32_ENERGY_PERF_BIAS: u32 = 0x1B0;

static mut IDT: InterruptDescriptorTable = InterruptDescriptorTable::new();
static mut GP_FAULTED: bool = false;

extern "x86-interrupt" fn gp_handler(mut stack_frame: InterruptStackFrame, _error_code: u64) {
    unsafe {
        GP_FAULTED = true;
        // Skip the 2-byte faulting wrmsr/rdmsr instruction (0F 30 / 0F 32)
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

pub unsafe fn is_intel() -> bool {
    let res = __cpuid(0x00);
    res.ebx == 0x756E_6547 && res.edx == 0x4965_6E69 && res.ecx == 0x6C65_746E
}

pub unsafe fn supports_epb() -> bool {
    let max_leaf = __cpuid(0x00).eax;
    if max_leaf < 0x06 {
        return false;
    }
    (__cpuid(0x06).ecx & (1 << 3)) != 0
}

pub unsafe fn engage_safe_epb() -> bool {
    if !is_intel() || !supports_epb() {
        return false;
    }
    GP_FAULTED = false;
    Msr::new(IA32_ENERGY_PERF_BIAS).write(0);
    !GP_FAULTED
}
