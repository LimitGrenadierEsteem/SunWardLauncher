//! Sunward PC launcher entry point.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
include!("launcher_app.rs");
fn main() -> eframe::Result {
    launcher_main()
}
