#![no_std]
#![no_main]

mod rubyc_rt;

use core::arch::asm;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::__cpuid;
use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;

type Handle = *mut c_void;
type Status = usize;

const EFI_SUCCESS: Status = 0;
const EFI_FILE_MODE_READ: u64 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid(u32, u16, u16, [u8; 8]);

const LOADED_IMAGE_GUID: Guid = Guid(0x5B1B31A1, 0x9562, 0x11D2, [0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B]);
const SIMPLE_FS_GUID: Guid = Guid(0x964E5B22, 0x6459, 0x11D2, [0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B]);
const DEVICE_PATH_GUID: Guid = Guid(0x09576E91, 0x6D3F, 0x11D2, [0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B]);

#[repr(C)]
struct TableHeader {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
}

#[repr(C)]
struct SimpleTextOutput {
    reset: *const c_void,
    output_string: extern "efiapi" fn(*mut SimpleTextOutput, *const u16) -> Status,
}

#[repr(C)]
struct SystemTable {
    hdr: TableHeader,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    con_in_handle: Handle,
    con_in: *const c_void,
    con_out_handle: Handle,
    con_out: *mut SimpleTextOutput,
    std_err_handle: Handle,
    std_err: *const c_void,
    runtime_services: *const c_void,
    boot_services: *mut BootServices,
}

#[repr(C)]
struct BootServices {
    hdr: TableHeader,
    _pad1: [*const c_void; 16],
    handle_protocol: extern "efiapi" fn(Handle, *const Guid, *mut *mut c_void) -> Status,
    _pad2: [*const c_void; 5],
    load_image: extern "efiapi" fn(u8, Handle, *const u8, *const c_void, usize, *mut Handle) -> Status,
    start_image: extern "efiapi" fn(Handle, *mut usize, *mut *mut u16) -> Status,
}

#[repr(C)]
struct LoadedImageProtocol {
    revision: u32,
    parent_handle: Handle,
    system_table: *mut SystemTable,
    device_handle: Handle,
    file_path: *const u8,
    reserved: *const c_void,
    load_options_size: u32,
    load_options: *const c_void,
}

#[repr(C)]
struct SimpleFileSystem {
    revision: u64,
    open_volume: extern "efiapi" fn(*mut SimpleFileSystem, *mut *mut FileProtocol) -> Status,
}

#[repr(C)]
struct FileProtocol {
    revision: u64,
    open: extern "efiapi" fn(*mut FileProtocol, *mut *mut FileProtocol, *const u16, u64, u64) -> Status,
    close: extern "efiapi" fn(*mut FileProtocol) -> Status,
    delete: *const c_void,
    read: extern "efiapi" fn(*mut FileProtocol, *mut usize, *mut u8) -> Status,
}

unsafe fn print_ascii(con_out: *mut SimpleTextOutput, s: &str) {
    let mut buf = [0u16; 128];
    let mut idx = 0usize;
    for b in s.bytes() {
        if b == b'\n' {
            if idx + 2 >= buf.len() {
                buf[idx] = 0;
                ((*con_out).output_string)(con_out, buf.as_ptr());
                idx = 0;
            }
            buf[idx] = b'\r' as u16;
            buf[idx + 1] = b'\n' as u16;
            idx += 2;
        } else {
            if idx + 1 >= buf.len() {
                buf[idx] = 0;
                ((*con_out).output_string)(con_out, buf.as_ptr());
                idx = 0;
            }
            buf[idx] = b as u16;
            idx += 1;
        }
    }
    if idx > 0 {
        buf[idx] = 0;
        ((*con_out).output_string)(con_out, buf.as_ptr());
    }
}

#[cfg(target_arch = "x86_64")]
unsafe fn try_safe_epb() -> bool {
    let cpuid0 = __cpuid(0x00);
    let is_intel = cpuid0.ebx == 0x756E_6547 && cpuid0.edx == 0x4965_6E69 && cpuid0.ecx == 0x6C65_746E;
    if !is_intel || cpuid0.eax < 0x06 {
        return false;
    }
    if (__cpuid(0x06).ecx & (1 << 3)) == 0 {
        return false;
    }
    // Write 0 to IA32_ENERGY_PERF_BIAS (0x1B0)
    asm!(
        "wrmsr",
        in("ecx") 0x1B0u32,
        in("eax") 0u32,
        in("edx") 0u32,
        options(nostack, preserves_flags)
    );
    true
}

#[cfg(not(target_arch = "x86_64"))]
unsafe fn try_safe_epb() -> bool {
    false
}

unsafe fn file_exists(root: *mut FileProtocol, path_utf16: &[u16]) -> bool {
    let mut file: *mut FileProtocol = ptr::null_mut();
    let st = ((*root).open)(root, &mut file, path_utf16.as_ptr(), EFI_FILE_MODE_READ, 0);
    if st == EFI_SUCCESS && !file.is_null() {
        ((*file).close)(file);
        true
    } else {
        false
    }
}

