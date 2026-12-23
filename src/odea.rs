//! Odea desktop command.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), String> {
    odea::entrypoint::run()
}
