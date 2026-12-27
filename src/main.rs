#![cfg_attr(windows, windows_subsystem = "windows")]
mod draw;
mod glass;
#[cfg(test)]
mod icon;
#[cfg(target_os = "macos")]
mod mac;
mod model;
mod motion;
mod scenes;
mod ui;
#[cfg(windows)]
mod windows;
fn main() {
    #[cfg(windows)]
    windows::run();
    #[cfg(target_os = "macos")]
    mac::run();
}
