use core::arch::asm;
use core::ptr;
use core::slice;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct E820Entry {
    pub addr: u64,
    pub size: u64,
    pub entry_type: u32,
}

#[repr(C, align(4096))]
struct AlignedPage([u8; 4096]);

static mut BOOT_PARAMS_PAGE: AlignedPage = AlignedPage([0; 4096]);
static mut CMDLINE_BUF: [u8; 768] = [0; 768];

pub unsafe fn jump_to_linux(
    bzimage: &[u8],
    initrd_addr: u32,
    initrd_size: u32,
    dynamic_cmdline: &str,
    mode_id: u8,
    mem_areas: &[multiboot2::MemoryArea],
) -> ! {
    let bp = BOOT_PARAMS_PAGE.0.as_mut_ptr();
    ptr::write_bytes(bp, 0, 4096);

    let mut pos = 0;
    for b in dynamic_cmdline.bytes() {
        if pos < 400 {
            CMDLINE_BUF[pos] = b;
            pos += 1;
        }
    }

    let extra: &[u8] = if mode_id == 2 {
        b" nokaslr mitigations=off transparent_hugepage=always nohz_full=1-15 rcu_nocbs=1-15 earlyprintk=serial,ttyS0,115200 console=ttyS0,115200 console=tty0 tskk.active=2\0"
    } else {
        b" nokaslr earlyprintk=serial,ttyS0,115200 console=ttyS0,115200 console=tty0 tskk.active=1\0"
    };

    for b in extra {
        if pos < 767 {
            CMDLINE_BUF[pos] = *b;
            pos += 1;
        }
    }

    let mut setup_sects = *bzimage.as_ptr().add(0x1F1) as usize;
    if setup_sects == 0 {
        setup_sects = 4;
    }
    let payload_offset = (setup_sects + 1) * 512;
    let hdr_len = (payload_offset - 0x1F1).min(0x100);
    ptr::copy(bzimage.as_ptr().add(0x1F1), bp.add(0x1F1), hdr_len);

    // Save initrd safely to 256MB first
    let safe_initrd_addr = 0x1000_0000usize;
    let initrd_slice = slice::from_raw_parts(initrd_addr as *const u8, initrd_size as usize);
    ptr::copy(
        initrd_slice.as_ptr(),
        safe_initrd_addr as *mut u8,
        initrd_slice.len(),
    );

    // Place protected-mode Linux kernel at 64MB
    let protected_mode_kernel = &bzimage[payload_offset..];
    let target_addr = 0x0400_0000usize;
    ptr::copy(
        protected_mode_kernel.as_ptr(),
        target_addr as *mut u8,
        protected_mode_kernel.len(),
    );

    *bp.add(0x210) = 0xFF;
    let loadflags = *bp.add(0x211);
    *bp.add(0x211) = loadflags | 0x01 | 0x80;
    *(bp.add(0x214) as *mut u32) = target_addr as u32;
    *(bp.add(0x1FA) as *mut u16) = 0xFFFF;
    *(bp.add(0x224) as *mut u16) = 0xFE00;
    *(bp.add(0x218) as *mut u32) = safe_initrd_addr as u32;
    *(bp.add(0x21C) as *mut u32) = initrd_size;
    *(bp.add(0x228) as *mut u32) = CMDLINE_BUF.as_ptr() as u32;

    let e820_ptr = bp.add(0x2D0) as *mut E820Entry;
    let mut count = 0usize;
    for area in mem_areas.iter().take(128) {
        *e820_ptr.add(count) = E820Entry {
            addr: area.start_address(),
            size: area.size(),
            entry_type: match area.typ().into() {
                multiboot2::MemoryAreaType::Available => 1,
                multiboot2::MemoryAreaType::AcpiAvailable => 3,
                multiboot2::MemoryAreaType::ReservedHibernate => 4,
                _ => 2,
            },
        };
        count += 1;
    }
    *bp.add(0x1E8) = count as u8;

    let entry_64 = target_addr + 0x200;
    let bp_addr = bp as usize;

    asm!(
        "cli",
        "push 0",
        "popfq",
        "xor rbp, rbp",
        "xor rdi, rdi",
        "xor rdx, rdx",
        "xor rcx, rcx",
        "push 0x10",
        "push {entry}",
        "retfq",
        entry = in(reg) entry_64,
        in("rsi") bp_addr,
        options(noreturn)
    );
}
