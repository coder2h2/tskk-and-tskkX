#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

mod extreme;
mod gpu;
mod linux_boot;
mod manager;
mod rubyc_rt;

use core::arch::global_asm;
use core::panic::PanicInfo;
use core::slice;
use linux_boot::PhysRange;

global_asm!(include_str!("../../policy/policy_kernel.s"));
global_asm!(include_str!("boot.s"));

extern "C" {
    static _kernel_end: u8;
}

static mut USE_VGA_TEXT: bool = true;
static mut VGA_POS: usize = 160;

#[no_mangle]
pub extern "C" fn kernel_main(multiboot_info_addr: usize) -> ! {
    unsafe { extreme::install_safe_idt() };

    let boot_info = unsafe {
        multiboot2::BootInformation::load(multiboot_info_addr as *const _)
            .expect("mb2 failed")
    };

    if let Some(Ok(fb)) = boot_info.framebuffer_tag() {
        if !matches!(fb.buffer_type(), Ok(multiboot2::FramebufferType::Text)) {
            unsafe { USE_VGA_TEXT = false };
        }
    }

    log_both("\ntskkX (EXTREME BIOS): booted\n");

    let mut modules = boot_info.module_tags();
    let mut mode_id: u8 = 1;

    let mut reserved = [PhysRange { start: 0, end: 0 }; 15];
    let mut res_count = 0usize;
    let k_end = unsafe { &_kernel_end as *const u8 as u64 };
    reserved[res_count] = PhysRange {
        start: 0x10_0000,
        end: k_end,
    };
    res_count += 1;
    reserved[res_count] = PhysRange {
        start: multiboot_info_addr as u64,
        end: multiboot_info_addr as u64 + boot_info.total_size() as u64,
    };
    res_count += 1;

    for m in boot_info.module_tags() {
        if res_count < reserved.len() {
            reserved[res_count] = PhysRange {
                start: m.start_address() as u64,
                end: m.end_address() as u64,
            };
            res_count += 1;
        }
    }

    if let Some(first_mod) = modules.next() {
        let len = (first_mod.end_address() - first_mod.start_address()) as usize;
        let data = unsafe { slice::from_raw_parts(first_mod.start_address() as *const u8, len) };

        let (vmlinuz_mod, initrd_mod) = if manager::verify_tskk_m(data) {
            log_both("tskkX.m: verified in RAM\n");
            (modules.next(), modules.next())
        } else {
            (Some(first_mod), modules.next())
        };

        let (profile, msr, _ramdisk_gb, _hugepages_gb, gpu_boost) =
            unsafe { rubyc_rt::eval_rubyc_policy() };

        if profile == 1 || profile == 2 {
            mode_id = 2;
            log_both("rubyc: active_profile = EXTREME (GAMING + CODING)\n");
        }

        if msr == 1 {
            let flags = unsafe { extreme::engage_silicon_overdrive() };
            if (flags & 1) != 0 {
                log_both("tskkX.k: EPB=0 max turbo bias locked\n");
            }
            if (flags & 2) != 0 {
                log_both("tskkX.k: SPEC_CTRL=0 branch predictor overdrive\n");
            }
            if (flags & 4) != 0 {
                log_both("tskkX.k: PAT Write-Combining enabled\n");
            }
            if (flags & 8) != 0 {
                log_both("tskkX.k: RAPL PL1/PL2 turbo clamp unlocked\n");
            }
        }

        if gpu_boost == 1 {
            let gpus = unsafe { gpu::boost_pcie_gpu() };
            if gpus > 0 {
                log_both("tskkX.k: PCIe GPU Bus Master + 4KB MaxReadReq tuned\n");
            }
        }

        if let (Some(vmlinuz_mod), initrd_opt) = (vmlinuz_mod, initrd_mod) {
            log_both("tskkX.k: chain-booting Linux (EXTREME)...\n");
            let bzimage = unsafe {
                slice::from_raw_parts(
                    vmlinuz_mod.start_address() as *const u8,
                    (vmlinuz_mod.end_address() - vmlinuz_mod.start_address()) as usize,
                )
            };
            let (initrd_addr, initrd_size) = match initrd_opt {
                Some(im) => (im.start_address() as u64, (im.end_address() - im.start_address()) as u64),
                None => (0, 0),
            };
            let cmdline = vmlinuz_mod.cmdline().unwrap_or("quiet");

            let rsdp_addr = 0u64;

            if let Some(mem_map) = boot_info.memory_map_tag() {
                unsafe {
                    linux_boot::jump_to_linux(
                        bzimage,
                        initrd_addr,
                        initrd_size,
                        cmdline,
                        mode_id,
                        rsdp_addr,
                        mem_map.memory_areas(),
                        &reserved[..res_count],
                    );
                }
            }
        }
    }

    log_both("tskkX.k: no Linux kernel module found, halting\n");
    loop {
        x86_64::instructions::hlt();
    }
}

fn log_both(s: &str) {
    use x86_64::instructions::port::Port;
    let mut data_port = Port::<u8>::new(0x3F8);
    let mut lsr_port = Port::<u8>::new(0x3FD);
    let vga = 0xB8000 as *mut u8;
    for b in s.bytes() {
        unsafe {
            for _ in 0..4096 {
                if (lsr_port.read() & 0x20) != 0 {
                    break;
                }
            }
            data_port.write(b);
            if USE_VGA_TEXT {
                if b == b'\n' {
                    VGA_POS = ((VGA_POS / 160) + 1) * 160;
                } else {
                    if VGA_POS >= 80 * 25 * 2 {
                        VGA_POS = 160;
                    }
                    *vga.add(VGA_POS) = b;
                    *vga.add(VGA_POS + 1) = 0x0C;
                    VGA_POS += 2;
                }
            }
        }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    log_both("tskkX.k: panic\n");
    loop {
        x86_64::instructions::hlt();
    }
}
