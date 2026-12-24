// The pages, in the Kotlin app's order and layout (NoctoriumApp.kt, NowPlayingLayouts.kt): Home, Search, Paste link,
// Library with its playlist, liked songs and artist pages, Downloads, Now playing, Queue, Connect and Settings. Each is
// drawn whole from the state when the part it shows changes.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Noctorium.WinUI;

public sealed partial class MainWindow
{
    private UIElement PageFor(Screen screen) => screen switch
    {
        Screen.Home => HomePage(),
        Screen.Search => SearchPage(),
        Screen.Link => LinkPage(),
        Screen.Library => LibraryPage(),
        Screen.Downloads => DownloadsPage(),
        Screen.NowPlaying => NowPlayingPage(),
        Screen.Queue => QueuePage(),
        Screen.Connect => ConnectPage(),
        Screen.Together => TogetherPage(),
        _ => SettingsPage(),
    };

    /// <summary>A page's top: its title, and buttons at the right.</summary>
    private Grid Top(string title, params UIElement[] buttons)
    {
        var top = new Grid { Margin = new Thickness(0, 28, 0, 12) };
        top.Children.Add(PageTitle(title));
        var right = Row(6, buttons);
        right.HorizontalAlignment = HorizontalAlignment.Right;
        top.Children.Add(right);
        return top;
    }

    /// <summary>A row of chips, scrolling sideways when the window is narrow.</summary>
    private static UIElement Wrap(IEnumerable<UIElement> items)
    {
        var panel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        foreach (var item in items) panel.Children.Add(item);
        return new ScrollViewer
        {
            Content = panel,
            HorizontalScrollMode = ScrollMode.Enabled,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Hidden,
            VerticalScrollMode = ScrollMode.Disabled,
        };
    }

    // ------------------------------------------------------------------------------------------------------- Home

    private static readonly (string Name, string Label)[] Filters =
    [
        ("all", "All"), ("YOUTUBE_MUSIC", "YouTube Music"), ("SOUNDCLOUD", "SoundCloud"), ("BANDCAMP", "Bandcamp"),
        ("SPOTIFY", "Spotify"), ("DEEZER", "Deezer"), ("TIDAL", "Tidal"), ("APPLE_MUSIC", "Apple Music"),
    ];

    private static readonly (string Name, string Label)[] Moods =
        [("FOCUS", "Focus"), ("GYM", "Gym"), ("CHILL", "Chill"), ("PARTY", "Party"), ("SLEEP", "Sleep"), ("SAD", "Sad"), ("HAPPY", "Happy")];

    /// <summary>The account's picture, which opens a choice of what Noctorium's own window shows of it.</summary>
    private Button AccountPicture()
    {
        string? picture = null;
        if (state.Raw.TryGetValue("account", out var account) && account.TryGetProperty("signedIn", out var signedIn) && signedIn.ValueKind == JsonValueKind.True
            && account.TryGetProperty("avatar", out var avatar)) picture = avatar.GetString();
        var menu = new MenuFlyout();
        foreach (var (text, page, glyph) in new[] { ("Account", "account", Glyph.Person), ("Year in review", "year", Glyph.Music) })
        {
            var item = new MenuFlyoutItem { Text = text, Icon = Icon(glyph) };
            item.Click += (_, _) => Send("showWindow", new { page });
            menu.Items.Add(item);
        }
        var button = Plain(Cover(picture, 36, round: true), () => { }, new Thickness(0));
        button.CornerRadius = new CornerRadius(18);
        button.Flyout = menu;
        return Named(button, "Your account");
    }

    /// <summary>Whether the Settings button is on Home, as it is until it is moved to the sidebar.</summary>
    private bool SettingsOnHome =>
        !state.Raw.TryGetValue("settings", out var s) || !s.TryGetProperty("settingsButton", out var place) || place.GetString() != "toolbar";

    private UIElement HomePage()
    {
        var home = state.Home;
        var page = Column();
        var buttons = new List<UIElement> { IconButton(Glyph.Refresh, "Refresh", () => Send("refreshHome")) };
        if (SettingsOnHome)
            buttons.Add(IconButton(Glyph.Settings, "Settings", () => Go(Screen.Settings)));
        // The year in review, through December as the app has it.
        if (DateTime.Now.Month == 12)
            buttons.Add(Chip("Your year", false, () => Send("showWindow", new { page = "year" })));
        buttons.Add(AccountPicture());
        page.Children.Add(Top(State.Greeting(DateTime.Now.Hour), buttons.ToArray()));
        var filter = home.Filter.Length == 0 ? "all" : home.Filter;
        page.Children.Add(Wrap(Filters.Select(f => (UIElement)Chip(f.Label, filter.Equals(f.Name, StringComparison.OrdinalIgnoreCase), () => Send("filter", new { filter = f.Name })))));
        // Mood radio, as Home has it in the app.
        page.Children.Add(Wrap(Moods.Select(m => (UIElement)Chip(m.Label, state.Queue.Radio == $"{m.Label} radio", () => Send("moodRadio", new { mood = m.Name })))).Also(w => ((FrameworkElement)w).Margin = new Thickness(0, 8, 0, 0)));
        if (home.Error is { } error) page.Children.Add(Words(error, 14, look.Accent, lines: 3).Also(t => t.Margin = new Thickness(0, 14, 0, 0)));
        if (home.Pinned.Count > 0) page.Children.Add(Shelf("Pinned", "Kept here by you", home.Pinned.Select(t => (UIElement)TrackCard(t, home.Pinned, "home"))));
        if (home.Recent.Count > 0) page.Children.Add(Shelf("Jump back in", "Where you left off", home.Recent.Select(t => (UIElement)TrackCard(t, home.Recent, "home"))));
        if (home.Loading && home.Sections.Count == 0)
            page.Children.Add(new ProgressRing { IsActive = true, Margin = new Thickness(0, 30, 0, 0), HorizontalAlignment = HorizontalAlignment.Left });
        else if (home.Sections.Count == 0 && home.Pinned.Count == 0 && home.Recent.Count == 0)
            page.Children.Add(Empty("Nothing here yet", "Sign in to a service in Noctorium, or search for something to play."));
        foreach (var section in home.Sections)
        {
            page.Children.Add(section.Playlists.Count > 0
                ? Shelf(section.Title, section.Subtitle, section.Playlists.Select(p => (UIElement)PlaylistCard(p)))
                : Shelf(section.Title, section.Subtitle, section.Tracks.Select(t => (UIElement)TrackCard(t, section.Tracks, "home"))));
        }
        return page;
    }

