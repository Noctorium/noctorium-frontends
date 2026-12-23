// The pieces every screen is made of, native WinUI 3 controls in Noctorium's look: the theme's colours from the wire,
// covers through Noctorium's /api/cover, song rows with their menu, cards and shelves of them.

using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.UI;

namespace Noctorium.WinUI;

/// <summary>The theme's colours as brushes.</summary>
public sealed class Look
{
    public required Colours Colours { get; init; }
    public required SolidColorBrush Background, Panel, Card, Text, Subtext, Faint, Accent, OnAccent, Line;

    public static Look Of(Colours c)
    {
        var text = Hex(c.Text);
        return new Look
        {
            Colours = c,
            // Mica shows a little through the page and a little more through the rail and the bar.
            Background = Brush(Hex(c.Background), 0xE6),
            Panel = Brush(Hex(c.Panel), 0xCC),
            Card = Brush(Hex(c.Card)),
            Text = Brush(text),
            Subtext = Brush(Hex(c.Subtext)),
            Faint = Brush(text, 0x80),
            Accent = Brush(Hex(c.Accent)),
            OnAccent = Brush(Hex(c.OnAccent ?? "#ffffff")),
            Line = Brush(text, 0x22),
        };
    }

    public static SolidColorBrush Brush(Color color, byte alpha = 0xFF) => new(Color.FromArgb(alpha, color.R, color.G, color.B));

    /// <summary>#rrggbb, or black.</summary>
    public static Color Hex(string? hex)
    {
        var digits = hex?.TrimStart('#') ?? "";
        return digits.Length == 6 && uint.TryParse(digits, System.Globalization.NumberStyles.HexNumber, null, out var v)
            ? Color.FromArgb(0xFF, (byte)(v >> 16), (byte)(v >> 8), (byte)v)
            : Colors.Black;
    }
}

public sealed partial class MainWindow
{
    /// <summary>Segoe Fluent Icons' glyphs (Segoe MDL2 Assets on Windows 10).</summary>
    private static class Glyph
    {
        public const string Home = "\uE80F", Search = "\uE721", Link = "\uE71B", Library = "\uE8F1", Download = "\uE896",
            Music = "\uEC4F", Queue = "\uEA37", Connect = "\uE703", People = "\uE716", Settings = "\uE713", Play = "\uE768", Pause = "\uE769",
            Previous = "\uE892", Next = "\uE893", Shuffle = "\uE8B1", Repeat = "\uE8EE", RepeatOne = "\uE8ED",
            Volume = "\uE767", Mute = "\uE74F", Heart = "\uEB51", HeartFull = "\uEB52", More = "\uE712", Pin = "\uE718",
            Back = "\uE72B", Refresh = "\uE72C", Add = "\uE710", Delete = "\uE74D", Close = "\uE711", Up = "\uE70E",
            Down = "\uE70D", Mini = "\uE944", Full = "\uE740", Person = "\uE77B", Lyrics = "\uE8D2";
    }

    private Look look = Look.Of(new Colours());

    private static TextBlock Words(string text, double size, Brush color, bool bold = false, int lines = 1) => new()
    {
        Text = text,
        FontSize = size,
        Foreground = color,
        FontWeight = bold ? FontWeights.Bold : FontWeights.Normal,
        TextTrimming = TextTrimming.CharacterEllipsis,
        TextWrapping = lines == 1 ? TextWrapping.NoWrap : TextWrapping.WrapWholeWords,
        MaxLines = lines,
    };

    private TextBlock PageTitle(string text, double size = 32) => Words(text, size, look.Text, bold: true);

    private static FontIcon Icon(string glyph, double size = 16, Brush? color = null)
    {
        var icon = new FontIcon { Glyph = glyph, FontSize = size };
        if (color is not null) icon.Foreground = color;
        return icon;
    }

    private static T Named<T>(T element, string name) where T : UIElement
    {
        AutomationProperties.SetName(element, name);
        ToolTipService.SetToolTip(element, name);
        return element;
    }

    private Button IconButton(string glyph, string name, Action click, double size = 36, bool on = false, Brush? fill = null)
    {
        var button = new Button
        {
            Content = Icon(glyph, size * 0.42, on ? look.Accent : fill is null ? look.Text : look.OnAccent),
            Width = size,
            Height = size,
            Padding = new Thickness(0),
            CornerRadius = new CornerRadius(size / 2),
            Background = fill ?? new SolidColorBrush(Colors.Transparent),
            BorderThickness = new Thickness(0),
        };
        button.Click += (_, _) => click();
        return Named(button, name);
    }

