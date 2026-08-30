// Keep the console window away from release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    gametool_lib::run()
}
