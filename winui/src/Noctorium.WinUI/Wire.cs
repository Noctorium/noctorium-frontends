// Noctorium's wire, as C# types: the parts it sends its front-ends (Noctorium-Base's web/WIRE.md, the W… classes of
// its Wire.kt) and the State they add up to. Missing fields keep their defaults and unknown ones are skipped, so a
// newer Noctorium never breaks this front-end. Nothing here knows about windows: the tests read it on its own.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;

namespace Noctorium.WinUI;

public sealed class Artist
{
    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string Provider { get; set; } = "";
}

public sealed class Album
{
    public string Id { get; set; } = "";
    public string Title { get; set; } = "";
    public List<Artist> Artists { get; set; } = [];
    public string Provider { get; set; } = "";
    public string? ArtworkUrl { get; set; }
}

/// <summary>A song. Commands that take a <c>track</c> get it back whole: the fields this does not know ride along in <see cref="Rest"/>.</summary>
public sealed class Track
{
    /// <summary>The queue key: what <c>jump</c>, <c>startAt</c> and the like refer to.</summary>
    public string Key { get; set; } = "";
    public string Provider { get; set; } = "";
    public string Id { get; set; } = "";
    public string Title { get; set; } = "";
    public List<Artist> Artists { get; set; } = [];
    public string ArtistLine { get; set; } = "";
    public Album? Album { get; set; }
    public long? DurationMs { get; set; }
    public string? ArtworkUrl { get; set; }
    public string SourceUrl { get; set; } = "";
    [JsonExtensionData] public Dictionary<string, JsonElement>? Rest { get; set; }
}

public sealed class Playlist
{
    /// <summary>What the playlist commands take.</summary>
    public string Key { get; set; } = "";
    public string Id { get; set; } = "";
    public string Title { get; set; } = "";
    public string Provider { get; set; } = "";
    public string? OwnerName { get; set; }
    public string? ArtworkUrl { get; set; }
    public int? TrackCount { get; set; }
    public bool Editable { get; set; }
    public string? SourceUrl { get; set; }
    /// <summary>Only on the open playlist.</summary>
    public List<Track>? Tracks { get; set; }
    /// <summary>A service's own liked songs.</summary>
    public bool Liked { get; set; }
}

public sealed class LocalPlaylist
{
    public string Id { get; set; } = "";
    public string Title { get; set; } = "";
    public List<Track> Tracks { get; set; } = [];
    public string? ArtworkUrl { get; set; }
    public JsonElement? Smart { get; set; }
}

public sealed class Sleep
{
    public string Kind { get; set; } = "off";
    public long? RemainingMs { get; set; }
}

public sealed class Playback
{
    /// <summary>idle, resolving, playing, paused, error…</summary>
    public string Status { get; set; } = "idle";
    public Track? Track { get; set; }
    public string? Error { get; set; }
    public double Volume { get; set; }
    public long PositionMs { get; set; }
    public long DurationMs { get; set; }
    public bool Muted { get; set; }
    public bool Boost { get; set; }
    public string Output { get; set; } = "";
    public Sleep Sleep { get; set; } = new();
    public bool StopAfterCurrent { get; set; }
    /// <summary>When Noctorium measured <see cref="PositionMs"/>, in its milliseconds since 1970.</summary>
    public long At { get; set; }
}

public sealed class Queue
{
    public List<Track> Tracks { get; set; } = [];
    public int CurrentIndex { get; set; } = -1;
    public bool Shuffle { get; set; }
    /// <summary>off, all, one.</summary>
    public string Repeat { get; set; } = "off";
    public string? Origin { get; set; }
    public List<Track> Suggestions { get; set; } = [];
    public string? SuggestionsFrom { get; set; }
    public bool HasNext { get; set; }
    public string Autoplay { get; set; } = "";
    /// <summary>The radio playing, as "Focus radio": which mood chip on Home is on.</summary>
    public string? Radio { get; set; }
}

public sealed class Section
{
    public string Id { get; set; } = "";
    public string Title { get; set; } = "";
    public string? Subtitle { get; set; }
    public string Provider { get; set; } = "";
    public List<Track> Tracks { get; set; } = [];
    public List<Playlist> Playlists { get; set; } = [];
}

public sealed class Home
{
    public List<Section> Sections { get; set; } = [];
    public bool Loading { get; set; }
    /// <summary>Jump back in.</summary>
    public List<Track> Recent { get; set; } = [];
    public List<Track> Pinned { get; set; } = [];
    public string? Error { get; set; }
    public string Filter { get; set; } = "all";
}

public sealed class Search
{
    public string Query { get; set; } = "";
    public string Mode { get; set; } = "";
    public bool Loading { get; set; }
    public List<Track> Tracks { get; set; } = [];
    public List<Playlist> Playlists { get; set; } = [];
    public List<Album> Albums { get; set; } = [];
    public List<Artist> Artists { get; set; } = [];
    public string Kind { get; set; } = "MUSIC";
}

