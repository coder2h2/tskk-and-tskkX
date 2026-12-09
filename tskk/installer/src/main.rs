use std::arch::asm;
use std::ffi::CString;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;

const SYS_SYNC: usize = 162;
const SYS_MOUNT: usize = 165;
const SYS_UMOUNT2: usize = 166;
const SYS_REBOOT: usize = 169;
const SYS_INIT_MODULE: usize = 175;

unsafe fn syscall3(num: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        in("rax") num,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rcx") _,
        lateout("r11") _,
        lateout("rax") ret,
    );
    ret
}

unsafe fn sys_mount(src: &str, target: &str, fstype: &str) -> isize {
    let c_src = CString::new(src).unwrap();
    let c_tgt = CString::new(target).unwrap();
    let c_fs = CString::new(fstype).unwrap();
    let ret: isize;
    asm!(
        "syscall",
        in("rax") SYS_MOUNT,
        in("rdi") c_src.as_ptr() as usize,
        in("rsi") c_tgt.as_ptr() as usize,
        in("rdx") c_fs.as_ptr() as usize,
        in("r10") 0usize,
        in("r8") 0usize,
        lateout("rcx") _,
        lateout("r11") _,
        lateout("rax") ret,
    );
    ret
}

unsafe fn sys_umount(target: &str) {
    let c_tgt = CString::new(target).unwrap();
    let _ = syscall3(SYS_UMOUNT2, c_tgt.as_ptr() as usize, 0, 0);
}

unsafe fn sys_sync() {
    let _ = syscall3(SYS_SYNC, 0, 0, 0);
}

unsafe fn sys_reboot() -> ! {
    let _ = syscall3(SYS_REBOOT, 0xfee1_dead, 672_274_793, 0x0123_4567);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn load_kernel_modules() {
    let order = [
        "nvme-auth.ko",
        "nvme-keyring.ko",
        "nvme-core.ko",
        "nvme.ko",
        "fat.ko",
        "vfat.ko",
        "nls_cp437.ko",
        "nls_ascii.ko",
        "virtio_blk.ko",
    ];
    let empty = CString::new("").unwrap();
    for name in order {
        let path = format!("/modules/{name}");
        if let Ok(bytes) = fs::read(&path) {
            unsafe {
                let _ = syscall3(
                    SYS_INIT_MODULE,
                    bytes.as_ptr() as usize,
                    bytes.len(),
                    empty.as_ptr() as usize,
                );
            }
        }
    }
}

struct Drive {
    name: String,
    size_gb: u64,
    model: String,
}

fn scan_drives() -> Vec<Drive> {
    let mut drives = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/block") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("loop")
                || name.starts_with("ram")
                || name.starts_with("sr")
                || name.starts_with("zram")
            {
                continue;
            }
            let sectors: u64 = fs::read_to_string(entry.path().join("size"))
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            if sectors == 0 {
                continue;
            }
            let size_gb = (sectors * 512) / (1024 * 1024 * 1024);
            let model = fs::read_to_string(entry.path().join("device/model"))
                .unwrap_or_default()
                .trim()
                .to_string();
            drives.push(Drive {
                name,
                size_gb,
                model,
            });
        }
    }
    drives.sort_by(|a, b| a.name.cmp(&b.name));
    drives
}

fn list_partitions(drive: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let sys_dir = format!("/sys/block/{drive}");
    if let Ok(entries) = fs::read_dir(&sys_dir) {
        for entry in entries.flatten() {
            let pname = entry.file_name().to_string_lossy().to_string();
            if pname.starts_with(drive) && pname != drive {
                parts.push(format!("/dev/{pname}"));
            }
        }
    }
    parts.sort();
    parts
}

fn try_mount_any(dev: &str, mnt: &str) -> Option<&'static str> {
    for fs in ["vfat", "ext4", "btrfs", "xfs"] {
        if unsafe { sys_mount(dev, mnt, fs) } == 0 {
            return Some(fs);
        }
    }
    None
}

