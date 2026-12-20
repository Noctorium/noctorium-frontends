// The wire's parts read against Noctorium-Base's web/fixtures (copied into fixtures/ here): each one strictly as its
// type, so a field that no longer reads fails here rather than showing a default in the window.

using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Text.Json.Nodes;
using Noctorium.WinUI;
using Xunit;

public class FixtureTests
{
    private static JsonElement Fixture(string name) =>
        JsonDocument.Parse(File.ReadAllText(Path.Combine(System.AppContext.BaseDirectory, "fixtures", name + ".json"))).RootElement.Clone();

    private static T Strictly<T>(string name) => Fixture(name).Deserialize<T>(State.Json)!;

    private static News.Part Part(string name) => new(name, Fixture(name));

    [Fact]
    public void EveryFixtureReadsAsItsType()
    {
        Assert.Equal("idle", Strictly<Playback>("playback").Status);
        var queue = Strictly<Queue>("queue");
        Assert.Equal("Awake", queue.Tracks[0].Title);
        Assert.Equal("Tycho", queue.Tracks[0].Artists[0].Name);
        Assert.Equal(283000, queue.Tracks[0].DurationMs);
        var home = Strictly<Home>("home");
        Assert.NotEmpty(home.Sections);
        Assert.NotEmpty(home.Recent);
        Strictly<Search>("search");
        var library = Strictly<Library>("library");
        Assert.NotEmpty(library.Playlists);
        Assert.NotEmpty(library.Open!.Tracks!);
        Assert.Equal(JsonValueKind.Object, library.Local.Single(l => l.Title == "Everything").Smart?.ValueKind);
        Strictly<Likes>("likes");
        Strictly<Lyrics>("lyrics");
        var settings = Strictly<Settings>("settings");
        Assert.StartsWith("#", settings.Colours.Background);
        Assert.StartsWith("#", settings.Colours.Accent);
        Assert.Equal(settings.Theme, settings.Colours.Name);
        Assert.NotEmpty(settings.Themes);
        Assert.NotEmpty(settings.IconSets);
        Assert.True(settings.DesktopApp);
        Strictly<Downloads>("downloads");
        Assert.Equal("Noctorium", Strictly<Connect>("connect").ThisDevice);
        Assert.Equal("idle", Strictly<LinkPart>("link").Status);
    }

    [Fact]
    public void TheStateIsWhatThePartsSaid()
    {
        var state = new State();
        foreach (var name in new[] { "playback", "queue", "home", "library", "settings", "likes", "lyrics", "downloads", "connect", "link", "search" })
            Assert.Equal(name, state.Apply(Part(name)));
        Assert.True(state.Connected);
        Assert.Equal("Awake", state.Current!.Title);
        Assert.Equal("NOCTORIUM_NIGHT", state.Settings.Colours.Name);
        Assert.True(state.Setting("autoplay"));
        Assert.True(state.Raw.ContainsKey("home"));
        Assert.Equal("", state.Apply(new News.Lost()));
        Assert.False(state.Connected);
        Assert.Empty(state.Queue.Tracks);
        Assert.Null(state.Apply(new News.Lost()));
    }

    [Fact]
    public void ASongGoesBackWhole()
    {
        // Fields this does not know ride along, so Noctorium gets back the song it sent.
        var sent = JsonNode.Parse("""{"key":"YOUTUBE_MUSIC:x","provider":"YOUTUBE_MUSIC","id":"x","title":"T","artists":[],"artistLine":"A","sourceUrl":"u","explicit":true,"videoId":"x"}""")!;
        var track = sent.Deserialize<Track>(State.Json)!;
        var command = State.Command("playNext", new { track });
        Assert.Equal("playNext", (string)command["type"]!);
        Assert.True((bool)command["track"]!["explicit"]!);
        Assert.Equal("x", (string)command["track"]!["videoId"]!);
        Assert.Null(command["track"]!["album"]);
    }

    [Fact]
    public void MessagesAreReadByKind()
    {
        Assert.Equal("queue", Assert.IsType<News.Part>(News.Read("""{"kind":"part","name":"queue","data":{"tracks":[]}}""")).Name);
        Assert.Equal(new News.Notice("Nope", true), News.Read("""{"kind":"reply","id":3,"error":"Nope"}"""));
        Assert.Null(News.Read("""{"kind":"reply","id":3}"""));
        Assert.Equal(new News.Notice("Saved", false), News.Read("""{"kind":"notice","text":"Saved","tone":"normal"}"""));
        Assert.Equal(new News.Open("https://x.org"), News.Read("""{"kind":"open","url":"https://x.org"}"""));
        Assert.Equal(new News.Copy("t"), News.Read("""{"kind":"copy","text":"t"}"""));
        Assert.Null(News.Read("""{"kind":"audio","command":"play"}"""));
        Assert.Null(News.Read("not json"));
    }

    [Fact]
    public void APartThatDoesNotReadIsItsDefault()
    {
        var state = new State();
        state.Apply(News.Read("""{"kind":"part","name":"queue","data":{"tracks":"nonsense"}}""")!);
        Assert.Empty(state.Queue.Tracks);
    }

    [Theory]
    [InlineData(5, "Good morning")]
    [InlineData(11, "Good morning")]
    [InlineData(12, "Good afternoon")]
    [InlineData(17, "Good afternoon")]
    [InlineData(18, "Good evening")]
    [InlineData(22, "Good evening")]
    [InlineData(23, "Still up")]
    [InlineData(4, "Still up")]
    public void TheGreetingIsTheKotlinAppsByTheHour(int hour, string greeting) => Assert.Equal(greeting, State.Greeting(hour));

    [Fact]
    public void TheRailListsPinsThenLikedSongsThenTheRest()
    {
        var state = new State();
        state.Apply(new News.Part("library", JsonDocument.Parse("""
            {"playlists":[{"key":"a","title":"A"},{"key":"b","title":"B","liked":true},{"key":"c","title":"C"}],"pinned":["c"]}
            """).RootElement.Clone()));
        Assert.Equal(new[] { "c", "b", "a" }, state.RailPlaylists.Select(p => p.Key));
    }

    [Fact]
    public void LikesAndLyricsAndTimes()
    {
        Assert.Equal("yt:x", State.LikeKey("YOUTUBE_VIDEO", "x"));
        Assert.Null(State.LikeKey("NOPE", "x"));
        var lines = new List<Line> { new() { StartMs = 0 }, new() { StartMs = 1000 }, new() { StartMs = 5000 } };
        Assert.Equal(1, State.LineNow(lines, 4999));
        Assert.Equal(-1, State.LineNow([new() { StartMs = 10 }], 5));
        Assert.Equal("3:07", State.Time(187_000));
        Assert.Equal("1:02:03", State.Time(3_723_000));
        Assert.Equal("Two tone", State.TitleCase("TWO_TONE"));
    }
}
