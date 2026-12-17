#![cfg_attr(windows, windows_subsystem = "windows")]

mod platform;

#[cfg(target_os = "macos")]
include!("studio.rs");

#[cfg(windows)]
mod windows_preview;
#[cfg(windows)]
fn main() {
    windows_preview::run();
}
