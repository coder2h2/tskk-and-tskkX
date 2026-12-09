use std::fs;
use std::path::Path;

fn main() {
    // Use compiled rubyc output if present, else raw policy.rb
    let rb = if Path::new("manager/policy.rubyc").exists() {
        fs::read("manager/policy.rubyc").unwrap()
    } else {
        fs::read("manager/policy.rb").unwrap()
    };

    // Use compiled Kotlin .jar if present, else raw daemon.kt
    let kt = if Path::new("manager/daemon.jar").exists() {
        fs::read("manager/daemon.jar").unwrap()
    } else {
        fs::read("manager/daemon.kt").unwrap()
    };

    let mut out = Vec::from(&b"TSKKMGR\0"[..]);
    out.extend_from_slice(&(rb.len() as u32).to_le_bytes());
    out.extend_from_slice(&(kt.len() as u32).to_le_bytes());
    out.extend_from_slice(&rb);
    out.extend_from_slice(&kt);
    fs::write("tskk.m", out).expect("failed to write tskk.m");
}
