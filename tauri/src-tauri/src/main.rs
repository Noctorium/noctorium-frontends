//! Noctorium Tauri: a front-end of Noctorium, opened from its Settings › Front end.
//!
//! Its screens are written in Rust (Leptos, in `ui/`, compiled to WebAssembly) and drawn in Tauri's window; this side
//! holds the connection to Noctorium's `/api/live` on this computer (noctorium-client), hands the screens every part
//! as it comes (the `noctorium` event, and `hello` for what came before they listened), and sends their commands on.
//! Noctorium itself plays. Opened on its own, it is a remote control: the screens ask for the address Noctorium's
//! Control from a browser shows, on this computer. Links out go to the browser.

// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use noctorium_client::{Client, News};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// The connection and what Noctorium has said on it.
#[derive(Default)]
struct Link {
    client: Mutex<Option<Client>>,
    address: Mutex<Option<String>>,
    parts: Mutex<HashMap<String, Value>>,
    /// Why there is no connection: an address that was not Noctorium's.
    problem: Mutex<Option<String>>,
}

/// Opens `url` in the system's browser.
fn open_in_browser(url: &str) {
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    let _ = command.spawn();
}

/// Where and how big the window was before the mini player, to go back to.
static FULL_PLACE: Mutex<Option<(tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>)>> = Mutex::new(None);

/// The mini player: small and above every window, or back to where and how big the window was.
fn set_mini(window: &tauri::WebviewWindow, on: bool) {
    let mut full = FULL_PLACE.lock().unwrap();
    if on == full.is_some() {
        return;
    }
    if on {
        if let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) {
            *full = Some((at, size));
        }
        let _ = window.set_min_size(Some(tauri::LogicalSize::new(300.0, 150.0)));
        let _ = window.set_size(tauri::LogicalSize::new(420.0, 96.0));
        let _ = window.set_always_on_top(true);
    } else if let Some((at, size)) = full.take() {
        let _ = window.set_always_on_top(false);
        let _ = window.set_min_size(Some(tauri::LogicalSize::new(720.0, 520.0)));
        let _ = window.set_size(size);
        let _ = window.set_position(at);
    }
}

/// The App icon setting's picture on the window: CLASSIC, the winged one, or the new drawing.
fn set_icon(window: &tauri::WebviewWindow, style: &str) {
    let bytes: &[u8] = if style == "CLASSIC" { include_bytes!("../icons/icon-classic.png") } else { include_bytes!("../icons/icon.png") };
    if let Ok(image) = tauri::image::Image::from_bytes(bytes) {
        let _ = window.set_icon(image);
    }
}

/// Connects to Noctorium's page at `address` (already checked to be on this computer).
fn connect_to(app: &AppHandle, address: String) {
    let link = app.state::<Link>();
    let teller = app.clone();
    // Cleared before connecting: Noctorium sends every part at once, and clearing after could drop them before `hello`.
    link.parts.lock().unwrap().clear();
    *link.problem.lock().unwrap() = None;
    *link.address.lock().unwrap() = Some(address.clone());
    let client = Client::connect(&address, move |news| tell(&teller, news));
    *link.client.lock().unwrap() = Some(client);
}

/// Passes what Noctorium said on to the screens, keeping each part for `hello`.
fn tell(app: &AppHandle, news: News) {
    let link = app.state::<Link>();
    let message = match news {
        News::Part(name, data) => {
            if name == "settings" {
                if let Some(window) = app.get_webview_window("main") {
                    set_icon(&window, data["appIconStyle"].as_str().unwrap_or_default());
                }
            }
            link.parts.lock().unwrap().insert(name.clone(), data.clone());
            json!({ "kind": "part", "name": name, "data": data })
        }
        News::Notice(text, bad) => json!({ "kind": "notice", "text": text, "tone": if bad { "bad" } else { "info" } }),
        News::Open(url) => {
            if url.starts_with("http://") || url.starts_with("https://") {
                open_in_browser(&url);
            }
            return;
        }
        News::Copy(text) => json!({ "kind": "copy", "text": text }),
        // Asked for only by a visualiser, which this window has none of.
        News::Sound { .. } => return,
        News::Lost => {
            link.parts.lock().unwrap().clear();
            json!({ "kind": "lost" })
        }
    };
    let _ = app.emit("noctorium", message.to_string());
}

/// Everything so far, for screens that have just started listening: the address, the parts, and whether there is
/// no Noctorium yet (`asking`: opened on its own) or a wrong one (`problem`).
#[tauri::command]
fn hello(link: tauri::State<'_, Link>) -> String {
    let address = link.address.lock().unwrap().clone();
    let problem = link.problem.lock().unwrap().clone();
    let asking = address.is_none() && problem.is_none();
    json!({ "address": address, "problem": problem, "asking": asking, "parts": *link.parts.lock().unwrap() }).to_string()
}

/// One of WIRE.md's commands, as JSON with its `type`.
#[tauri::command]
fn send(link: tauri::State<'_, Link>, command: String) -> Result<(), String> {
    let command: Value = serde_json::from_str(&command).map_err(|e| e.to_string())?;
    match link.client.lock().unwrap().as_ref() {
        Some(client) => {
            client.command(command);
            Ok(())
        }
        None => Err("Not connected to Noctorium.".into()),
    }
}

/// The remote's entry screen: the address Noctorium shows under Control from a browser.
#[tauri::command]
fn connect(app: AppHandle, address: String) -> Result<(), String> {
    let url = engine::remote(&address)?;
    connect_to(&app, url.to_string());
    Ok(())
}

/// The mini player on or off.
#[tauri::command]
fn mini(window: tauri::WebviewWindow, on: bool) {
    set_mini(&window, on);
}

fn main() {
    let app = tauri::Builder::default()
        .manage(Link::default())
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Noctorium")
                .inner_size(1280.0, 820.0)
                .min_inner_size(720.0, 520.0)
                .background_color(tauri::window::Color(0, 0, 0, 255))
                // Dark, as Noctorium's own window is, whatever the system's theme.
                .theme(Some(tauri::Theme::Dark))
                // The screens stay in the window; any other page opens in the browser.
                .on_navigation(|url| {
                    let ours = matches!(url.scheme(), "tauri" | "about" | "data") || url.host_str() == Some("tauri.localhost");
                    if !ours && matches!(url.scheme(), "http" | "https") {
                        open_in_browser(url.as_str());
                    }
                    ours
                })
                .on_new_window(|url, _| {
                    if matches!(url.scheme(), "http" | "https") {
                        open_in_browser(url.as_str());
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            match std::env::var("NOCTORIUM_ADDRESS").ok().filter(|it| !it.trim().is_empty()) {
                None => {}
                Some(given) => match engine::address(Some(given)) {
                    Ok(address) => connect_to(app.handle(), address),
                    Err(why) => *app.state::<Link>().problem.lock().unwrap() = Some(why),
                },
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![hello, send, connect, mini])
        .build(tauri::generate_context!())
        .expect("Noctorium Tauri could not start");

    app.run(|_, _| {});
}
