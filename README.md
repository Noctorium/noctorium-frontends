# Noctorium front-ends

Every front-end of [Noctorium](https://github.com/Noctorium/Noctorium-Installer), in one repository. A front-end is another window onto Noctorium: Noctorium downloads it from **Settings › Front end**, opens it with the address of the wire it serves on this computer only, and keeps playing, signing in and holding the queue itself.

| Folder | What | Built with |
|---|---|---|
| [`client/`](client) | noctorium-client: the wire's types and the connection, shared by the Rust front-ends | Rust |
| [`rust/`](rust) | Noctorium Rust | Rust, egui |
| [`gtk/`](gtk) | Noctorium GTK, native GTK 4 (Linux) | Rust, gtk4-rs |
| [`tauri/`](tauri) | Noctorium Tauri, its screens in Rust compiled to WebAssembly | Rust, Tauri, Leptos |
| [`winui/`](winui) | Noctorium WinUI, native WinUI 3 (Windows) | C#, WinUI 3 |
| [`electron/`](electron) | Noctorium Electron, the web player's desktop layout | Electron |
| [`overlay/`](overlay) | Noctorium Overlay, over borderless and windowed games | Rust, egui |

Each folder came from a repository of its own, history and all; those repositories are archived and point here. The Rust front-ends use `client/` by path, so a change to the wire's types is tested against all of them at once. Each has its own workflow in `.github/workflows`, run when its folder or `client/` changes.

The zips Noctorium downloads are built from here and published by [noctorium-frontend-builds](https://github.com/Noctorium/noctorium-frontend-builds), one release per Noctorium version.

## License

GPL-3.0, as the rest of Noctorium.