    // ----------------------------------------------------------------------------------------------------- Search

    private static readonly (string Name, string Label)[] Kinds = [("MUSIC", "Music"), ("PLAYLISTS", "Playlists"), ("ARTISTS", "Artists")];

    private static readonly (string Name, string Label)[] Modes =
    [
        ("HYBRID", "Hybrid"), ("SOUNDCLOUD", "SoundCloud"), ("YOUTUBE_MUSIC", "YouTube Music"), ("YOUTUBE_VIDEO", "YouTube Videos"),
        ("BANDCAMP", "Bandcamp"), ("SPOTIFY", "Spotify"), ("DEEZER", "Deezer"), ("TIDAL", "Tidal"), ("APPLE_MUSIC", "Apple Music"),
    ];

    // The boxes outlive their pages' redraws, so what is being typed keeps its place and the keyboard.
    private TextBox? searchBox, linkBox;
    private bool settingSearch;

    private TextBox Keep(TextBox box)
    {
        if (box.Parent is Panel parent) parent.Children.Remove(box);
        return box;
    }

    private UIElement SearchPage()
    {
        var found = state.Search;
        var kind = found.Kind.Length == 0 ? "MUSIC" : found.Kind;
        var page = Column();
        var top = Row(14, PageTitle("Search"));
        foreach (var (name, label) in Kinds) top.Children.Add(Chip(label, kind == name, () => Send("searchKind", new { kind = name })));
        top.Margin = new Thickness(0, 28, 0, 18);
        page.Children.Add(top);

        if (searchBox is null)
        {
            searchBox = new TextBox { MaxWidth = 820, HorizontalAlignment = HorizontalAlignment.Left, Width = 820, CornerRadius = new CornerRadius(16), Padding = new Thickness(14, 10, 14, 10) };
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(searchBox, "Search");
            searchBox.TextChanged += (_, _) => { if (!settingSearch) Send("search", new { query = searchBox.Text }); };
            searchBox.KeyDown += (_, e) =>
            {
                if (e.Key == Windows.System.VirtualKey.Enter && searchBox.Text.Trim().StartsWith("http", StringComparison.OrdinalIgnoreCase))
                    Send("openLink", new { text = searchBox.Text.Trim(), action = "PLAY" });
            };
        }
        var focused = searchBox.FocusState != FocusState.Unfocused;
        searchBox.PlaceholderText = kind switch
        {
            "PLAYLISTS" => "A playlist's name or a mood: “lofi”, “gym”, “90s hits”, or !ytm, !sc for one service",
            "ARTISTS" => "An artist's name, on every service or with !ytm, !sc, !sp, !bc, !am, !dz, !td for one",
            _ => "Artists, songs, albums and playlists, or !ytm, !sc, !sp, !bc, !am, !dz, !td for one service",
        };
        // What was searched is Noctorium's: the box takes its words when they come from elsewhere (the phone, the web page).
        if (searchBox.Text.Length == 0 && found.Query.Length > 0)
        {
            settingSearch = true;
            searchBox.Text = found.Query;
            settingSearch = false;
        }
        page.Children.Add(Keep(searchBox));
        if (focused) searchBox.Loaded += Refocus;
        var mode = found.Mode.Length == 0 ? "HYBRID" : found.Mode;
        page.Children.Add(Wrap(Modes.Select(m => (UIElement)Chip(m.Label, mode == m.Name, () => Send("searchMode", new { mode = m.Name })))).Also(w => ((FrameworkElement)w).Margin = new Thickness(0, 12, 0, 6)));
        if (found.Loading) page.Children.Add(new ProgressBar { IsIndeterminate = true, Margin = new Thickness(0, 6, 0, 0) });
        if (found.Query.Trim().Length == 0)
        {
            page.Children.Add(Empty($"Search {Modes.FirstOrDefault(m => m.Name == mode).Label ?? "everywhere"}", "Type above: Noctorium searches, and what it finds shows here."));
            return page;
        }
        var lists = found.Playlists.DistinctBy(p => p.Key).ToList();
        var from = "From " + string.Join(", ", lists.Select(p => State.ServiceName(p.Provider)).Distinct());
        if (kind is "PLAYLISTS" or "ARTISTS")
        {
            if (lists.Count == 0 && !found.Loading)
                page.Children.Add(Words(kind == "ARTISTS" ? "No artists by that name." : "No playlists by that name.", 14, look.Subtext).Also(t => t.Margin = new Thickness(0, 18, 0, 0)));
            else
            {
                page.Children.Add(Heading(kind == "ARTISTS" ? "Artists" : "Playlists", from));
                var grid = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal };
                foreach (var p in lists) grid.Children.Add(Card(p.ArtworkUrl, p.Title, PlaylistLine(p), () => OpenPlaylist(p.Key), round: kind == "ARTISTS"));
                page.Children.Add(grid);
            }
            return page;
        }
        if (lists.Count > 0)
            page.Children.Add(Shelf(found.Tracks.Count == 0 ? "Playlists" : "Albums and artists", from, lists.Select(p => (UIElement)PlaylistCard(p))));
        if (found.Tracks.Count == 0)
        {
            if (!found.Loading) page.Children.Add(Words("Nothing found.", 14, look.Subtext).Also(t => t.Margin = new Thickness(0, 18, 0, 0)));
            return page;
        }
        // By service, as the Hybrid search's answer is: each service's songs under its name.
        foreach (var provider in found.Tracks.Select(t => t.Provider).Distinct())
        {
            page.Children.Add(Heading($"Songs on {State.ServiceName(provider)}"));
            foreach (var track in found.Tracks.Where(t => t.Provider == provider))
                page.Children.Add(TrackRow(track, null, () => Play(track, found.Tracks, "search")));
        }
        return page;
    }

    private static void Refocus(object sender, RoutedEventArgs e)
    {
        var box = (TextBox)sender;
        box.Loaded -= Refocus;
        box.Focus(FocusState.Programmatic);
        box.SelectionStart = box.Text.Length;
    }

    // ------------------------------------------------------------------------------------------------- Paste link

    private UIElement LinkPage()
    {
        var page = Column();
        page.Children.Add(Top("Paste a link"));
        page.Children.Add(Words("A song, a playlist or an album from YouTube, SoundCloud, Spotify, Bandcamp and the rest: Noctorium opens it.", 14, look.Subtext, lines: 3));
        if (linkBox is null)
        {
            linkBox = new TextBox { PlaceholderText = "https://…", Width = 820, HorizontalAlignment = HorizontalAlignment.Left, CornerRadius = new CornerRadius(16), Padding = new Thickness(14, 10, 14, 10), Margin = new Thickness(0, 14, 0, 12) };
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(linkBox, "Link");
            linkBox.KeyDown += (_, e) => { if (e.Key == Windows.System.VirtualKey.Enter) OpenLink("PLAY"); };
        }
        var focused = linkBox.FocusState != FocusState.Unfocused;
        page.Children.Add(Keep(linkBox));
        if (focused) linkBox.Loaded += Refocus;
        page.Children.Add(Row(8,
            Primary("Play", () => OpenLink("PLAY"), Glyph.Play),
            Secondary("Add to queue", () => OpenLink("QUEUE"), Glyph.Queue),
            Secondary("Download", () => OpenLink("DOWNLOAD"), Glyph.Download),
            Secondary("Save to Library", () => OpenLink("SAVE"), Glyph.Library)));
        var link = state.Link;
        if (link.Status == "opening")
            page.Children.Add(Row(10, new ProgressRing { IsActive = true, Width = 18, Height = 18 }, Words("Opening…", 14, look.Subtext)).Also(r => r.Margin = new Thickness(0, 16, 0, 0)));
        else if (link.Status is "done" or "failed")
            page.Children.Add(Words(link.Message ?? $"{link.TrackCount} songs", 14, link.Status == "failed" ? look.Accent : look.Subtext, lines: 3).Also(t => t.Margin = new Thickness(0, 16, 0, 0)));
        return page;
    }

    private void OpenLink(string action)
    {
        var text = linkBox?.Text.Trim() ?? "";
        if (text.Length > 0) Send("openLink", new { text, action });
    }

    // ---------------------------------------------------------------------------------------------------- Library

    private UIElement LibraryPage()
    {
        var library = state.Library;
        if (library.Artist is { } artist && library.Open is { } songs) return ArtistDetail(artist, songs);
        if (library.OpenLocal is { } local) return LocalDetail(local);
        if (library.Open is { } open) return PlaylistDetail(open);
        if (library.OpenLoading) return Column(30, BackButton("closePlaylist"), new ProgressRing { IsActive = true, HorizontalAlignment = HorizontalAlignment.Left });

        var page = Column();
        page.Children.Add(Top("Your library",
            Secondary("New playlist", async () => { if (await Ask("New playlist", "The playlist's name", "Create") is { } title) Send("createPlaylist", new { title }); }, Glyph.Add),
            Secondary("Paste link", () => Go(Screen.Link), Glyph.Link),
            IconButton(Glyph.Refresh, "Reload playlists", () => Send("refreshLibrary", new { force = true }))));
        if (library.Error is { } error) page.Children.Add(Words(error, 14, look.Accent, lines: 3));
        // Liked songs first, as wide cards; then Noctorium's playlists and the services', pins first.
        var liked = library.Playlists.Where(p => p.Liked).ToList();
        if (liked.Count > 0)
        {
            var wide = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 8, 0, 0) };
            foreach (var p in liked) wide.Children.Add(LikedCard(p));
            page.Children.Add(wide);
        }
        var pinned = library.Pinned;
        if (library.Local.Count > 0)
        {
            page.Children.Add(Heading("Noctorium playlists", "Kept by Noctorium, on every service"));
            foreach (var l in library.Local.OrderBy(l => pinned.Contains("local:" + l.Id) ? 0 : 1))
                page.Children.Add(ListRow(l.ArtworkUrl ?? l.Tracks.FirstOrDefault()?.ArtworkUrl, l.Title,
                    l.Smart is { ValueKind: System.Text.Json.JsonValueKind.Object } ? "Smart playlist" : $"{l.Tracks.Count} songs", "local:" + l.Id, () => OpenLocal(l.Id)));
        }
        var rest = library.Playlists.Where(p => !p.Liked).OrderBy(p => pinned.Contains(p.Key) ? 0 : 1).ToList();
        if (rest.Count > 0)
        {
            page.Children.Add(Heading("Playlists", "From your accounts and links"));
            foreach (var p in rest)
                page.Children.Add(ListRow(p.ArtworkUrl, p.Title, PlaylistLine(p) + (p.TrackCount is { } n ? $" · {n} songs" : ""), p.Key, () => OpenPlaylist(p.Key)));
        }
        if (library.Loading && library.Playlists.Count == 0)
            page.Children.Add(new ProgressRing { IsActive = true, Margin = new Thickness(0, 20, 0, 0), HorizontalAlignment = HorizontalAlignment.Left });
        else if (library.Playlists.Count == 0 && library.Local.Count == 0)
            page.Children.Add(Empty("No playlists yet", "Playlists you own on a connected service appear here."));
        return page;
    }

    private Button LikedCard(Playlist p)
    {
        var line = $"{State.ServiceName(p.Provider)} · {(p.TrackCount is { } n ? $"{n} songs" : "Liked songs")}";
        var body = Row(14, Cover(p.ArtworkUrl, 64), Column(2, Words(p.Title, 16, look.Text, bold: true), Words(line, 12.5, look.Subtext)));
        var card = Plain(body, () => OpenPlaylist(p.Key), new Thickness(12));
        card.Background = look.Card;
        card.Width = 340;
        card.Margin = new Thickness(0, 0, 12, 12);
        card.CornerRadius = new CornerRadius(14);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(card, p.Title);
        return card;
    }

    /// <summary>A playlist as a row in the Library, with its pin.</summary>
    private Button ListRow(string? artwork, string title, string line, string pinKey, Action open)
    {
        var pinned = state.Library.Pinned.Contains(pinKey);
        var grid = new Grid { ColumnSpacing = 12 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(Cover(artwork, 48));
        var words = Column(2, Words(title, 14, look.Text, bold: true), Words(line, 12.5, look.Subtext));
        words.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(words, 1);
        grid.Children.Add(words);
        var pin = IconButton(Glyph.Pin, pinned ? "Unpin" : "Pin to the top", () => Send("togglePin", new { key = pinKey }), 32, on: pinned);
        Grid.SetColumn(pin, 2);
        grid.Children.Add(pin);
        var row = Plain(grid, open, new Thickness(8, 6, 8, 6));
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(row, title);
        return row;
    }

    private Button BackButton(string command) =>
        IconButton(Glyph.Back, "Back to library", () => Send(command), 36).Also(b => b.Margin = new Thickness(0, 24, 0, 0));

    /// <summary>A playlist's, an album's or an artist's head: the cover, what it is, its name, a line, Play and Shuffle.</summary>
    private UIElement DetailHead(string? artwork, string kind, string name, string line, bool round, Action<bool> play, params UIElement[] more)
    {
        var words = Column(4, Words(kind.ToUpperInvariant(), 11, look.Subtext, bold: true), Words(name, 36, look.Text, bold: true, lines: 2), Words(line, 14, look.Subtext));
        var buttons = Row(8, Primary("Play all", () => play(false), Glyph.Play), Secondary("Shuffle", () => play(true), Glyph.Shuffle));
        foreach (var m in more) buttons.Children.Add(m);
        buttons.Margin = new Thickness(0, 12, 0, 0);
        words.Children.Add(buttons);
        words.VerticalAlignment = VerticalAlignment.Bottom;
        return Row(24, Cover(artwork, 180, round), words).Also(r => r.Margin = new Thickness(0, 12, 0, 18));
    }

    private UIElement PlaylistDetail(Playlist open)
    {
        var tracks = open.Tracks ?? [];
        var page = Column(0, BackButton("closePlaylist"));
        var kind = open.Liked ? "Liked songs" : $"Playlist · {State.ServiceName(open.Provider)}";
        var line = string.Join(" · ", new[] { open.OwnerName, $"{open.TrackCount ?? tracks.Count} songs" }.Where(s => !string.IsNullOrEmpty(s)));
        var pinned = state.Library.Pinned.Contains(open.Key);
        page.Children.Add(DetailHead(open.ArtworkUrl ?? tracks.FirstOrDefault()?.ArtworkUrl, kind, open.Title, line, false,
            shuffle => Send("playPlaylist", new { key = open.Key, shuffle }),
            Secondary("Download", () => Send("download", new { tracks }), Glyph.Download),
            IconButton(Glyph.Pin, pinned ? "Unpin" : "Pin to the top", () => Send("togglePin", new { key = open.Key }), 36, on: pinned)));
        if (state.Library.OpenError is { } error) page.Children.Add(Words(error, 14, look.Accent, lines: 3));
        if (state.Library.OpenLoading && tracks.Count == 0) page.Children.Add(new ProgressRing { IsActive = true, HorizontalAlignment = HorizontalAlignment.Left });
        for (var i = 0; i < tracks.Count; i++)
        {
            var track = tracks[i];
            var extra = open.Editable ? new UIElement[] { IconButton(Glyph.Close, "Remove from playlist", () => Send("removeFromPlaylist", new { track, key = open.Key }), 32) } : Array.Empty<UIElement>();
            page.Children.Add(TrackRow(track, i + 1, () => Send("playPlaylist", new { key = open.Key, startAt = track.Key }), extra));
        }
        return page;
    }

    private UIElement LocalDetail(LocalPlaylist local)
    {
        var page = Column(0, BackButton("closeLocal"));
        var smart = local.Smart is { ValueKind: System.Text.Json.JsonValueKind.Object };
        page.Children.Add(DetailHead(local.ArtworkUrl ?? local.Tracks.FirstOrDefault()?.ArtworkUrl, smart ? "Smart playlist" : "Noctorium playlist", local.Title,
            $"{local.Tracks.Count} songs", false, shuffle => Send("playLocal", new { id = local.Id, shuffle }),
            Secondary("Rename", async () => { if (await Ask("Rename playlist", "The playlist's name", "Rename", local.Title) is { } title) Send("renamePlaylist", new { title, localId = local.Id }); }),
            Secondary("Delete", async () =>
            {
                var sure = new ContentDialog
                {
                    Title = $"Delete {local.Title}?",
                    Content = "Its songs stay where they are; only this playlist goes.",
                    PrimaryButtonText = "Delete",
                    CloseButtonText = "Keep",
                    XamlRoot = Content.XamlRoot,
                    RequestedTheme = look.Colours.Light ? ElementTheme.Light : ElementTheme.Dark,
                };
                if (await sure.ShowAsync() == ContentDialogResult.Primary) Send("deletePlaylist", new { localId = local.Id });
            })));
        if (local.Tracks.Count == 0)
            page.Children.Add(smart
                ? Empty("No songs match yet", "The rules choose from the songs played on this computer and in your playlists. Edit the rules in Noctorium, or listen a while.")
                : Empty("Nothing here yet", "Use the ⋯ menu on any song to add it to this playlist."));
        for (var i = 0; i < local.Tracks.Count; i++)
        {
            var track = local.Tracks[i];
            var extra = smart ? Array.Empty<UIElement>() : new UIElement[] { IconButton(Glyph.Close, "Remove from playlist", () => Send("removeFromPlaylist", new { track, localId = local.Id }), 32) };
            page.Children.Add(TrackRow(track, i + 1, () => Send("playLocal", new { id = local.Id, startAt = track.Key }), extra));
        }
        return page;
    }

    /// <summary>An artist's page: their picture, name, service and followers, what they say, their songs, then their albums and the rest.</summary>
    private UIElement ArtistDetail(ArtistPage artist, Playlist open)
    {
        var tracks = open.Tracks ?? [];
        var page = Column(0, BackButton("closePlaylist"));
        var line = string.Join(" · ", new[] { State.ServiceName(artist.Provider), tracks.Count > 0 ? $"{tracks.Count} songs" : null, artist.Followers }.Where(s => !string.IsNullOrEmpty(s)));
        var more = new List<UIElement>();
        if (artist.PageUrl is { } url) more.Add(Secondary($"Their page on {State.ServiceName(artist.Provider)}", () => OpenInBrowser(url), Glyph.Link));
        more.Add(Secondary("Radio", () => Send("artistRadio", new { name = artist.Name }), Glyph.Music));
        page.Children.Add(DetailHead(artist.Picture ?? tracks.FirstOrDefault()?.ArtworkUrl, "Artist", artist.Name, line, true,
            shuffle => Send("playPlaylist", new { key = open.Key, shuffle }), more.ToArray()));
        if (!string.IsNullOrEmpty(artist.About)) page.Children.Add(Words(artist.About, 14, look.Subtext, lines: 5).Also(t => t.Margin = new Thickness(0, 0, 0, 14)));
        if (state.Library.OpenLoading && tracks.Count == 0) page.Children.Add(new ProgressRing { IsActive = true, HorizontalAlignment = HorizontalAlignment.Left });
        var shown = artist.Popular > 0 ? Math.Min(artist.Popular, tracks.Count) : tracks.Count;
        if (shown > 0) page.Children.Add(Heading("Songs"));
        for (var i = 0; i < shown; i++)
        {
            var track = tracks[i];
            page.Children.Add(TrackRow(track, i + 1, () => Send("playPlaylist", new { key = open.Key, startAt = track.Key })));
        }
        foreach (var row in artist.Rows)
            page.Children.Add(Shelf(row.Title, null, row.Playlists.Select(p => (UIElement)PlaylistCard(p))));
        return page;
    }

    // -------------------------------------------------------------------------------------------------- Downloads

    private UIElement DownloadsPage()
    {
        var d = state.Downloads;
        var page = Column();
        page.Children.Add(Top("Downloads", d.Entries.Count > 0 ? Secondary("Delete all", () => Send("deleteAllDownloads"), Glyph.Delete) : (UIElement)new Grid()));
        if (d.Message is { } message) page.Children.Add(Words(message, 14, look.Subtext, lines: 3));
        if (d.Active.Count > 0)
        {
            page.Children.Add(Heading("Downloading"));
            foreach (var job in d.Active)
            {
                var failed = job.Stage.Equals("failed", StringComparison.OrdinalIgnoreCase);
                var words = Column(4, Words(job.Track.Title, 14, look.Text, bold: true),
                    Words(job.Detail ?? (failed ? "Failed" : $"{job.Progress * 100:0}%"), 12.5, failed ? look.Accent : look.Subtext),
                    new ProgressBar { Value = job.Progress * 100, Maximum = 100, Width = 320, HorizontalAlignment = HorizontalAlignment.Left });
                page.Children.Add(Row(12, Cover(job.Track.ArtworkUrl, 44), words, Secondary("Cancel", () => Send("cancelDownload", new { key = job.Track.Key }))).Also(r => r.Margin = new Thickness(8, 6, 0, 6)));
            }
        }
        if (d.Entries.Count == 0)
        {
            if (d.Active.Count == 0) page.Children.Add(Empty("Nothing downloaded", "Download a song from its menu, and it plays here without the network."));
            return page;
        }
        page.Children.Add(Heading("On this computer", $"{d.Entries.Count} songs · {d.Entries.Sum(e => e.Bytes) / 1048576.0:0} MB"));
        foreach (var entry in d.Entries)
        {
            var track = entry.Track;
            page.Children.Add(TrackRow(track, null, () => Send("playDownloads", new { startAt = track.Key }),
                IconButton(Glyph.Delete, "Delete the download", () => Send("deleteDownload", new { key = track.Key }), 32)));
        }
        return page;
    }

    // ------------------------------------------------------------------------------------------------ Now playing

    private bool lyricsTab;
    private string? lyricsAsked;
    private readonly List<TextBlock> lyricLines = [];
    private List<Line> lyricTimes = [];
    private int lyricNow = -1;

    /// <summary>Now playing, side by side: the cover and the controls at the left, Up next or the lyrics at the right.</summary>
    private UIElement NowPlayingPage()
    {
        lyricLines.Clear();
        lyricNow = -1;
        if (state.Current is not { } track)
            return Empty("Nothing playing", "Choose a song, then click the player to open this view.");
        var page = new Grid { ColumnSpacing = 40, Margin = new Thickness(0, 28, 0, 16) };
        page.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        page.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

        var hero = Column(10);
        hero.HorizontalAlignment = HorizontalAlignment.Center;
        hero.VerticalAlignment = VerticalAlignment.Center;
        hero.Children.Add(Cover(track.ArtworkUrl ?? track.Album?.ArtworkUrl, 340));
        hero.Children.Add(Words(track.Title, 28, look.Text, bold: true, lines: 2).Also(t => { t.MaxWidth = 340; t.Margin = new Thickness(0, 12, 0, 0); }));
        var artists = Row(4);
        foreach (var artist in track.Artists.Where(a => a.Name.Length > 0))
        {
            var link = new HyperlinkButton { Content = artist.Name, Padding = new Thickness(0), Foreground = look.Subtext };
            link.Click += (_, _) => OpenArtist(track, artist);
            artists.Children.Add(link);
        }
        if (artists.Children.Count == 0) artists.Children.Add(Words(Artists(track), 15, look.Subtext));
        hero.Children.Add(artists);
        if (track.Album is { Title.Length: > 0 } album) hero.Children.Add(Words(album.Title, 13, look.Subtext));
        var q = state.Queue;
        var repeat = q.Repeat.ToLowerInvariant();
        var playingNow = state.Playback.Status is "playing" or "resolving";
        var controls = Row(12,
            IconButton(Glyph.Shuffle, "Shuffle", () => Send("shuffle"), 40, on: q.Shuffle),
            IconButton(Glyph.Previous, "Previous", () => Send("previous"), 40),
            IconButton(playingNow ? Glyph.Pause : Glyph.Play, "Play or pause", () => Send("toggle"), 56, fill: look.Accent),
            IconButton(Glyph.Next, "Next", () => Send("next"), 40),
            IconButton(repeat == "one" ? Glyph.RepeatOne : Glyph.Repeat, "Repeat", () => Send("repeat"), 40, on: repeat is "all" or "one"));
        controls.Margin = new Thickness(0, 10, 0, 0);
        hero.Children.Add(controls);
        if (state.Playback.Error is { } error) hero.Children.Add(Words(error, 13, look.Accent, lines: 3).Also(t => t.MaxWidth = 340));
        page.Children.Add(hero);

        var side = new Grid { RowSpacing = 12 };
        side.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        side.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        side.Children.Add(Row(8,
            Chip("Up next", !lyricsTab, () => { lyricsTab = false; Redraw(page: true); }),
            Chip("Lyrics", lyricsTab, () => { lyricsTab = true; Redraw(page: true); })));
        var list = new ScrollViewer { Content = lyricsTab ? LyricsView(track) : UpNext(), Padding = new Thickness(0, 0, 12, 0) };
        Grid.SetRow(list, 1);
        side.Children.Add(list);
        side.Background = look.Panel;
        side.Padding = new Thickness(18);
        side.CornerRadius = new CornerRadius(18);
        Grid.SetColumn(side, 1);
        page.Children.Add(side);
        return page;
    }

    private UIElement UpNext()
    {
        var q = state.Queue;
        var list = Column(2);
        var after = q.Tracks.Skip(q.CurrentIndex + 1).Select((t, i) => (t, i: q.CurrentIndex + 1 + i)).ToList();
        if (after.Count == 0) list.Children.Add(Words("Nothing after this song.", 14, look.Subtext));
        foreach (var (track, index) in after) list.Children.Add(TrackRow(track, null, () => Send("jump", new { index })));
        if (q.Suggestions.Count > 0)
        {
            list.Children.Add(Heading("Autoplay", q.SuggestionsFrom is { } from ? $"From {from}" : null));
            foreach (var track in q.Suggestions) list.Children.Add(TrackRow(track, null, () => Play(track, q.Suggestions, "autoplay")));
        }
        return list;
    }

    private UIElement LyricsView(Track track)
    {
        var lyrics = state.Lyrics;
        // Asked once a song: Noctorium sends the part when it has them.
        if (lyrics.TrackKey != track.Key && lyricsAsked != track.Key && !lyrics.Loading)
        {
            lyricsAsked = track.Key;
            Send("lyrics", new { track });
        }
        var column = Column(10);
        if (lyrics.Loading || lyrics.TrackKey != track.Key)
        {
            column.Children.Add(Row(10, new ProgressRing { IsActive = true, Width = 18, Height = 18 }, Words("Finding the lyrics…", 14, look.Subtext)));
            return column;
        }
        if (lyrics.Sources.Count > 1)
            column.Children.Add(Wrap(lyrics.Sources.Select(s => (UIElement)Chip(s.Name, s == lyrics.Shown, () => Send("lyricsProvider", new { provider = s.Provider })))));
        if (lyrics.Shown is not { } shown)
        {
            column.Children.Add(Words(lyrics.Error ?? "No lyrics found for this song.", 14, look.Subtext, lines: 3));
            column.Children.Add(Secondary("Look again", () => Send("lyrics", new { track, force = true })).Also(b => b.HorizontalAlignment = HorizontalAlignment.Left));
            return column;
        }
        lyricTimes = shown.Synced ? shown.Lines : [];
        foreach (var line in shown.Lines)
        {
            var text = Words(line.Text.Length == 0 ? "♪" : line.Text, 20, shown.Synced ? look.Faint : look.Text, bold: true, lines: 0);
            if (line.StartMs is { } start)
            {
                text.Tapped += (_, _) => Send("seek", new { positionMs = start });
            }
            lyricLines.Add(text);
            column.Children.Add(text);
        }
        if (shown.Attribution is { } attribution) column.Children.Add(Words(attribution, 12, look.Subtext, lines: 2));
        LightLyric(state.PositionMs);
        return column;
    }

    /// <summary>Lights the line being sung and keeps it in view.</summary>
    private void LightLyric(long position)
    {
        if (lyricTimes.Count == 0 || lyricLines.Count != lyricTimes.Count) return;
        var now = State.LineNow(lyricTimes, position);
        if (now == lyricNow) return;
        if (lyricNow >= 0 && lyricNow < lyricLines.Count) lyricLines[lyricNow].Foreground = look.Faint;
        lyricNow = now;
        if (now < 0) return;
        lyricLines[now].Foreground = look.Text;
        lyricLines[now].StartBringIntoView(new BringIntoViewOptions { VerticalAlignmentRatio = 0.4, AnimationDesired = true });
    }

    // ------------------------------------------------------------------------------------------------------ Queue

    private UIElement QueuePage()
    {
        var q = state.Queue;
        var page = Column();
        page.Children.Add(Top("Queue",
            Secondary("Shuffle upcoming", () => Send("shuffleUpcoming")),
            Secondary("Clear upcoming", () => Send("clearUpcoming")),
            Secondary("Clear all but this", () => Send("clearAllButCurrent")),
            Secondary("Save as playlist", async () => { if (await Ask("Save the queue", "The playlist's name", "Save") is { } title) Send("saveQueue", new { title }); }),
            Secondary("Clear", () => Send("clearQueue"))));
        if (q.Tracks.Count == 0)
        {
            page.Children.Add(Empty("The queue is empty", "Play something, or add songs from their menus."));
            return page;
        }
        for (var i = 0; i < q.Tracks.Count; i++)
        {
            var index = i;
            var track = q.Tracks[i];
            var extra = new List<UIElement>();
            if (index > 0) extra.Add(IconButton(Glyph.Up, "Move up", () => Send("moveQueue", new { from = index, to = index - 1 }), 30));
            if (index < q.Tracks.Count - 1) extra.Add(IconButton(Glyph.Down, "Move down", () => Send("moveQueue", new { from = index, to = index + 1 }), 30));
            extra.Add(IconButton(Glyph.Close, "Remove from the queue", () => Send("removeQueue", new { index }), 30));
            var row = TrackRow(track, index + 1, () => Send("jump", new { index }), extra.ToArray());
            if (index == q.CurrentIndex) row.Background = look.Card;
            page.Children.Add(row);
        }
        if (q.Suggestions.Count > 0)
        {
            page.Children.Add(Heading("Autoplay", q.SuggestionsFrom));
            page.Children.Add(Row(8,
                Secondary("Play the first", () => Send("playSuggestion"), Glyph.Play),
                Secondary("Keep it", () => Send("keepSuggestion"), Glyph.Add),
                Secondary("Skip it", () => Send("removeSuggestion"), Glyph.Close),
                Secondary("Refresh", () => Send("refreshSuggestions"), Glyph.Refresh)).Also(r => r.Margin = new Thickness(0, 0, 0, 8)));
            foreach (var track in q.Suggestions) page.Children.Add(TrackRow(track, null, () => Play(track, q.Suggestions, "autoplay")));
        }
        return page;
    }

    // ---------------------------------------------------------------------------------------------------- Connect

    private UIElement ConnectPage()
    {
        var c = state.Connect;
        var page = Column(10);
        page.Children.Add(Top("Noctorium Connect"));
        page.Children.Add(Words("Play on your other devices with Noctorium, or let them play here.", 14, look.Subtext, lines: 2));
        var on = new ToggleSwitch { Header = "Noctorium Connect", IsOn = c.Enabled };
        on.Toggled += (_, _) => Send("connect", new { on = on.IsOn });
        page.Children.Add(on);
        if (!c.Available)
        {
            page.Children.Add(Words("Connect is not available on this computer.", 14, look.Subtext));
            return page;
        }
        page.Children.Add(Row(8, Words("This device:", 14, look.Subtext), Words(c.ThisDevice, 14, look.Text, bold: true),
            Secondary("Rename", async () => { if (await Ask("Rename this device", "Its name", "Rename", c.ThisDevice) is { } name) Send("renameDevice", new { name }); })));
        if (c.ControlledBy is { } by)
            page.Children.Add(Row(10, Words($"{by} is playing here.", 14, look.Accent), Secondary("Stop them", () => Send("stopControlling"))));
        if (c.Target is { } target)
            page.Children.Add(Row(10, Words($"Playing on {target.Name}", 14, look.Accent), Primary("Bring it back here", () => Send("bringBack"))));
        page.Children.Add(Heading("Devices"));
        if (c.Devices.Count == 0)
            page.Children.Add(Words(c.Enabled ? "Looking for devices…" : "Turn Connect on to see your devices.", 14, look.Subtext));
        foreach (var device in c.Devices)
        {
            var row = Plain(Row(12, Icon(Glyph.Connect, 18, look.Subtext), Column(2, Words(device.Name, 14, look.Text, bold: true), Words(State.TitleCase(device.Kind), 12.5, look.Subtext))),
                () => Send("playOn", new { id = device.Id }), new Thickness(10, 8, 10, 8));
            if (c.Target?.Id == device.Id) row.Background = look.Card;
            page.Children.Add(row);
        }
        if (c.Busy) page.Children.Add(new ProgressBar { IsIndeterminate = true });
        return page;
    }

    // -------------------------------------------------------------------------------------------- Listen together

    /// <summary>A room where everyone hears the same song at the same moment.</summary>
    private UIElement TogetherPage()
    {
        JsonElement Part(string name) => state.Raw.TryGetValue(name, out var part) ? part : default;
        static string? Text(JsonElement of, string key) =>
            of.ValueKind == JsonValueKind.Object && of.TryGetProperty(key, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;
        static bool On(JsonElement of, string key) =>
            of.ValueKind == JsonValueKind.Object && of.TryGetProperty(key, out var v) && v.ValueKind == JsonValueKind.True;

        var room = Part("together");
        var page = Column(10);
        page.Children.Add(Top("Listen together"));
        page.Children.Add(Words(Text(room, "says") ?? "", 14, look.Subtext, lines: 3));
        if (Text(room, "message") is { } message) page.Children.Add(Words(message, 14, look.Accent, lines: 3));
        if (Text(room, "code") is not { } code)
        {
            if (!On(Part("account"), "signedIn"))
            {
                page.Children.Add(Words("Rooms are for people with a Noctorium account.", 14, look.Text));
                page.Children.Add(Row(8, Primary("Sign in in Noctorium", () => Send("showWindow", new { page = "account" }))));
                return page;
            }
            var busy = On(room, "busy");
            page.Children.Add(Words("Start a room and what is playing now comes with you, or join one with its code or link.", 14, look.Subtext, lines: 2));
            page.Children.Add(Row(8,
                Primary("Start a room", () => Send("startRoom")).Also(b => b.IsEnabled = !busy),
                Secondary("Join a room", async () => { if (await Ask("Join a room", "Its code or link", "Join") is { } typed) Send("joinRoom", new { code = typed }); }).Also(b => b.IsEnabled = !busy)));
            if (busy) page.Children.Add(new ProgressBar { IsIndeterminate = true });
            return page;
        }
        page.Children.Add(Heading(code));
        var buttons = Row(8);
        if (Text(room, "link") is { Length: > 0 } link) buttons.Children.Add(Primary("Copy link", () => { Copy(link); Notice("Link copied", false); }));
        buttons.Children.Add(Secondary("Leave", () => Send("leaveRoom")));
        page.Children.Add(buttons);
        if (On(room, "isHost"))
        {
            UIElement Choice(string title, string about, string field, string command)
            {
                var toggle = new ToggleSwitch { Header = title, IsOn = On(room, field) };
                toggle.Toggled += (_, _) => Send(command, new { on = toggle.IsOn });
                return Column(0, toggle, Words(about, 12.5, look.Subtext, lines: 2));
            }
            page.Children.Add(Choice("Everyone has the controls", "Off: only you can play, pause and skip. Anyone can still add songs.", "everyone", "roomForEveryone"));
            page.Children.Add(Choice("Party", "Friends with a Noctorium account add songs from their phone's browser, no app needed.", "party", "roomParty"));
        }
        if (Text(room, "partyLink") is { } party)
            page.Children.Add(Row(8, Secondary("Copy the party's link", () => { Copy(party); Notice("Link copied", false); })));
        page.Children.Add(Heading("Listening"));
        if (room.TryGetProperty("members", out var members) && members.ValueKind == JsonValueKind.Array)
            foreach (var member in members.EnumerateArray())
                page.Children.Add(Row(12, Icon(Glyph.People, 18, look.Subtext), Words(Text(member, "name") ?? "", 14, look.Text, bold: true),
                    Words(On(member, "host") ? "Host" : "", 12.5, look.Subtext)));
        return page;
    }

    // --------------------------------------------------------------------------------------------------- Settings

    /// <summary>What the wire carries of the settings, and the way to all of them in Noctorium's own window.</summary>
    private UIElement SettingsPage()
    {
        var s = state.Settings;
        var page = Column(8);
        page.Children.Add(Top("Settings"));
        var everything = Column(10, Words("Everything else is in Noctorium's own Settings: sign-ins, scrobbling, Discord, lyrics, start-up and more.", 14, look.Subtext, lines: 2));
        if (s.DesktopApp)
            everything.Children.Add(Primary("Open in Noctorium", () => Send("showWindow", new { page = "SETTINGS" }), Glyph.Settings).Also(b => b.HorizontalAlignment = HorizontalAlignment.Left));
        page.Children.Add(new Border { Child = everything, Background = look.Card, CornerRadius = new CornerRadius(16), Padding = new Thickness(18) });

        page.Children.Add(Heading("Theme"));
        var themes = new VariableSizedWrapGrid { Orientation = Orientation.Horizontal };
        foreach (var theme in s.Themes) themes.Children.Add(Swatch(theme, theme.Name == s.Theme));
        page.Children.Add(themes);
        page.Children.Add(Pick("Accent", s.Accents.Select(a => (a, State.TitleCase(a))), s.Accent, "accent"));
        page.Children.Add(Pick("Icons", s.IconSets.Select(c => (c.Name, c.Title)), s.IconSet, "iconSet"));
        page.Children.Add(Pick("Seek bar", s.ProgressBarStyles.Select(c => (c.Name, c.Title)), s.ProgressBarStyle, "seekBar"));
        page.Children.Add(Pick("Home", s.HomeLayouts.Select(c => (c.Name, c.Title)), s.HomeLayout, "homeLayout"));
        page.Children.Add(Pick("App icon", [("NEW", "New"), ("CLASSIC", "Classic")], s.AppIconStyle, "appIconStyle"));

        page.Children.Add(Heading("Playback"));
        page.Children.Add(Switch("autoplay", "Autoplay", "Keep playing songs like these when the queue ends."));
        page.Children.Add(Switch("avoidRecent", "Avoid what played lately", "Autoplay leaves out songs you heard recently."));
        page.Children.Add(Switch("keepQueue", "Keep the queue", "The queue is still there when Noctorium opens again."));
        page.Children.Add(Switch("skipNonMusic", "Skip what is not music", "Intros, talk and silence in YouTube songs are skipped."));
        page.Children.Add(Switch("animations", "Animations", "Pages and controls move when they change."));
        var speeds = new[] { 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0 };
        page.Children.Add(Pick("Speed", speeds.Select(v => (v.ToString(System.Globalization.CultureInfo.InvariantCulture), $"{v:0.##}×")),
            s.PlaybackSpeed.ToString(System.Globalization.CultureInfo.InvariantCulture), null,
            name => Send("speed", new { value = float.Parse(name, System.Globalization.CultureInfo.InvariantCulture) })));
        page.Children.Add(Pick("Crossfade", new[] { 0, 2, 4, 6, 8, 10, 12 }.Select(v => (v.ToString(), v == 0 ? "Off" : $"{v} seconds")),
            s.Crossfade.ToString(), null, name => Send("crossfade", new { seconds = int.Parse(name) })));

        page.Children.Add(Heading("This window"));
        var login = new ToggleSwitch { Header = "Start with Windows", IsOn = Startup.LaunchAtLogin };
        login.Toggled += (_, _) => Startup.LaunchAtLogin = login.IsOn;
        var keep = new ToggleSwitch { Header = "Keep playing when the window is closed", IsOn = Startup.CloseToTray };
        keep.Toggled += (_, _) => Startup.CloseToTray = keep.IsOn;
        page.Children.Add(login);
        page.Children.Add(keep);
        var own = typeof(MainWindow).Assembly.GetName().Version;
        page.Children.Add(Words($"Noctorium {s.Version} · Noctorium WinUI {own?.ToString(3)}", 12, look.Faint).Also(t => t.Margin = new Thickness(0, 24, 0, 0)));
        return page;
    }

    private Button Swatch(Colours theme, bool chosen)
    {
        var dot = new Border { Width = 18, Height = 18, CornerRadius = new CornerRadius(9), Background = Look.Brush(Look.Hex(theme.Accent)) };
        var face = new Border
        {
            Width = 132,
            Height = 64,
            CornerRadius = new CornerRadius(12),
            Background = Look.Brush(Look.Hex(theme.Background)),
            BorderBrush = chosen ? look.Accent : look.Line,
            BorderThickness = new Thickness(chosen ? 3 : 1),
            Padding = new Thickness(10),
            Child = Column(6, dot, Words(theme.Title, 12.5, Look.Brush(Look.Hex(theme.Text)), bold: chosen)),
        };
        var button = Plain(face, () => Send("theme", new { name = theme.Name }), new Thickness(4));
        button.HorizontalAlignment = HorizontalAlignment.Left;
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(button, theme.Title);
        return button;
    }

    /// <summary>A setting chosen from a list, sent as <c>{type: command, name}</c> or by <paramref name="send"/>.</summary>
    private UIElement Pick(string label, IEnumerable<(string Name, string Title)> choices, string chosen, string? command, Action<string>? send = null)
    {
        var list = choices.ToList();
        var box = new ComboBox { Header = label, MinWidth = 240 };
        foreach (var (_, title) in list) box.Items.Add(title);
        box.SelectedIndex = list.FindIndex(c => c.Name == chosen);
        box.SelectionChanged += (_, _) =>
        {
            if (box.SelectedIndex < 0) return;
            var name = list[box.SelectedIndex].Name;
            if (send is not null) send(name);
            else Send(command!, new { name });
        };
        return box;
    }

    private UIElement Switch(string key, string label, string description)
    {
        var toggle = new ToggleSwitch { IsOn = state.Setting(key) };
        toggle.Toggled += (_, _) => Send(key, new { on = toggle.IsOn });
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(toggle, label);
        var grid = new Grid { MaxWidth = 720, HorizontalAlignment = HorizontalAlignment.Left };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(Column(2, Words(label, 14, look.Text), Words(description, 12.5, look.Subtext, lines: 2)));
        Grid.SetColumn(toggle, 1);
        grid.Children.Add(toggle);
        return grid;
    }
}
