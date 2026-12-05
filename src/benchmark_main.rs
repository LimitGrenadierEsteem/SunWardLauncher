//! Standalone Sunward Benchmark entry point.
#![windows_subsystem = "windows"]
#![allow(dead_code)]
include!("launcher_app.rs");
fn main() -> eframe::Result {
    benchmark_ui::run()
}
