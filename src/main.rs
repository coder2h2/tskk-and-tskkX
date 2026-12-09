#![no_std]
#![no_main]

mod cpu;
mod extreme;
mod gpu;
mod linux_boot;
mod manager;
mod rubyc_rt;

use core::arch::global_asm;
use core::panic::PanicInfo;
use core::slice;

global_asm!(include_str!("../manager/policy_kernel.s"));
global_asm!(include_str!("boot.s"));

#[no_mangle]
pub extern "C" fn kernel_main(multiboot_info_addr: usize) -> ! {
    log_both("\ntskkX.k (EXTREME): booted\n");

    let boot_info = unsafe {
        multiboot2::BootInformation::load(multiboot_info_addr as *const _)
            .expect("mb2 failed")
    };

    let mut modules = boot_info.module_tags();
    let mut mode_id: u8 = 1;

    if let Some(tskk_m) = modules.next() {
        let len = (tskk_m.end_address() - tskk_m.start_address()) as usize;
        let data = unsafe { slice::from_raw_parts(tskk_m.start_address() as *const u8, len) };

        if manager::verify_tskk_m(data) {
            log_both("tskkX.m: verified in RAM\n");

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
                    log_both("tskkX.k: PAT VRAM Write-Combining enabled\n");
                }
            }

            if gpu_boost == 1 {
                let gpus = unsafe { gpu::boost_pcie_gpu() };
                if gpus > 0 {
                    log_both("tskkX.k: PCIe GPU Bus Master + 4KB MaxReadReq tuned\n");
                }
            }
        }
    }

    if let (Some(vmlinuz_mod), Some(initrd_mod)) = (modules.next(), modules.next()) {
        log_both("tskkX.k: chain-booting Kali desktop (nohz_full + THP + mitigations=off)...\n");
        let bzimage = unsafe {
            slice::from_raw_parts(
                vmlinuz_mod.start_address() as *const u8,
                (vmlinuz_mod.end_address() - vmlinuz_mod.start_address()) as usize,
            )
        };
        let initrd_addr = initrd_mod.start_address();
        let initrd_size = initrd_mod.end_address() - initrd_mod.start_address();
        let cmdline = vmlinuz_mod.cmdline().unwrap_or("root=/dev/vda1 ro quiet");

        if let Some(mem_map) = boot_info.memory_map_tag() {
            unsafe {
                linux_boot::jump_to_linux(
                    bzimage,
                    initrd_addr,
                    initrd_size,
                    cmdline,
                    mode_id,
                    mem_map.memory_areas(),
                );
            }
        }
    }

    loop {
        x86_64::instructions::hlt();
    }
}

static mut VGA_POS: usize = 160;

fn log_both(s: &str) {
    use x86_64::instructions::port::Port;
    let mut port = Port::<u8>::new(0x3F8);
    let vga = 0xB8000 as *mut u8;
    for b in s.bytes() {
        unsafe {
            port.write(b);
            if b == b'\n' {
                VGA_POS = ((VGA_POS / 160) + 1) * 160;
            } else {
                *vga.add(VGA_POS) = b;
                *vga.add(VGA_POS + 1) = 0x0C;
                VGA_POS += 2;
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