unsafe fn read_cfg_target(
    root: *mut FileProtocol,
    path_buf: &mut [u16; 128],
    opts_buf: &mut [u16; 256],
) -> Option<(usize, usize)> {
    const CFG_PATH: &[u16] = &[
        b'\\' as u16, b'E' as u16, b'F' as u16, b'I' as u16, b'\\' as u16,
        b't' as u16, b's' as u16, b'k' as u16, b'k' as u16, b'\\' as u16,
        b't' as u16, b'a' as u16, b'r' as u16, b'g' as u16, b'e' as u16, b't' as u16,
        b'.' as u16, b'c' as u16, b'f' as u16, b'g' as u16, 0,
    ];
    let mut file: *mut FileProtocol = ptr::null_mut();
    if ((*root).open)(root, &mut file, CFG_PATH.as_ptr(), EFI_FILE_MODE_READ, 0) != EFI_SUCCESS || file.is_null() {
        return None;
    }
    let mut raw = [0u8; 512];
    let mut size = raw.len();
    let st = ((*file).read)(file, &mut size, raw.as_mut_ptr());
    ((*file).close)(file);
    if st != EFI_SUCCESS || size == 0 {
        return None;
    }

    let text = core::str::from_utf8(&raw[..size]).ok()?;
    let mut lines = text.lines();
    let target_line = lines.next()?.trim();
    if target_line.is_empty() {
        return None;
    }
    let mut p_len = 0usize;
    for b in target_line.bytes() {
        if p_len + 1 < path_buf.len() {
            path_buf[p_len] = b as u16;
            p_len += 1;
        }
    }
    path_buf[p_len] = 0;
    p_len += 1;

    let mut o_len = 0usize;
    if let Some(opt_line) = lines.next() {
        let trimmed = opt_line.trim();
        if !trimmed.is_empty() {
            for b in trimmed.bytes() {
                if o_len + 1 < opts_buf.len() {
                    opts_buf[o_len] = b as u16;
                    o_len += 1;
                }
            }
            opts_buf[o_len] = 0;
            o_len += 1;
        }
    }
    Some((p_len, o_len))
}

unsafe fn append_file_device_path(
    base_dp: *const u8,
    file_utf16: &[u16],
    out_buf: &mut [u8; 1024],
) -> Option<usize> {
    // Copy base device path nodes until End-of-Hardware (Type=0x7F, SubType=0xFF)
    let mut pos = 0usize;
    if !base_dp.is_null() {
        let mut cur = base_dp;
        loop {
            let typ = *cur;
            let sub = *cur.add(1);
            let len = u16::from_le_bytes([*cur.add(2), *cur.add(3)]) as usize;
            if len < 4 || pos + len >= out_buf.len() {
                return None;
            }
            if typ == 0x7F && sub == 0xFF {
                break;
            }
            ptr::copy_nonoverlapping(cur, out_buf.as_mut_ptr().add(pos), len);
            pos += len;
            cur = cur.add(len);
        }
    }

    // Media FilePath node: Type=0x04, SubType=0x04, Length = 4 + file_utf16.len() * 2
    let path_bytes = file_utf16.len() * 2;
    let node_len = 4 + path_bytes;
    if pos + node_len + 4 > out_buf.len() {
        return None;
    }
    out_buf[pos] = 0x04;
    out_buf[pos + 1] = 0x04;
    let nl = (node_len as u16).to_le_bytes();
    out_buf[pos + 2] = nl[0];
    out_buf[pos + 3] = nl[1];
    pos += 4;
    for &ch in file_utf16 {
        let bytes = ch.to_le_bytes();
        out_buf[pos] = bytes[0];
        out_buf[pos + 1] = bytes[1];
        pos += 2;
    }

    // End Entire Device Path node
    out_buf[pos] = 0x7F;
    out_buf[pos + 1] = 0xFF;
    out_buf[pos + 2] = 4;
    out_buf[pos + 3] = 0;
    pos += 4;
    Some(pos)
}

macro_rules! utf16_cstr {
    ($s:expr) => {{
        const BYTES: &[u8] = $s.as_bytes();
        const LEN: usize = BYTES.len() + 1;
        const ARR: [u16; LEN] = {
            let mut out = [0u16; LEN];
            let mut i = 0;
            while i < BYTES.len() {
                out[i] = BYTES[i] as u16;
                i += 1;
            }
            out
        };
        &ARR
    }};
}

