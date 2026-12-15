#![cfg_attr(not(test), windows_subsystem = "windows")]
#![forbid(unsafe_code)]
mod app;
mod engine;
mod geometry;
fn main() -> eframe::Result {
    app::start()
}
#[cfg(test)]
mod tests;