public sealed class ArtistRow
{
    public string Title { get; set; } = "";
    public List<Playlist> Playlists { get; set; } = [];
}

public sealed class ArtistPage
{
    public string Name { get; set; } = "";
    public string Provider { get; set; } = "";
    public string? Picture { get; set; }
    public string? About { get; set; }
    public string? Followers { get; set; }
    public string? PageUrl { get; set; }
    /// <summary>How many of the open page's first songs are their most played.</summary>
    public int Popular { get; set; }
    public List<ArtistRow> Rows { get; set; } = [];
}

public sealed class Library
{
    /// <summary>In the Library's order: pinned first, then by when last played.</summary>
    public List<Playlist> Playlists { get; set; } = [];
    public List<LocalPlaylist> Local { get; set; } = [];
    public bool Loading { get; set; }
    public bool Loaded { get; set; }
    public string? Error { get; set; }
    public Playlist? Open { get; set; }
    public LocalPlaylist? OpenLocal { get; set; }
    public bool OpenLoading { get; set; }
    public string? OpenError { get; set; }
    public ArtistPage? Artist { get; set; }
    /// <summary><c>local:&lt;id&gt;</c> for Noctorium's own playlists, <see cref="Playlist.Key"/> for a service's.</summary>
    public List<string> Pinned { get; set; } = [];
}

public sealed class Likes
{
    public List<string> Keys { get; set; } = [];
}

public sealed class Line
{
    public string Text { get; set; } = "";
    public long? StartMs { get; set; }
}

public sealed class LyricsSource
{
    public string Provider { get; set; } = "";
    public string Name { get; set; } = "";
    public string Status { get; set; } = "";
    public bool Synced { get; set; }
    public List<Line> Lines { get; set; } = [];
    public string? Attribution { get; set; }
    public string? Message { get; set; }
}

public sealed class Lyrics
{
    public string? TrackKey { get; set; }
    public bool Loading { get; set; }
    public List<LyricsSource> Sources { get; set; } = [];
    public string? Selected { get; set; }
    public string? Error { get; set; }

    /// <summary>The source shown: the chosen one, else the first that found any.</summary>
    public LyricsSource? Shown =>
        Sources.FirstOrDefault(s => s.Provider == Selected) ?? Sources.FirstOrDefault(s => s.Lines.Count > 0);
}

/// <summary>The theme's colours, as #rrggbb.</summary>
public sealed class Colours
{
    public string Name { get; set; } = "";
    public string Title { get; set; } = "";
    public string Background { get; set; } = "#000000";
    public string Panel { get; set; } = "#07050a";
    public string Card { get; set; } = "#15101c";
    public string Text { get; set; } = "#f8f4ff";
    public string Subtext { get; set; } = "#cfc5da";
    public string Accent { get; set; } = "#b47cff";
    public string? OnAccent { get; set; }
    public bool Light { get; set; }
}

/// <summary>A named choice the settings list: a theme's look, an icon set, a Home layout.</summary>
public sealed class Choice
{
    public string Name { get; set; } = "";
    public string Title { get; set; } = "";
    public string? Description { get; set; }
}

/// <summary>The settings this draws by; every other one is read from the raw part.</summary>
public sealed class Settings
{
    public string Theme { get; set; } = "";
    public List<Colours> Themes { get; set; } = [];
    /// <summary>The colours in force, the cover's accent included.</summary>
    public Colours Colours { get; set; } = new();
    public string Accent { get; set; } = "";
    public List<string> Accents { get; set; } = [];
    public string ProgressBarStyle { get; set; } = "";
    public List<Choice> ProgressBarStyles { get; set; } = [];
    public string IconSet { get; set; } = "";
    public List<Choice> IconSets { get; set; } = [];
    public string HomeLayout { get; set; } = "";
    public List<Choice> HomeLayouts { get; set; } = [];
    public string AppIconStyle { get; set; } = "";
    public double PlaybackSpeed { get; set; } = 1;
    public int Crossfade { get; set; }
    public string Version { get; set; } = "";
    /// <summary>Served by the desktop app to its front-ends.</summary>
    public bool DesktopApp { get; set; }
    public string PlayerBarStyle { get; set; } = "";
}

public sealed class Download
{
    public Track Track { get; set; } = new();
    public long Bytes { get; set; }
    public long At { get; set; }
}

public sealed class Job
{
    public Track Track { get; set; } = new();
    public string Stage { get; set; } = "";
    public double Progress { get; set; }
    public string? Detail { get; set; }
}

public sealed class Downloads
{
    public List<Download> Entries { get; set; } = [];
    public List<Job> Active { get; set; } = [];
    public string? Message { get; set; }
}

