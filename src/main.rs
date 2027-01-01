#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
mod i18n;
mod net;
mod paths;
#[cfg(windows)]
mod platform;
mod sidebar;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod view;
#[cfg(windows)]
fn main() {
    if !sidebar::windows::is_helper() {
        ui::run()
    }
}
#[cfg(not(windows))]
fn main() {
    println!("Build Codex Proxy for Windows 10 / 11 x64.")
}
