# Noctorium GTK

A front-end of Noctorium: its screens drawn with GTK 4's own widgets, in the app's layout and its theme's colours. It is not installed on its own: Noctorium downloads it from **Settings › Front end**, for the same version as itself, and opens it from there.

## How it works

1. **Noctorium is the engine.** It plays the music and keeps the sign-ins, the library and the queue. When it opens this front-end it serves the player's page on this computer only, behind a key, and passes the address in `NOCTORIUM_ADDRESS`.
2. **This window draws Noctorium's screens natively**: the sidebar, Home, Search, Paste a link, Library and its playlists, Downloads, Now playing, Queue, Connect and Settings, with the player bar along the foot. It follows Noctorium over the page's `/api/live` (the `noctorium-client` crate) and sends its commands back; covers come through Noctorium's `/api/cover`. Started any other way, it says to open it from Noctorium's Settings › Front end; an address that is not on this computer is refused.
3. **Noctorium waits in the tray** while this is open, and its window comes back when this closes.

## What it needs

- **GTK 4.12 or later**: `libgtk-4-1` on Debian and Ubuntu, `gtk4` on Fedora and Arch.
- **Noctorium**, which opens it.

## Building

```bash
sudo apt install libgtk-4-dev     # Debian 13, Ubuntu 24.04 and later
cargo build --release
NOCTORIUM_ADDRESS=http://127.0.0.1:7320/?key=… target/release/noctorium-gtk   # against a running Noctorium
cargo test
```

From Windows or a Mac, Docker builds it and runs its tests on Debian:

```bash
docker build -f Dockerfile.build -t noctorium-gtk-build .
docker run --rm -v "$PWD:/src" noctorium-gtk-build
```

Noctorium's release has it as `noctorium-frontend-gtk-linux-x64.zip`, with a `frontend.json` naming the program.

## License

GPL-3.0, as the rest of Noctorium.
