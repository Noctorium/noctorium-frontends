# Noctorium Rust as a front-end: what is not here yet

Noctorium opens this window with the address of its player page in `NOCTORIUM_ADDRESS`; everything comes over
that connection, as `web/WIRE.md` in Noctorium-Base describes it. Nothing plays here and nothing is kept
here. What follows is what the Kotlin app has and this window does not draw yet.

## Not drawn yet

- **Looks**: one player bar (Inline) and one Now playing layout (cover beside a panel of Up next and lyrics).
  The Kotlin app's other bars, seek bars, Now playing layouts and volume looks are not drawn; the colours and
  the icon set are.
- **Typeface**: always Inter: the connection does not carry Noctorium's typeface yet.
- **Search kinds**: Music, Playlists and Artists. Moods, radio, Users and lyrics search are Noctorium's own.
- **Settings**: theme, accent, icons, seek bar, Home's layout, a few playback switches, speed and crossfade.
  The rest (sign-ins, scrobbling, Discord, lyrics sources, sound, start-up) opens in Noctorium with
  **Open in Noctorium**.
- **Profile, history, people, the sleep timer, Song Find and the overlay** are Noctorium's alone.

## Checked against a test Noctorium, and what was not

The live test (`tests/live.rs`) played, sought, queued from a song's menu, reordered the queue, searched and
played, opened an artist page and Now playing with synced lyrics, made a Noctorium playlist, added a song to
it and opened it. **Liked songs** were not: the test Noctorium had no service signed in, so the cards were
drawn from the fixtures only.

## Found on the way

- `/api/cover` serves the playing song's cover whatever `url` asks for (0.70.0), so this window loads a
  song's `https` artwork itself and asks `/api/cover` only for anything else.
