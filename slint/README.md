# Noctorium Slint

A front end of [Noctorium](https://github.com/Noctorium/Noctorium-Installer) in Rust, its screens drawn with [Slint](https://slint.dev). Noctorium downloads it from **Settings › Front end** and opens it; it keeps playing, signing in and holding the library itself, and this window shows and steers it over the wire described in Noctorium-Base's `web/WIRE.md`.

It has what [Noctorium Rust](../rust) has, and looks like Noctorium. The two share everything that is not drawing: `client/` with its `desktop` feature.

## How it is put together

- `ui/*.slint`: the screens. `state.slint` holds what they show and the calls they make; `icons.slint` is written by `rust/scripts/icons.mjs`.
- `src/app.rs`: the window's life, and what a press sends. `src/fill.rs` turns Noctorium's state into what the screens show, part by part, only when that part changed.
- `src/menus.rs`: menus, dialogs and shortcuts. `src/paint.rs`: seek bars, volume looks and the visualiser as shapes. `src/pictures.rs`: covers and icons, made at the exact size they are shown.

It draws nothing while minimised, and lists only make the rows in sight. It draws with OpenGL, or with Slint's own software drawing where there is none.

## Trying it

```sh
NOCTORIUM_ADDRESS='http://127.0.0.1:7320/?key=…' cargo run

# Every page, bar and layout drawn without a screen, and every press checked. Needs Python with websockets 15.
NOCTORIUM_FIXTURES=<Noctorium-Base>/web/fixtures NOCTORIUM_PICTURES=<folder> cargo test

# Against a running Noctorium. It mutes it, and takes away the playlist it makes.
NOCTORIUM_ADDRESS=… cargo test --test live -- --ignored
```

## What differs from Noctorium

- Slint cannot blur what is behind something, so the liquid glass looks are see-through without the blur.
- The Related tab of Now playing is Noctorium's own, and signing in opens Noctorium's window.
- It is in English only for now, as the other front ends are.
