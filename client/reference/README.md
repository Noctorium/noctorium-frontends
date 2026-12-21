# What the front-ends are matched against

The Kotlin desktop app (Noctorium-Desktop), one screenshot per page, from an isolated dev copy (signed out of every service, at 1280×800). Each page was brought up over the wire with `showWindow` (WIRE.md), so they can be taken again the same way:

`home` · `search` · `link` · `library` · `downloads` · `now-playing` · `queue` · `connect` · `settings` · `account`

`frontends/` holds each front-end's Home on the same Noctorium at the same time, opened by Noctorium from noctorium-frontend-builds' release (0.73.0): `rust-home.png`, `winui-home.png`, `electron-home.png`, `tauri-home.png`.

On each of those four, Play and then Pause pressed inside the front-end (through UI Automation) played and paused Noctorium, read back over the wire.

## Differences seen on Home (2026-12-21)

- **WinUI and Rust** had no mood chips under the service filters; added (the shots here have them).
- **Rust** said "Good night" at night where the app says "Still up", and changed greeting an hour early; fixed with the moods.
- **Tauri** stayed on "Waiting for Noctorium…": the app granted its window no capabilities, so Tauri refused its event listener, and the first parts could be cleared before the screens asked for them. Both fixed; its sidebar also showed the classic mark (now the App icon setting's), left out Noctorium's own playlists, and Tauri and GTK had five of the nine service filters. All fixed.
- **Electron** adds Together to the sidebar and a help button beside Your year, which the app has elsewhere.
- **GTK** runs only on Linux and was not opened here: it is built and tested in CI.
- None of the front-ends shows the app's **Your year** button or the account picture on Home, except Electron's Your year.