public sealed class Peer
{
    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string Kind { get; set; } = "";
}

/// <summary>Noctorium Connect: the devices this one can play on.</summary>
public sealed class Connect
{
    public bool Available { get; set; }
    public bool Enabled { get; set; }
    public string ThisDevice { get; set; } = "";
    public List<Peer> Devices { get; set; } = [];
    public Peer? Target { get; set; }
    public string? ControlledBy { get; set; }
    public bool Busy { get; set; }
}

public sealed class LinkPart
{
    /// <summary>idle, opening, done, failed.</summary>
    public string Status { get; set; } = "idle";
    public string? Message { get; set; }
    public int TrackCount { get; set; }
}

/// <summary>What Noctorium said: one message of the wire.</summary>
public abstract record News
{
    /// <summary>One part of its state, by name, whole.</summary>
    public sealed record Part(string Name, JsonElement Data) : News;
    /// <summary>Something to show for a moment, and whether it went wrong.</summary>
    public sealed record Notice(string Text, bool Error) : News;
    /// <summary>Open this address in the browser.</summary>
    public sealed record Open(string Url) : News;
    /// <summary>Put this on the clipboard.</summary>
    public sealed record Copy(string Text) : News;
    /// <summary>The connection went; it is made again until Noctorium is back.</summary>
    public sealed record Lost : News;

    /// <summary>What one message from Noctorium says, if it is anything a front-end shows.</summary>
    public static News? Read(string text)
    {
        try
        {
            using var document = JsonDocument.Parse(text);
            var message = document.RootElement;
            string? Field(string name) => message.TryGetProperty(name, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
            return Field("kind") switch
            {
                "part" when Field("name") is { } name && message.TryGetProperty("data", out var data) => new Part(name, data.Clone()),
                "notice" when Field("text") is { } said => new Notice(said, Field("tone") is "bad" or "error"),
                "reply" when Field("error") is { } error => new Notice(error, true),
                "open" when Field("url") is { } url => new Open(url),
                "copy" when Field("text") is { } copied => new Copy(copied),
                _ => null,
            };
        }
        catch (JsonException) { return null; }
    }
}

/// <summary>Everything Noctorium has said, as the parts' types; every part also kept as it came, in <see cref="Raw"/>.</summary>
public sealed class State
{
    public static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web)
    {
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
        NumberHandling = JsonNumberHandling.AllowReadingFromString,
    };

    public bool Connected { get; private set; }
    public Playback Playback { get; private set; } = new();
    public Queue Queue { get; private set; } = new();
    public Home Home { get; private set; } = new();
    public Search Search { get; private set; } = new();
    public Library Library { get; private set; } = new();
    public Likes Likes { get; private set; } = new();
    public Lyrics Lyrics { get; private set; } = new();
    public Settings Settings { get; private set; } = new();
    public Downloads Downloads { get; private set; } = new();
    public Connect Connect { get; private set; } = new();
    public LinkPart Link { get; private set; } = new();
    public Dictionary<string, JsonElement> Raw { get; } = [];
    /// <summary>This computer's clock when <see cref="Playback"/> came, to move its position on between messages.</summary>
    private DateTime playbackCame;

    /// <summary>A part read as its type; one that does not read is its default rather than an error on screen.</summary>
    public static T ReadPart<T>(JsonElement data) where T : new()
    {
        try { return data.Deserialize<T>(Json) ?? new T(); }
        catch (JsonException) { return new T(); }
    }

    /// <summary>Takes in what Noctorium said; returns the part's name when one changed, "" when it was lost.</summary>
    public string? Apply(News news)
    {
        switch (news)
        {
            case News.Part(var name, var data):
                Connected = true;
                switch (name)
                {
                    case "playback": Playback = ReadPart<Playback>(data); playbackCame = DateTime.UtcNow; break;
                    case "queue": Queue = ReadPart<Queue>(data); break;
                    case "home": Home = ReadPart<Home>(data); break;
                    case "search": Search = ReadPart<Search>(data); break;
                    case "library": Library = ReadPart<Library>(data); break;
                    case "likes": Likes = ReadPart<Likes>(data); break;
                    case "lyrics": Lyrics = ReadPart<Lyrics>(data); break;
                    case "settings": Settings = ReadPart<Settings>(data); break;
                    case "downloads": Downloads = ReadPart<Downloads>(data); break;
                    case "connect": Connect = ReadPart<Connect>(data); break;
                    case "link": Link = ReadPart<LinkPart>(data); break;
                }
                Raw[name] = data;
                return name;
            case News.Lost:
                var was = Connected;
                Connected = false;
                Playback = new(); Queue = new(); Home = new(); Search = new(); Library = new(); Likes = new();
                Lyrics = new(); Downloads = new(); Connect = new(); Link = new();
                Raw.Clear();
                return was ? "" : null;
        }
        return null;
    }