    private Button Primary(string label, Action click, string? glyph = null)
    {
        var button = new Button
        {
            Content = Labelled(label, glyph, look.OnAccent),
            Background = look.Accent,
            Foreground = look.OnAccent,
            CornerRadius = new CornerRadius(18),
            Padding = new Thickness(18, 8, 18, 8),
            BorderThickness = new Thickness(0),
        };
        button.Click += (_, _) => click();
        return button;
    }

    private Button Secondary(string label, Action click, string? glyph = null)
    {
        var button = new Button
        {
            Content = Labelled(label, glyph, look.Text),
            Background = look.Card,
            Foreground = look.Text,
            CornerRadius = new CornerRadius(18),
            Padding = new Thickness(16, 8, 16, 8),
            BorderBrush = look.Line,
        };
        button.Click += (_, _) => click();
        return button;
    }

    private static UIElement Labelled(string label, string? glyph, Brush color)
    {
        if (glyph is null) return new TextBlock { Text = label, Foreground = color };
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        row.Children.Add(Icon(glyph, 14, color));
        row.Children.Add(new TextBlock { Text = label, Foreground = color });
        return row;
    }

    private Button Chip(string label, bool on, Action click)
    {
        var button = new Button
        {
            Content = label,
            Background = on ? look.Accent : look.Card,
            Foreground = on ? look.OnAccent : look.Text,
            CornerRadius = new CornerRadius(16),
            Padding = new Thickness(14, 6, 14, 6),
            BorderThickness = new Thickness(0),
        };
        button.Click += (_, _) => click();
        return button;
    }

