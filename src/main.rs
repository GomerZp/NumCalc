#![cfg_attr(not(test), windows_subsystem = "windows")]

mod calc;
#[cfg_attr(not(windows), allow(dead_code))]
mod config;
#[cfg_attr(not(windows), allow(dead_code))]
mod forms;
#[cfg_attr(not(windows), allow(dead_code))]
mod hotkey;
#[cfg_attr(not(windows), allow(dead_code))]
mod lang;
#[cfg_attr(not(windows), allow(dead_code))]
mod modes;
#[cfg_attr(not(windows), allow(dead_code))]
mod shop;
#[cfg_attr(not(windows), allow(dead_code))]
mod skins;
#[cfg_attr(not(windows), allow(dead_code))]
mod stats;

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Пока поддерживается только Windows");
}