#[no_mangle]
pub extern "efiapi" fn efi_main(image_handle: Handle, system_table: *mut SystemTable) -> Status {
    unsafe {
        let con_out = (*system_table).con_out;
        let bs = (*system_table).boot_services;

        print_ascii(con_out, "tskk (UEFI): booted\n");

        let (profile, epb, _pcie) = rubyc_rt::eval_rubyc_policy();
        if profile >= 1 {
            print_ascii(con_out, "rubyc: active_profile = PERFORMANCE\n");
        }
        if epb == 1 && try_safe_epb() {
            print_ascii(con_out, "tskk.efi: IA32_ENERGY_PERF_BIAS=0 applied\n");
        }

        let mut loaded_ptr: *mut c_void = ptr::null_mut();
        if ((*bs).handle_protocol)(image_handle, &LOADED_IMAGE_GUID, &mut loaded_ptr) != EFI_SUCCESS {
            print_ascii(con_out, "tskk.efi: LoadedImageProtocol unavailable\n");
            return 1;
        }
        let loaded = &*(loaded_ptr as *const LoadedImageProtocol);
        let dev_handle = loaded.device_handle;

        let mut fs_ptr: *mut c_void = ptr::null_mut();
        if ((*bs).handle_protocol)(dev_handle, &SIMPLE_FS_GUID, &mut fs_ptr) != EFI_SUCCESS {
            print_ascii(con_out, "tskk.efi: SimpleFileSystem unavailable\n");
            return 1;
        }
        let fs = &mut *(fs_ptr as *mut SimpleFileSystem);
        let mut root: *mut FileProtocol = ptr::null_mut();
        if (fs.open_volume)(fs, &mut root) != EFI_SUCCESS || root.is_null() {
            print_ascii(con_out, "tskk.efi: failed to open ESP volume\n");
            return 1;
        }

        let mut cfg_path = [0u16; 128];
        let mut cfg_opts = [0u16; 256];
        let mut chosen_path: &[u16] = &[];
        let mut chosen_opts: &[u16] = &[];

        if let Some((plen, olen)) = read_cfg_target(root, &mut cfg_path, &mut cfg_opts) {
            if file_exists(root, &cfg_path[..plen]) {
                chosen_path = &cfg_path[..plen];
                if olen > 0 {
                    chosen_opts = &cfg_opts[..olen];
                }
            }
        }

        if chosen_path.is_empty() {
            #[cfg(target_arch = "x86_64")]
            let candidates: &[&[u16]] = &[
                utf16_cstr!("\\EFI\\systemd\\systemd-bootx64.efi"),
                utf16_cstr!("\\EFI\\pika\\grubx64.efi"),
                utf16_cstr!("\\EFI\\kali\\grubx64.efi"),
                utf16_cstr!("\\EFI\\ubuntu\\grubx64.efi"),
                utf16_cstr!("\\EFI\\debian\\grubx64.efi"),
                utf16_cstr!("\\EFI\\fedora\\grubx64.efi"),
                utf16_cstr!("\\EFI\\arch\\grubx64.efi"),
                utf16_cstr!("\\EFI\\refind\\refind_x64.efi"),
                utf16_cstr!("\\EFI\\Microsoft\\Boot\\bootmgfw.efi"),
            ];
            #[cfg(target_arch = "aarch64")]
            let candidates: &[&[u16]] = &[
                utf16_cstr!("\\EFI\\systemd\\systemd-bootaa64.efi"),
                utf16_cstr!("\\EFI\\pika\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\kali\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\ubuntu\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\debian\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\fedora\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\arch\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\refind\\refind_aa64.efi"),
                utf16_cstr!("\\EFI\\Microsoft\\Boot\\bootmgfw.efi"),
            ];
            for cand in candidates {
                if file_exists(root, cand) {
                    chosen_path = cand;
                    break;
                }
            }
        }

        ((*root).close)(root);

        if chosen_path.is_empty() {
            print_ascii(con_out, "tskk.efi: no OS bootloader found on ESP (create \\EFI\\tskk\\target.cfg)\n");
            return 1;
        }

        let mut base_dp: *mut c_void = ptr::null_mut();
        ((*bs).handle_protocol)(dev_handle, &DEVICE_PATH_GUID, &mut base_dp);

        let mut dp_buf = [0u8; 1024];
        if append_file_device_path(base_dp as *const u8, chosen_path, &mut dp_buf).is_none() {
            print_ascii(con_out, "tskk.efi: failed to build device path\n");
            return 1;
        }

        let mut child_handle: Handle = ptr::null_mut();
        let st = ((*bs).load_image)(0, image_handle, dp_buf.as_ptr(), ptr::null(), 0, &mut child_handle);
        if st != EFI_SUCCESS || child_handle.is_null() {
            print_ascii(con_out, "tskk.efi: LoadImage failed\n");
            return st;
        }

        if !chosen_opts.is_empty() {
            let mut child_loaded: *mut c_void = ptr::null_mut();
            if ((*bs).handle_protocol)(child_handle, &LOADED_IMAGE_GUID, &mut child_loaded) == EFI_SUCCESS {
                let cl = &mut *(child_loaded as *mut LoadedImageProtocol);
                cl.load_options = chosen_opts.as_ptr() as *const c_void;
                cl.load_options_size = (chosen_opts.len() * 2) as u32;
            }
        }

        print_ascii(con_out, "tskk.efi: chainloading OS...\n");
        ((*bs).start_image)(child_handle, ptr::null_mut(), ptr::null_mut())
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        #[cfg(target_arch = "x86_64")]
        unsafe { asm!("hlt", options(nomem, nostack)) };
        #[cfg(target_arch = "aarch64")]
        unsafe { asm!("wfi", options(nomem, nostack)) };
    }
}
