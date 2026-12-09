use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

const GAME_TRIGGERS: &[&str] = &[
    "gamescope",
    "steam",
    "wine64-preloader",
    "vkcube",
    "retroarch",
    "godot",
];

const CODE_TRIGGERS: &[&str] = &[
    "rustc", "cargo", "kotlinc", "clangd", "gcc", "g++", "ld", "lld", "ld.lld", "mold", "rubyc",
];

fn is_kernel_thread(proc_path: &Path) -> bool {
    fs::read(proc_path.join("cmdline"))
        .map(|b| b.is_empty())
        .unwrap_or(true)
}

fn detect_cpu_range() -> Option<String> {
    let cpus = fs::read_dir("/sys/devices/system/cpu")
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy();
            s.starts_with("cpu") && s[3..].bytes().all(|b| b.is_ascii_digit()) && !s[3..].is_empty()
        })
        .count();

    if cpus >= 2 {
        Some(format!("1-{}", cpus - 1))
    } else {
        None
    }
}

fn apply_base_tuning() {
    let sysctls = [
        ("vm.swappiness", "10"),
        ("net.core.default_qdisc", "fq"),
        ("net.ipv4.tcp_congestion_control", "bbr"),
    ];
    for (k, v) in sysctls {
        let _ = Command::new("sysctl")
            .args(["-w", &format!("{k}={v}")])
            .output();
    }

    if let Ok(entries) = fs::read_dir("/sys/devices/system/cpu") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("cpu") && s[3..].bytes().all(|b| b.is_ascii_digit()) {
                let gov = entry.path().join("cpufreq/scaling_governor");
                if gov.exists() {
                    let _ = fs::write(gov, "performance");
                }
            }
        }
    }
}

fn boost_pid(pid: u32, cpu_range: Option<&str>) {
    let pid_str = pid.to_string();
    if let Some(range) = cpu_range {
        let _ = Command::new("taskset")
            .args(["-apc", range, &pid_str])
            .output();
    }
    let _ = Command::new("renice")
        .args(["-n", "-5", "-p", &pid_str])
        .output();
}

fn main() {
    println!("[tskkd] starting portable performance daemon");
    apply_base_tuning();
    let cpu_range = detect_cpu_range();
    let mut boosted: Vec<u32> = Vec::new();
    let mut current_mode = "READY";

    loop {
        // Prune exited PIDs
        boosted.retain(|pid| Path::new(&format!("/proc/{pid}")).exists());

        let mut detected = "READY";
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let fname = entry.file_name();
                let pid_str = fname.to_string_lossy();
                if let Ok(pid) = pid_str.parse::<u32>() {
                    if is_kernel_thread(&entry.path()) {
                        continue;
                    }
                    if let Ok(comm) = fs::read_to_string(entry.path().join("comm")) {
                        let c = comm.trim().to_ascii_lowercase();
                        let is_game = GAME_TRIGGERS.iter().any(|t| c.contains(t));
                        let is_code = CODE_TRIGGERS.iter().any(|t| c == *t);
                        if is_game {
                            detected = "GAMING_ACTIVE";
                        } else if is_code && detected == "READY" {
                            detected = "CODING_ACTIVE";
                        }
                        if (is_game || is_code) && !boosted.contains(&pid) {
                            boost_pid(pid, cpu_range.as_deref());
                            boosted.push(pid);
                        }
                    }
                }
            }
        }

        if detected != current_mode {
            current_mode = detected;
            let _ = fs::write("/run/tskk-status", format!("{detected}\n"));
            println!("[tskkd] State -> {detected}");
        }

        thread::sleep(Duration::from_millis(500));
    }
}