    /// <summary>Where the song is now: the position Noctorium said, moved on by the time since, while it plays.</summary>
    public long PositionMs
    {
        get
        {
            var said = Playback.PositionMs;
            if (Playback.Status != "playing") return said;
            var moved = said + (long)(DateTime.UtcNow - playbackCame).TotalMilliseconds;
            return Playback.DurationMs > 0 ? Math.Min(moved, Playback.DurationMs) : moved;
        }
    }

    /// <summary>The song the player bar shows: the one playing, or while idle the queue's current one.</summary>
    public Track? Current =>
        Playback.Track ?? (Queue.CurrentIndex >= 0 && Queue.CurrentIndex < Queue.Tracks.Count ? Queue.Tracks[Queue.CurrentIndex] : null);

    /// <summary>Whether this song is liked, by the key Noctorium keeps for it.</summary>
    public bool IsLiked(Track track) => LikeKey(track.Provider, track.Id) is { } key && Likes.Keys.Contains(key);

    /// <summary>The playlists for the rail, as the app lists them: pinned first, then each service's liked songs, then the rest.</summary>
    public IEnumerable<Playlist> RailPlaylists =>
        Library.Playlists.OrderBy(p => Library.Pinned.Contains(p.Key) ? 0 : p.Liked ? 1 : 2);

    /// <summary>A bool setting from the raw part, for the switches the types leave out.</summary>
    public bool Setting(string name) =>
        Raw.TryGetValue("settings", out var s) && s.TryGetProperty(name, out var v) && v.ValueKind == JsonValueKind.True;

    /// <summary>The key a like is kept under, as Base's likeKeyOf.</summary>
    public static string? LikeKey(string provider, string id)
    {
        var prefix = provider switch
        {
            "YOUTUBE_MUSIC" or "YOUTUBE_VIDEO" => "yt",
            "SOUNDCLOUD" => "sc",
            "SPOTIFY" => "spotify",
            "BANDCAMP" => "bc",
            "VK" => "vk",
            "APPLE_MUSIC" => "am",
            "DEEZER" => "dz",
            "TIDAL" => "td",
            "LOCAL" => "local",
            "RADIO" => "radio",
            _ => null,
        };
        return prefix is null ? null : $"{prefix}:{id}";
    }

    /// <summary>Home's greeting by this computer's hour, as the Kotlin app's greeting().</summary>
    public static string Greeting(int hour) => hour switch
    {
        >= 5 and <= 11 => "Good morning",
        >= 12 and <= 17 => "Good afternoon",
        >= 18 and <= 22 => "Good evening",
        _ => "Still up",
    };

    /// <summary>A service's name as people say it.</summary>
    public static string ServiceName(string provider) => provider switch
    {
        "YOUTUBE_MUSIC" => "YouTube Music",
        "YOUTUBE_VIDEO" => "YouTube",
        "SOUNDCLOUD" => "SoundCloud",
        "SPOTIFY" => "Spotify",
        "BANDCAMP" => "Bandcamp",
        "VK" => "VK",
        "APPLE_MUSIC" => "Apple Music",
        "DEEZER" => "Deezer",
        "TIDAL" => "Tidal",
        "LOCAL" => "This computer",
        "RADIO" => "Radio",
        "NOCTORIUM" => "Noctorium",
        _ => TitleCase(provider),
    };

    /// <summary>TWO_TONE → Two tone.</summary>
    public static string TitleCase(string name)
    {
        var words = name.Replace('_', ' ').ToLowerInvariant();
        return words.Length == 0 ? "" : char.ToUpperInvariant(words[0]) + words[1..];
    }

    /// <summary>3:07, or 1:02:03.</summary>
    public static string Time(long ms)
    {
        var t = TimeSpan.FromMilliseconds(Math.Max(0, ms));
        return t.TotalHours >= 1 ? $"{(int)t.TotalHours}:{t.Minutes:00}:{t.Seconds:00}" : $"{t.Minutes}:{t.Seconds:00}";
    }

    /// <summary>The line of synced lyrics being sung: the last whose start has come.</summary>
    public static int LineNow(IReadOnlyList<Line> lines, long position)
    {
        var now = -1;
        for (var i = 0; i < lines.Count; i++)
            if (lines[i].StartMs is { } start && start <= position) now = i;
        return now;
    }

    /// <summary>A command as the wire takes it: {"type": …, fields…}.</summary>
    public static JsonObject Command(string type, object? fields = null)
    {
        var command = fields is null ? new JsonObject() : JsonSerializer.SerializeToNode(fields, Json)!.AsObject();
        command["type"] = type;
        return command;
    }
}
