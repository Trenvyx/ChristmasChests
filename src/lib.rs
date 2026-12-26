//! ChristmasChests: Java's Christmas chests on Bedrock, December 24 to 26.
mod chest;
mod hooks;
mod patch;

use std::{io::Write, thread, time::Duration};

pub fn log(msg: &str) {
    let path = "/storage/emulated/0/Android/media/org.levimc.launcher/christmaschests.log";
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

/// Uses the date of the device, like Java.
pub fn is_christmas() -> bool {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        !libc::localtime_r(&now, &mut tm).is_null() && tm.tm_mon == 11 && (24..=26).contains(&tm.tm_mday)
    }
}

extern "C" fn init() {
    log(&format!("loaded, christmas = {}", is_christmas()));
    hooks::ensure();
    thread::spawn(|| {
        // wait for the game library, then stay on top of other asset mods for 10 s
        let mut left = 100;
        for _ in 0..1200 {
            if hooks::ensure() { left -= 1; }
            if left == 0 { break; }
            thread::sleep(Duration::from_millis(100));
        }
    });
}

#[used]
#[link_section = ".init_array"]
static INIT: extern "C" fn() = init;