fn install_to_drive(drive: &str) {
    let parts = list_partitions(drive);
    if parts.is_empty() {
        println!("No partitions found on /dev/{drive}.");
        return;
    }

    let _ = fs::create_dir_all("/mnt/part");
    let mut installed_efi = false;
    let mut installed_root = false;

    for dev in &parts {
        let Some(fstype) = try_mount_any(dev, "/mnt/part") else {
            continue;
        };

        // Check if this partition is an EFI System Partition
        if fstype == "vfat" && Path::new("/mnt/part/EFI").exists() {
            let _ = fs::create_dir_all("/mnt/part/EFI/tskk");
            if fs::copy("/tskk/tskk.efi", "/mnt/part/EFI/tskk/tskk.efi").is_ok() {
                println!("[UEFI] Installed /EFI/tskk/tskk.efi on {dev}");
                installed_efi = true;

                let candidates = [
                    ("/mnt/part/EFI/systemd/systemd-bootx64.efi", "\\EFI\\systemd\\systemd-bootx64.efi"),
                    ("/mnt/part/EFI/pika/grubx64.efi", "\\EFI\\pika\\grubx64.efi"),
                    ("/mnt/part/EFI/kali/grubx64.efi", "\\EFI\\kali\\grubx64.efi"),
                    ("/mnt/part/EFI/ubuntu/grubx64.efi", "\\EFI\\ubuntu\\grubx64.efi"),
                    ("/mnt/part/EFI/debian/grubx64.efi", "\\EFI\\debian\\grubx64.efi"),
                    ("/mnt/part/EFI/fedora/grubx64.efi", "\\EFI\\fedora\\grubx64.efi"),
                    ("/mnt/part/EFI/arch/grubx64.efi", "\\EFI\\arch\\grubx64.efi"),
                    ("/mnt/part/EFI/refind/refind_x64.efi", "\\EFI\\refind\\refind_x64.efi"),
                    ("/mnt/part/EFI/Microsoft/Boot/bootmgfw.efi", "\\EFI\\Microsoft\\Boot\\bootmgfw.efi"),
                ];
                for (check, target) in candidates {
                    if Path::new(check).exists() {
                        let _ = fs::write("/mnt/part/EFI/tskk/target.cfg", format!("{target}\n"));
                        println!("[UEFI] Auto-detected OS -> {target}");
                        break;
                    }
                }

                if Path::new("/mnt/part/loader/entries").exists() {
                    let _ = fs::write(
                        "/mnt/part/loader/entries/tskk.conf",
                        "title tskk (Performance Boot)\nefi /EFI/tskk/tskk.efi\n",
                    );
                    println!("[UEFI] Added systemd-boot option: tskk (Performance Boot)");
                }
            }
        }

        // Check if this partition is a Linux root (direct or Btrfs @ subvolume)
        let root_base = if Path::new("/mnt/part/etc").exists() {
            Some("/mnt/part")
        } else if Path::new("/mnt/part/@/etc").exists() {
            Some("/mnt/part/@")
        } else {
            None
        };

        if let Some(root) = root_base {
            let boot_dir = format!("{root}/boot");
            let _ = fs::create_dir_all(&boot_dir);
            let _ = fs::copy("/tskk/tskk.k", format!("{boot_dir}/tskk.k"));
            let _ = fs::copy("/tskk/tskk.m", format!("{boot_dir}/tskk.m"));

            let bin_dir = format!("{root}/usr/local/bin");
            let _ = fs::create_dir_all(&bin_dir);
            if fs::copy("/tskk/tskkd", format!("{bin_dir}/tskkd")).is_ok() {
                let svc_dir = format!("{root}/etc/systemd/system");
                if Path::new(&svc_dir).exists() {
                    let _ = fs::write(
                        format!("{svc_dir}/tskk.service"),
                        "[Unit]\nDescription=tskk Performance Daemon\nAfter=multi-user.target\n\n[Service]\nType=simple\nExecStart=/usr/local/bin/tskkd\nRestart=always\n\n[Install]\nWantedBy=multi-user.target\n",
                    );
                }
            }

            let grub_d = format!("{root}/etc/grub.d");
            if Path::new(&grub_d).exists() {
                let entry = "#!/bin/sh\nexec tail -n +3 $0\nmenuentry \"tskk (Performance Boot)\" {\n    if [ \"$grub_platform\" = \"efi\" ]; then\n        search --no-floppy --file --set=root /EFI/tskk/tskk.efi\n        chainloader /EFI/tskk/tskk.efi\n    else\n        search --no-floppy --file --set=root /boot/tskk.k\n        multiboot2 /boot/tskk.k\n        module2 /boot/tskk.m\n        boot\n    fi\n}\n";
                let _ = fs::write(format!("{grub_d}/40_tskk"), entry);
                println!("[OS] Added GRUB boot entry in /etc/grub.d/40_tskk on {dev}");
            }
            installed_root = true;
        }

        unsafe {
            sys_sync();
            sys_umount("/mnt/part");
        }
    }

    if installed_efi || installed_root {
        println!("\ntskk installed onto /dev/{drive}!");
    } else {
        println!("\nNo compatible OS/ESP partitions found on /dev/{drive}.");
    }
}

fn main() {
    let _ = fs::create_dir_all("/proc");
    let _ = fs::create_dir_all("/sys");
    let _ = fs::create_dir_all("/dev");
    unsafe {
        sys_mount("proc", "/proc", "proc");
        sys_mount("sysfs", "/sys", "sysfs");
        sys_mount("devtmpfs", "/dev", "devtmpfs");
    }
    load_kernel_modules();
    std::thread::sleep(std::time::Duration::from_millis(300));

    println!("\n==========================================");
    println!("  tskk Installer - Select Drive");
    println!("==========================================\n");

    let drives = scan_drives();
    if drives.is_empty() {
        println!("No drives detected.");
    } else {
        for (i, d) in drives.iter().enumerate() {
            println!("  {}) /dev/{}  ({} GB) {}", i + 1, d.name, d.size_gb, d.model);
        }
        print!("\nSelect drive [1-{}]: ", drives.len());
        let _ = io::stdout().flush();

        let stdin = io::stdin();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).is_ok() {
            if let Ok(idx) = line.trim().parse::<usize>() {
                if idx >= 1 && idx <= drives.len() {
                    install_to_drive(&drives[idx - 1].name);
                } else {
                    println!("Invalid drive selection.");
                }
            }
        }
    }

    println!("\nPress Enter to reboot...");
    let _ = io::stdout().flush();
    let mut dummy = String::new();
    let _ = io::stdin().lock().read_line(&mut dummy);
    unsafe { sys_reboot() };
}
