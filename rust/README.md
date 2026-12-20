# Noctorium Rust

A front-end of Noctorium: the Kotlin desktop app's screens, drawn with [egui](https://github.com/emilk/egui).
Noctorium plays, searches and keeps the library; this window shows it and steers it over Noctorium's own
connection, through the [noctorium-client](https://github.com/Noctorium/noctorium-client) crate. Since 0.71.0
it has nothing of its own: no player, no services, no storage.

> Noctorium is an independent third-party client. It is not affiliated with Google, YouTube, SoundCloud,
> Spotify, Bandcamp, VK, Apple, Deezer, TIDAL, Last.fm, ListenBrainz or Discord.

## Opening it

Noctorium opens it, from **Settings › Front end** or with "Open with Noctorium", and hands it the address of
its player page in `NOCTORIUM_ADDRESS`. Started any other way it says so and closes. It comes in every
[Noctorium release](https://github.com/Noctorium/Noctorium-Installer/releases/latest), and the installers
offer it beside the rest (`--product rust`).

## What it shows

The Kotlin app's screens, in its order and layout:

- **The rail**: Home, Search, Paste link, Library, Downloads; under PLAYING, Now playing, Queue and Connect;
  under PLAYLISTS, the pinned ones first, then the rest, with their service's badge; Settings at the foot.
- **Home**: the greeting, its filters, Pinned, Jump back in, and Noctorium's shelves of songs and playlists.
- **Search** by service, for music, playlists or artists; a link pasted there opens it.
- **Paste link**: play, queue, download or save what a link names.
- **Library**: liked songs by service, Noctorium playlists (made here too) and the services' playlists, each
  with its own page; artist pages from any artist's name.
- **Now playing** with Up next and synced lyrics (click a line to go to it), the **player bar**, the
  **Queue** (drag to reorder, autoplay's suggestions), **Connect** and **Downloads**.
- **Colours, icons** and the settings the connection carries come from Noctorium; **Open in Noctorium**
  brings up Noctorium's own Settings for the rest.

What is not here yet is in [FRONTEND-GAPS.md](FRONTEND-GAPS.md).

## Building

```bash
cargo build --release
```

Rust 1.92 or newer; on Windows, Visual Studio's C++ build tools. The window is drawn with wgpu (Direct3D 12,
Metal, Vulkan) and falls back to OpenGL; `NOCTORIUM_RENDERER=glow` asks for OpenGL straight away.

## Testing

```bash
cargo test
```

The live test drives every screen headless against a running Noctorium: search and play, queue from a song's
menu, seek, Now playing and lyrics, an artist page, reorder the queue, Library, make a Noctorium playlist and
add the song to it, and the other pages. It plays music and changes that Noctorium's library, so point it at
a test one:

```bash
NOCTORIUM_ADDRESS="http://127.0.0.1:7320/?key=…" NOCTORIUM_SHOTS=shots cargo test --test live -- --ignored --nocapture
```

`NOCTORIUM_SHOTS`, if set, is a folder for a picture of each screen.

## Releasing

Noctorium-Installer's `release.yml` builds it with `packaging/package.sh <version> <platform>` for
`windows-x64`, `linux-x64`, `macos-arm64` and `macos-x64`, with the release's version built in as
`NOCTORIUM_VERSION`. `.github/workflows/ci.yml` here runs clippy, the tests and the packaging script on all
three systems.

## Licence

GPL-3.0-only, as the rest of Noctorium.
