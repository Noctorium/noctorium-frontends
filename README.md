# Noctorium front-ends

Every front-end of [Noctorium](https://github.com/Noctorium/Noctorium-Installer), in one repository. A front-end is another window onto Noctorium: Noctorium downloads it from **Settings › Front end**, opens it with the address of the wire it serves on this computer only, and keeps playing, signing in and holding the queue itself.

| Folder | What | Built with |
|---|---|---|
| [`client/`](client) | noctorium-client: the wire's types and the connection, shared by the Rust front-ends, and what the desktop ones among them have in common | Rust |
| [`rust/`](rust) | Noctorium Rust | Rust, egui |
| [`slint/`](slint) | Noctorium Slint | Rust, Slint |
| [`gtk/`](gtk) | Noctorium GTK, native GTK 4 (Linux) | Rust, gtk4-rs |
| [`tauri/`](tauri) | Noctorium Tauri, its screens in Rust compiled to WebAssembly | Rust, Tauri, Leptos |
| [`winui/`](winui) | Noctorium WinUI, native WinUI 3 (Windows) | C#, WinUI 3 |
| [`electron/`](electron) | Noctorium Electron, the web player's desktop layout | Electron |

Noctorium Overlay is in [a repository of its own](https://github.com/Noctorium/Noctorium-Overlay), and uses `client/` from here at a tag.

Each folder came from a repository of its own, history and all; those repositories are archived and point here. The Rust front-ends use `client/` by path, so a change to the wire's types is tested against all of them at once. Each has its own workflow in `.github/workflows`, run when its folder or `client/` changes.

## Releasing

Versions are this repository's own, not Noctorium's, and there is a release only when something changed.

1. Raise the version in each front-end that has one (they go up together) and write what changed in `NOTES.md`.
2. Push a tag `v<version>`. [release.yml](.github/workflows/release.yml) builds eighteen zips and publishes them with `SHA256SUMS.txt` and a file named `wire-<number>`. Run by hand, it builds them and publishes nothing.

`WIRE` holds the number of the wire they speak, explained in Noctorium-Base's `web/WIRE.md`. Noctorium takes the newest release with its own number, so a front-end that needs a newer wire never reaches a Noctorium without it.

Noctorium 0.74.0 to 0.75.1 download theirs from [noctorium-frontend-builds](https://github.com/Noctorium/noctorium-frontend-builds) instead, one release per version.

## License

GPL-3.0, as the rest of Noctorium.
