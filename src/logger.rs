//! logrus-compatible text logger (same shape as the Go original writes).

use std::sync::atomic::{AtomicU8, Ordering};

const LEVEL_INFO: u8 = 0;
const LEVEL_ERROR: u8 = 1;
const LEVEL_FATAL: u8 = 2;
static MIN_LEVEL: AtomicU8 = AtomicU8::new(LEVEL_INFO);

fn timestamp() -> String {
    // logrus TextFormatter with TimestampFormat "01-02-2006 15:04:05".
    let now = chrono::Local::now();
    now.format("%m-%d-%Y %H:%M:%S").to_string()
}

fn emit(level: &str, msg: &str) {
    eprintln!("time=\"{}\" level={} msg=\"{}\"", timestamp(), level, msg);
}

pub fn info(msg: &str) {
    if MIN_LEVEL.load(Ordering::Relaxed) <= LEVEL_INFO {
        emit("info", msg);
    }
}

pub fn error(msg: &str) {
    if MIN_LEVEL.load(Ordering::Relaxed) <= LEVEL_ERROR {
        emit("error", msg);
    }
}

/// Mirrors logrus `Fatal`: log and terminate the process with exit code 1.
pub fn fatal(msg: &str) -> ! {
    let _ = LEVEL_FATAL;
    emit("fatal", msg);
    std::process::exit(1);
}
