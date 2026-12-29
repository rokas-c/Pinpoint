#![cfg_attr(windows, windows_subsystem = "windows")]
mod draw;
mod games;
mod glass;
mod http;
#[cfg(test)]
mod icon;
#[cfg(target_os = "macos")]
mod mac;
mod model;
mod motion;
mod portable;
mod practice;
mod scenes;
mod share;
mod updates;
mod visibility;
mod wheel;
#[cfg(target_os = "macos")]
use mac as platform;
#[cfg(windows)]
use windows as platform;
mod ui;
#[cfg(windows)]
mod windows;
fn main() {
    #[cfg(windows)]
    windows::run();
    #[cfg(target_os = "macos")]
    mac::run();
}
