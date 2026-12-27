//! Noctorium Slint: the window, and the few words it says on the command line.
//!
//! A window program on Windows, so that opening it does not flash a console up first.
//! Debug builds keep the console, which is where anything worth reading while working on it goes.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

const USAGE: &str = "\
Noctorium Slint

A front-end of Noctorium: its screens, drawn here, while Noctorium plays. Open it from Noctorium's
Settings › Front end, which hands it the address to talk to.

  --version   the version
  --help      this

  NOCTORIUM_ADDRESS   Noctorium's player page on this computer: set by Noctorium's Settings › Front end
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let said = |flags: &[&str]| arguments.iter().any(|a| flags.contains(&a.as_str()));
    // Printed to whatever standard output is: on Windows that is nothing from a double click, and a pipe or a
    // file when run as `"Noctorium Slint.exe" --version | more`, which is what the packaging script does.
    if said(&["--version", "-V"]) {
        println!("Noctorium Slint {}", noctorium_slint::version());
        return ExitCode::SUCCESS;
    }
    if said(&["--help", "-h"]) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let address = match noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()) {
        Ok(address) => address,
        Err(why) => {
            complain(&why);
            return ExitCode::FAILURE;
        }
    };
    match noctorium_slint::app::run(address) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            complain(&format!("Noctorium Slint could not open its window.\n\n{why}"));
            ExitCode::FAILURE
        }
    }
}

/// Says why there is no window, somewhere it will be seen: a window program on Windows has nowhere to print.
#[cfg(windows)]
fn complain(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Noctorium Slint"));
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn complain(text: &str) {
    eprintln!("{text}");
}