    private static StackPanel Row(double spacing = 8, params UIElement[] children)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = spacing, VerticalAlignment = VerticalAlignment.Center };
        foreach (var child in children) row.Children.Add(child);
        return row;
    }

    private static StackPanel Column(double spacing = 0, params UIElement[] children)
    {
        var column = new StackPanel { Spacing = spacing };
        foreach (var child in children) column.Children.Add(child);
        return column;
    }

    /// <summary>A heading over a shelf or a list, with what it is under it.</summary>
    private UIElement Heading(string title, string? subtitle = null)
    {
        var heading = Column(2, Words(title, 20, look.Text, bold: true));
        if (!string.IsNullOrEmpty(subtitle)) heading.Children.Add(Words(subtitle, 13, look.Subtext));
        heading.Margin = new Thickness(0, 22, 0, 10);
        return heading;
    }

    private UIElement Empty(string title, string body) =>
        Column(6, Words(title, 22, look.Text, bold: true), Words(body, 14, look.Subtext, lines: 3)).Also(c => c.Margin = new Thickness(0, 40, 0, 0));

    // Covers: each address once, decoded at the size drawn. Cleared when it grows past a few hundred.
    private readonly Dictionary<string, BitmapImage> covers = [];

    private BitmapImage? Bitmap(string? artwork, double size)
    {
        if (address is null || Engine.Cover(address, artwork) is not { } uri) return null;
        var pixels = (int)Math.Ceiling(size);
        var key = $"{pixels}:{uri}";
        if (covers.TryGetValue(key, out var bitmap)) return bitmap;
        if (covers.Count > 400) covers.Clear();
        return covers[key] = new BitmapImage(uri) { DecodePixelWidth = pixels, DecodePixelType = DecodePixelType.Logical };
    }

    /// <summary>A cover, or a note on the theme's card colour while it loads or when there is none.</summary>
    private FrameworkElement Cover(string? artwork, double size, bool round = false)
    {
        var radius = new CornerRadius(round ? size / 2 : Math.Max(4, size / 14));
        var cover = new Grid { Width = size, Height = size };
        cover.Children.Add(new Border
        {
            CornerRadius = radius,
            Background = look.Card,
            Child = Icon(round ? Glyph.Person : Glyph.Music, size / 3, look.Faint).Also(i => i.HorizontalAlignment = HorizontalAlignment.Center),
        });
        if (Bitmap(artwork, size) is { } bitmap)
            cover.Children.Add(new Border { CornerRadius = radius, Background = new ImageBrush { ImageSource = bitmap, Stretch = Stretch.UniformToFill } });
        return cover;
    }

    /// <summary>A plain button the size of what it holds, lit when hovered: the rows and cards.</summary>
    private static Button Plain(UIElement content, Action click, Thickness padding)
    {
        var button = new Button
        {
            Content = content,
            Padding = padding,
            Background = new SolidColorBrush(Colors.Transparent),
            BorderThickness = new Thickness(0),
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            CornerRadius = new CornerRadius(10),
        };
        button.Click += (_, _) => click();
        return button;
    }

    /// <summary>A song as a row: its number, cover, name and artists, length and menu. A click plays it.</summary>
    private Button TrackRow(Track track, int? number, Action play, params UIElement[] extra)
    {
        var playing = state.Current?.Key == track.Key && track.Key.Length > 0;
        var grid = new Grid { ColumnSpacing = 12 };
        foreach (var width in new[] { GridLength.Auto, GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto, GridLength.Auto })
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = width });
        var at = 0;
        void Add(FrameworkElement element)
        {
            Grid.SetColumn(element, at++);
            element.VerticalAlignment = VerticalAlignment.Center;
            grid.Children.Add(element);
        }
        Add(Words(number?.ToString() ?? "", 13, look.Subtext).Also(t => { t.Width = number is null ? 0 : 26; t.TextAlignment = TextAlignment.Right; }));
        Add(Cover(track.ArtworkUrl ?? track.Album?.ArtworkUrl, 44));
        Add(Column(2, Words(track.Title, 14, playing ? look.Accent : look.Text, bold: playing), Words(Artists(track), 12.5, look.Subtext)));
        Add(Words(track.DurationMs is { } ms ? State.Time(ms) : "", 12.5, look.Subtext));
        var tail = Row(2, extra);
        tail.Children.Add(IconButton(Glyph.More, "More", () => { }, 32).Also(b => b.Flyout = TrackMenu(track)));
        Add(tail);
        var row = Plain(grid, play, new Thickness(8, 6, 8, 6));
        row.ContextFlyout = TrackMenu(track);
        AutomationProperties.SetName(row, $"{track.Title}, {Artists(track)}");
        return row;
    }

    private static string Artists(Track track) =>
        track.ArtistLine.Length > 0 ? track.ArtistLine : string.Join(", ", track.Artists.Select(a => a.Name));

    /// <summary>A song's menu, as the Kotlin app's: the queue, liking, its artist, radio, playlists, Home, downloading, its link.</summary>
    private MenuFlyout TrackMenu(Track track)
    {
        var menu = new MenuFlyout();
        void Item(string text, string glyph, Action act)
        {
            var item = new MenuFlyoutItem { Text = text, Icon = Icon(glyph) };
            item.Click += (_, _) => act();
            menu.Items.Add(item);
        }
        Item("Play next", Glyph.Next, () => Send("playNext", new { track }));
        Item("Add to queue", Glyph.Queue, () => Send("addToQueue", new { track }));
        Item(state.IsLiked(track) ? "Remove from liked songs" : "Like", Glyph.Heart, () => Send("like", new { track }));
        foreach (var artist in track.Artists.Where(a => a.Name.Length > 0).Take(3))
            Item($"Go to {artist.Name}", Glyph.Person, () => OpenArtist(track, artist));
        Item("Start radio", Glyph.Music, () => Send("radio", new { track }));
        var lists = new MenuFlyoutSubItem { Text = "Add to playlist", Icon = Icon(Glyph.Add) };
        foreach (var local in state.Library.Local.Where(l => l.Smart?.ValueKind != System.Text.Json.JsonValueKind.Object))
        {
            var item = new MenuFlyoutItem { Text = local.Title };
            item.Click += (_, _) => Send("addToPlaylist", new { track, localId = local.Id });
            lists.Items.Add(item);
        }
        foreach (var playlist in state.Library.Playlists.Where(p => p.Editable))
        {
            var item = new MenuFlyoutItem { Text = $"{playlist.Title} · {State.ServiceName(playlist.Provider)}" };
            item.Click += (_, _) => Send("addToPlaylist", new { track, key = playlist.Key });
            lists.Items.Add(item);
        }
        var fresh = new MenuFlyoutItem { Text = "New playlist…" };
        fresh.Click += async (_, _) =>
        {
            if (await Ask("New playlist", "The playlist's name", "Create") is { } title) Send("createPlaylist", new { title, track });
        };
        lists.Items.Add(fresh);
        menu.Items.Add(lists);
        Item("Pin to Home", Glyph.Pin, () => Send("pin", new { track }));
        Item("Download", Glyph.Download, () => Send("download", new { track }));
        Item("Copy link", Glyph.Link, () => Send("copyLink", new { track }));
        return menu;
    }

    /// <summary>A card on a shelf: a cover with a name and a line under it.</summary>
    private Button Card(string? artwork, string title, string line, Action open, bool round = false, double size = 156)
    {
        var card = Column(4, Cover(artwork, size, round), Words(title, 14, look.Text, bold: true, lines: 2), Words(line, 12.5, look.Subtext));
        card.Width = size;
        var button = Plain(card, open, new Thickness(6));
        button.HorizontalAlignment = HorizontalAlignment.Left;
        // One line of title or two, the covers stay in a row.
        button.VerticalAlignment = VerticalAlignment.Top;
        AutomationProperties.SetName(button, title);
        return button;
    }

    private Button TrackCard(Track track, List<Track> list, string origin)
    {
        var card = Card(track.ArtworkUrl ?? track.Album?.ArtworkUrl, track.Title, Artists(track), () => Play(track, list, origin));
        card.ContextFlyout = TrackMenu(track);
        return card;
    }

    private Button PlaylistCard(Playlist playlist) =>
        Card(playlist.ArtworkUrl, playlist.Title, PlaylistLine(playlist), () => OpenPlaylist(playlist.Key));

    /// <summary>What a card says under a playlist's name: Album or Artist and whose, or its service.</summary>
    private static string PlaylistLine(Playlist p)
    {
        var owner = string.IsNullOrEmpty(p.OwnerName) ? null : p.OwnerName;
        if (p.Id.StartsWith("artist", StringComparison.OrdinalIgnoreCase)) return "Artist";
        if (p.Id.StartsWith("album", StringComparison.OrdinalIgnoreCase)) return owner is null ? "Album" : $"Album · {owner}";
        return string.Join(" · ", new[] { owner, State.ServiceName(p.Provider) }.Where(s => s is not null));
    }

    /// <summary>A heading and a row of cards scrolling sideways.</summary>
    private UIElement Shelf(string heading, string? subtitle, IEnumerable<UIElement> cards)
    {
        var row = Row(10, cards.ToArray());
        row.VerticalAlignment = VerticalAlignment.Top;
        var scroller = new ScrollViewer
        {
            Content = row,
            HorizontalScrollMode = ScrollMode.Enabled,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollMode = ScrollMode.Disabled,
            VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Padding = new Thickness(0, 0, 0, 12),
        };
        return Column(0, Heading(heading, subtitle), scroller);
    }

    /// <summary>A one-line question with a box for the answer; null when cancelled or left blank.</summary>
    private async System.Threading.Tasks.Task<string?> Ask(string title, string hint, string confirm, string text = "")
    {
        var box = new TextBox { PlaceholderText = hint, Text = text, MinWidth = 320 };
        var dialog = new ContentDialog
        {
            Title = title,
            Content = box,
            PrimaryButtonText = confirm,
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = Content.XamlRoot,
            RequestedTheme = look.Colours.Light ? ElementTheme.Light : ElementTheme.Dark,
        };
        var answer = await dialog.ShowAsync();
        return answer == ContentDialogResult.Primary && box.Text.Trim().Length > 0 ? box.Text.Trim() : null;
    }

    /// <summary>A view in the Library's place: a list's songs open there, as the Kotlin app opens them.</summary>
    private void OpenPlaylist(string key)
    {
        Send("openPlaylist", new { key });
        Go(Screen.Library);
    }

    private void OpenLocal(string id)
    {
        Send("openLocal", new { id });
        Go(Screen.Library);
    }

    private void OpenArtist(Track track, Artist artist)
    {
        Send("openArtist", new { provider = artist.Provider.Length > 0 ? artist.Provider : track.Provider, name = artist.Name, sourceUrl = track.SourceUrl });
        Go(Screen.Library);
    }

    private void Play(Track track, List<Track> list, string origin) => Send("play", new { track, list, origin });
}

internal static class Fluent
{
    /// <summary>Sets a few things on an element where it is made: <c>Words(…).Also(t => t.Margin = …)</c>.</summary>
    public static T Also<T>(this T value, Action<T> change)
    {
        change(value);
        return value;
    }
}
