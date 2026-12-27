"""A stand-in for Noctorium: the wire with a made-up library, for pictures of a front-end where Noctorium does not run.

    python3 client/tests/noctorium.py <Noctorium-Base>/web/fixtures [port]

The parts are Base's fixtures with songs, covers and words invented here. Commands are answered and otherwise ignored.
It listens on 127.0.0.1 only. Needs the `websockets` package.
"""
import asyncio
import colorsys
import http
import json
import os
import pathlib
import struct
import sys
import time
import urllib.parse
import zlib

import websockets.legacy.server as server

# How many songs an open playlist has, to see how long lists are drawn; none is open otherwise.
LONG = int(os.environ.get("NOCTORIUM_LONG", "0"))
# Where the covers are said to be: a service's own address, or a path for a front-end that would fetch those itself.
COVERS = os.environ.get("NOCTORIUM_COVERS", "https://covers.test/")
SONGS = [
    ("Paper Lanterns", "Harbour Lights"), ("Slow Orbit", "Mira Vale"), ("Glass Weather", "North Window"),
    ("A Longer Name Than Most Songs Have, Which Runs Over", "The Quiet Division"), ("Low Tide", "Harbour Lights"),
    ("Copper Sky", "Ada Fenn"), ("Night Bus Home", "Mira Vale"), ("Static Bloom", "Kestrel"),
    ("Half a Mile", "Ada Fenn"), ("Winter Engine", "North Window"), ("Soft Machines", "Kestrel"), ("Last Light", "Harbour Lights"),
]
WORDS = [
    "The first line of a made-up song", "The second one a little longer than the first", "Here is the third", "And here the fourth begins",
    "This one is sung as the picture is taken", "The next is waiting for its turn", "A seventh line to scroll to", "And one more after that", "The last of them",
]


def song(i):
    title, artist = SONGS[i % len(SONGS)]
    return {
        "key": f"YOUTUBE_MUSIC:s{i}", "provider": "YOUTUBE_MUSIC", "id": f"s{i}", "title": title, "artistLine": artist,
        "artists": [{"id": artist, "name": artist, "provider": "YOUTUBE_MUSIC"}], "durationMs": 180_000 + i * 7_000,
        "artworkUrl": f"{COVERS}{i}.png", "sourceUrl": f"https://music.youtube.com/watch?v=s{i}",
    }


def playlist(i, title):
    return {
        "key": f"YOUTUBE_MUSIC:p{i}", "id": f"p{i}", "title": title, "provider": "YOUTUBE_MUSIC", "ownerName": "You",
        "trackCount": 12, "editable": True, "liked": i == 0, "artworkUrl": f"{COVERS}{i + 20}.png",
    }


def parts(fixtures):
    state = {f.stem: json.loads(f.read_text("utf-8")) for f in pathlib.Path(fixtures).glob("*.json")}
    songs = [song(i) for i in range(12)]
    lists = [playlist(0, "Liked songs"), playlist(1, "Evening walk"), playlist(2, "Loud ones"), playlist(3, "For the train")]
    state["playback"].update(status="playing", track=songs[1], positionMs=42_000, durationMs=songs[1]["durationMs"], at=int(time.time() * 1000))
    state["queue"].update(tracks=songs, currentIndex=1, hasNext=True)
    state["home"].update(loading=False, error=None, recent=songs, pinned=[], sections=[
        {"id": "a", "title": "Made for the evening", "subtitle": "Fresh on YouTube Music", "provider": "YOUTUBE_MUSIC", "tracks": songs[4:], "playlists": []},
        {"id": "b", "title": "Your playlists", "provider": "YOUTUBE_MUSIC", "tracks": [], "playlists": lists},
    ])
    state["search"].update(query="light", loading=False, tracks=songs[:8], playlists=lists[1:])
    state["library"].update(playlists=lists, loading=False, loaded=True, error=None, local=[{"id": "mine", "title": "Mine", "tracks": songs[:5]}])
    state["library"]["local"].append({"id": "smart", "title": "On repeat", "tracks": [], "smart": {"rules": [{"kind": "PLAYED_AT_LEAST", "number": 3}]}})
    if LONG:
        state["library"]["openLocal"] = {"id": "long", "title": "A long one", "tracks": [song(i) for i in range(LONG)]}
    state["account"].update(signedIn=True, name="Robin Vale", username="robin", avatar=f"{COVERS}40.png", streams=4210, hours=231.4, friends=2, followers=3, following=2)
    people = [
        {"username": f"listener{i}", "name": name, "avatar": f"{COVERS}{50 + i}.png" if i else None, "following": i < 2, "followsYou": i != 1, "friends": i == 0,
         "line": f"@listener{i} · {line}", "followLabel": label, "about": "Mostly late at night."}
        for i, (name, line, label) in enumerate([("Sam Hollow", "Friends", "Following"), ("Kit Marlow", "You follow them", "Following"), ("Ash Penn", "Follows you", "Follow back")])
    ]
    playing = {"title": songs[4]["title"], "artist": songs[4]["artistLine"], "artworkUrl": songs[4]["artworkUrl"]}
    opened = {**people[0], "visible": True, "nowPlaying": playing, "recentPlays": [{"title": s["title"], "artist": s["artistLine"], "at": 0} for s in songs[5:8]]}
    state["people"].update(found=people[1:], opened=opened, nobody="")
    state["together"].update(
        code="NIGHT-42", link="https://noctorium.xyz/listen/NIGHT-42", isHost=True, everyone=True, party=True, partyLink="https://noctorium.xyz/party/NIGHT-42",
        members=[{"id": 1, "name": "Robin Vale", "host": True, "avatar": f"{COVERS}40.png"}, {"id": 2, "name": "Sam Hollow", "host": False}],
    )
    state["lyrics"] = {
        "trackKey": songs[1]["key"], "loading": False, "selected": "LRCLIB",
        "sources": [{"provider": "LRCLIB", "name": "LRCLIB", "status": "found", "synced": True,
                     "lines": [{"text": words, "startMs": 10_000 + i * 8_000} for i, words in enumerate(WORDS)]}],
    }
    return state


def cover(url):
    """A plain two-colour square of the picture's own hue."""
    hue = (zlib.crc32(url.encode()) % 360) / 360
    top, foot = ([int(c * 255) for c in colorsys.hsv_to_rgb(hue, 0.6, light)] for light in (0.85, 0.3))
    size = 240
    rows = b"".join(b"\0" + bytes(int(a + (b - a) * y / size) for a, b in zip(top, foot)) * size for y in range(size))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


async def request(path, _headers):
    address = urllib.parse.urlsplit(path)
    if address.path == "/api/live":
        return None
    if address.path == "/api/cover":
        picture = cover(urllib.parse.parse_qs(address.query).get("url", [""])[0])
        return http.HTTPStatus.OK, [("Content-Type", "image/png"), ("Content-Length", str(len(picture)))], picture
    return http.HTTPStatus.NOT_FOUND, [], b""


async def main(fixtures, port):
    async def live(socket):
        for name, data in parts(fixtures).items():
            await socket.send(json.dumps({"kind": "part", "name": name, "data": data}))
        async for message in socket:
            command = json.loads(message)
            print(json.dumps(command.get("command")), flush=True)
            await socket.send(json.dumps({"kind": "reply", "id": command.get("id")}))

    async with server.serve(live, "127.0.0.1", port, process_request=request, max_size=None):
        await asyncio.Future()


if __name__ == "__main__":
    asyncio.run(main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 7399))
