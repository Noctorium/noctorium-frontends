# Noctorium WinUI

A front-end of Noctorium, drawn natively in WinUI 3: Noctorium's screens as real Windows controls on a Mica window,
in the order, layout and colours of the Kotlin desktop app. No web page and no WebView2. It is not installed on its own:
Noctorium downloads it from **Settings › Front end**, for the same version as itself, and opens it from there.

## How it works

1. **Noctorium is the engine.** It plays the music and keeps the sign-ins, the library and the queue. When it opens
   this front-end it serves its connection on this computer only (127.0.0.1), behind a key, and passes the address in
   `NOCTORIUM_ADDRESS`.
2. **This window draws what Noctorium says.** It connects to `ws://127.0.0.1:<port>/api/live` with the key, takes in
   the state's parts (playback, queue, home, library, settings…) and draws them; its buttons send Noctorium's commands
   back. The contract is Noctorium-Base's `web/WIRE.md`. Covers come through Noctorium's `/api/cover`, so the window
   reaches nothing but this computer. If the connection drops, it connects again by itself.
3. **Started any other way**, it says to open it from Noctorium's Settings › Front end; an address that is not on this
   computer is refused.
4. **Noctorium waits in the tray** while this is open, and its window comes back when this closes.

## What it shows

- **The rail**: Noctorium's name and mark; Home, Search, Paste link, Library, Downloads; *Playing*: Now playing,
  Queue, Connect; *Playlists*, pinned first, then liked songs; Settings at the foot.
- **Home**: the greeting by the hour, the service chips, *Pinned*, *Jump back in* and each service's shelves.
- **Search** by kind and service, **Paste link**, **Library** (liked songs as wide cards, then Noctorium's and the
  services' playlists, pins first), a playlist's page, liked songs, an artist's page.
- **Now playing**, side by side: the cover and the controls on the left, *Up next* or the lyrics (synced ones lit
  as they are sung) on the right.
- **The player bar** along the foot (the Kotlin app's Inline bar), **Queue**, **Connect** and **Downloads**.
- **Settings**: the theme, accent, icons, seek bar, Home layout, app icon and the playback switches the wire carries,
  and **Open in Noctorium** for everything else (sign-ins, scrobbling, Discord…), which brings up Noctorium's own
  window at its Settings.
- A song's menu (right-click, or ⋯): play next, add to queue, like, go to its artist, radio, add to a playlist, pin
  to Home, download, copy its link.
- **The mini player**: the bar's button makes the window small and always on top.

## Around the window

- **The tray icon.** Click it to bring the window back. Its menu plays, pauses and skips, shows the song playing as
  its tooltip, and quits. **Keep playing when the window is closed** turns the tray off for closing, so closing
  quits.
- **Start with Windows**, from the tray's menu or Settings. It starts in the tray, without the window.
- **One at a time.** Opening Noctorium WinUI again brings back the window of the one running.
- **Windows' media controls and the media keys.** The song, its artist and artwork show in Windows' media overlay and
  on the lock screen, and the keyboard's play, pause, next and previous keys work.

The window's own settings are kept under `HKEY_CURRENT_USER\Software\Noctorium\WinUI`, and starting with Windows in
the usual `Run` key. Sign-ins and every other setting are Noctorium's own.

## Running and building

You need the .NET 8 SDK. CI (`.github/workflows/ci.yml`) tests and publishes it on Windows.

```powershell
dotnet test tests/Noctorium.WinUI.Tests            # the wire against Noctorium's fixtures, the connection, the addresses
$env:NOCTORIUM_ADDRESS = 'http://127.0.0.1:7320/?key=…'   # a running Noctorium's address
dotnet run --project src/Noctorium.WinUI -r win-x64  # run it
dotnet publish src/Noctorium.WinUI -c Release -r win-x64 -o out   # the folder to ship
```

`tests/Noctorium.WinUI.Tests/fixtures` is a copy of Noctorium-Base's `web/fixtures`: copy them again when the wire
changes.

## License

GPL-3.0, as the rest of Noctorium.
