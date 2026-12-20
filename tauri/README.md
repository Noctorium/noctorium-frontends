# Noctorium Tauri

A front-end of Noctorium: Noctorium's screens, written in Rust with [Leptos](https://leptos.dev), in a Tauri window. It is not installed on its own: Noctorium downloads it from **Settings › Front end**, for the same version as itself, and opens it from there.

## How it works

1. **Noctorium is the engine.** It plays the music and keeps the sign-ins, the library and the queue. When it opens this front-end it serves its wire on this computer only, behind a key, and passes the address in `NOCTORIUM_ADDRESS`.
2. **The app's Rust side (`src-tauri`) holds the connection** to Noctorium's `/api/live` through [noctorium-client](https://github.com/Noctorium/noctorium-client). It sends every message on to the screens as the `noctorium` event and takes their commands through `send`. An address that is not on this computer is refused.
3. **The screens (`ui/`) are Rust compiled to WebAssembly.** They show the sidebar, Home, Search, Paste a link, Library and its playlists, Downloads, Now playing with synced lyrics, Queue, Connect and Settings, with Noctorium's player bar, in the Kotlin app's layout and the theme's colours. None of the web player's page is used.

## As a remote control

Opened on its own, it asks for an address instead: the one Noctorium shows under **Settings › Control from a browser** (`http://localhost:<port>/?key=…`). Only an address on this computer is taken: Noctorium serves on 127.0.0.1 only, never on the network.

## Running and building

```bash
rustup target add wasm32-unknown-unknown     # once
cargo install trunk --locked                  # once
(cd ui && trunk build --release)              # the screens, into ui/dist
cd src-tauri
NOCTORIUM_ADDRESS=http://127.0.0.1:7320/?key=… cargo run   # against a running Noctorium
cargo test
cargo install tauri-cli --version "^2"        # once
cargo tauri build                             # for this system
```

On Linux, Tauri needs WebKitGTK and its build libraries:
`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev`.

## License

GPL-3.0, as the rest of Noctorium.
