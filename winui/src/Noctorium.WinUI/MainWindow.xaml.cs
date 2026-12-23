// The window: Noctorium's screens drawn natively in WinUI 3 -- the rail on the left, the page, the player bar along the
// foot -- from what Noctorium says over its local connection (Client.cs), in the order and the look of the Kotlin app.
// Nothing plays here: Noctorium does, and this steers it. Closing the window leaves this in the tray, unless that is
// turned off; Noctorium's own window comes back once this quits.

using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using Microsoft.UI;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.ApplicationModel.DataTransfer;

namespace Noctorium.WinUI;

/// <summary>The pages, in the rail's order.</summary>
public enum Screen { Home, Search, Link, Library, Downloads, NowPlaying, Queue, Connect, Together, Settings }

public sealed partial class MainWindow : Window
{
    private readonly State state = new();
    private Client? client;
    private string? address;
    private string? problem;
    private Screen screen = Screen.Home;
    private Screen? drawnScreen;
    private readonly Tray tray;
    private readonly MediaControls media = new();
    private readonly DispatcherQueueTimer clock;
    private bool quitting;

    public MainWindow()
    {
        InitializeComponent();
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1280, 820));
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "noctorium.ico"));
        SystemBackdrop = new MicaBackdrop();

        tray = new Tray(ShowWindow, Command, Quit);
        media.Pressed += (command) => DispatcherQueue.TryEnqueue(() => Command(command));
        AppWindow.Closing += (_, e) =>
        {
            if (quitting || !Startup.CloseToTray) return;
            e.Cancel = true;
            AppWindow.Hide();
        };
        Closed += (_, _) =>
        {
            client?.Dispose();
            media.Dispose();
            tray.Dispose();
        };
        clock = DispatcherQueue.CreateTimer();
        clock.Interval = TimeSpan.FromMilliseconds(250);
        clock.Tick += (_, _) => Tick();
        clock.Start();
        Redraw(all: true);
        Start();
    }

    /// <summary>Brings the window back from the tray, or to the front.</summary>
    public void ShowWindow()
    {
        AppWindow.Show();
        Activate();
    }

    private void Quit()
    {
        quitting = true;
        Close();
    }

    /// <summary>A command by its type and fields, as WIRE.md lists them.</summary>
    private void Send(string type, object? fields = null) => client?.Send(type, fields);

    /// <summary>One of the commands the tray and the media keys send: toggle, next, previous, stop.</summary>
    private void Command(string type) => Send(type);

    /// <summary>Connects to the Noctorium that opened this, or says why not.</summary>
    private void Start()
    {
        problem = null;
        try
        {
            address = Engine.Address(Environment.GetEnvironmentVariable("NOCTORIUM_ADDRESS"));
            client?.Dispose();
            client = new Client(Engine.Live(address), news => DispatcherQueue.TryEnqueue(() => Heard(news)));
        }
        catch (EngineException why)
        {
            problem = why.Message;
        }
        Redraw(page: true);
    }

    private (string?, string) playing;

    /// <summary>What Noctorium said, on the window's thread: the parts redraw what shows them.</summary>
    private void Heard(News news)
    {
        switch (news)
        {
            case News.Open(var url):
                OpenInBrowser(url);
                return;
            case News.Copy(var text):
                Copy(text);
                return;
            case News.Notice(var text, var error):
                Notice(text, error);
                return;
        }
        var wasConnected = state.Connected;
        var part = state.Apply(news);
        if (part is null) return;
        if (part == "" || !wasConnected)
        {
            Redraw(all: true);
            return;
        }
        switch (part)
        {
            case "settings":
                if (!Same(look.Colours, state.Settings.Colours)) Redraw(all: true);
                else Redraw(rail: true, page: screen is Screen.Settings or Screen.Home);
                SetIcon(state.Settings.AppIconStyle);
                break;
            case "library":
                Redraw(rail: true, page: screen == Screen.Library);
                break;
            case "playback" or "queue":
                UpdateBar();
                var now = (state.Current?.Key, state.Playback.Status);
                // A new song lights another row; Now playing and the queue redraw for it, and for the queue itself.
                var redraw = now.Item1 != playing.Item1 || (part == "queue" && screen is Screen.Queue or Screen.NowPlaying or Screen.Home)
                    || (now.Item2 != playing.Item2 && screen == Screen.NowPlaying);
                playing = now;
                if (redraw) Redraw(page: true);
                break;
            case "likes":
                UpdateBar();
                break;
            default:
                if (Shows(screen, part)) Redraw(page: true);
                break;
        }
    }

    private static void Copy(string text)
    {
        var data = new DataPackage();
        data.SetText(text);
        Clipboard.SetContent(data);
    }

    private static bool Same(Colours a, Colours b) =>
        a.Background == b.Background && a.Panel == b.Panel && a.Card == b.Card && a.Text == b.Text && a.Subtext == b.Subtext
        && a.Accent == b.Accent && a.OnAccent == b.OnAccent && a.Light == b.Light;

    /// <summary>Which part each page draws, so that the others leave it be.</summary>
    private static bool Shows(Screen screen, string part) => (screen, part) switch
    {
        (Screen.Home, "home") or (Screen.Home, "account") or (Screen.Search, "search") or (Screen.Link, "link") or (Screen.Library, "library")
            or (Screen.Downloads, "downloads") or (Screen.NowPlaying, "lyrics") or (Screen.Connect, "connect")
            or (Screen.Together, "together") or (Screen.Together, "account")
            or (Screen.Settings, "settings") => true,
        _ => false,
    };

    private void Go(Screen to)
    {
        if (mini) Mini(false);
        screen = to;
        Redraw(rail: true, page: true);
    }

    // ---------------------------------------------------------------------------------------------------- Drawing

    private bool allDirty, railDirty, pageDirty, drawQueued;

    /// <summary>Redraws once, after whatever else came in the same moment.</summary>
    private void Redraw(bool all = false, bool rail = false, bool page = false)
    {
        allDirty |= all;
        railDirty |= rail;
        pageDirty |= page;
        if (drawQueued) return;
        drawQueued = true;
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, Draw);
    }

    private void Draw()
    {
        drawQueued = false;
        if (allDirty)
        {
            allDirty = false;
            BuildShell();
            railDirty = pageDirty = true;
        }
        if (railDirty) DrawRail();
        if (pageDirty) DrawPage();
        railDirty = pageDirty = false;
    }

    private readonly Grid railHost = new() { Width = 212 };
    private readonly ScrollViewer pageHost = new();
    private readonly Grid contentHost = new();
    private readonly InfoBar noticeBar = new() { IsClosable = true, Margin = new Thickness(0, 12, 32, 0), VerticalAlignment = VerticalAlignment.Top, HorizontalAlignment = HorizontalAlignment.Right, MaxWidth = 520 };
    private DateTime noticeUntil;
    private Grid shell = new();
    private Grid miniView = new();

    /// <summary>The whole window again, in the theme's colours: on connecting, and when the theme changes.</summary>
    private void BuildShell()
    {
        look = Look.Of(state.Settings.Colours);
        drawnScreen = null;
        Root.RequestedTheme = look.Colours.Light ? ElementTheme.Light : ElementTheme.Dark;
        // The system's accent in the controls (sliders, switches, rings) is the theme's.
        foreach (var key in new[]
        {
            "AccentFillColorDefaultBrush", "AccentFillColorSecondaryBrush", "AccentFillColorTertiaryBrush",
            "SliderTrackValueFill", "SliderTrackValueFillPointerOver", "SliderTrackValueFillPressed",
            "SliderThumbBackground", "SliderThumbBackgroundPointerOver", "SliderThumbBackgroundPressed",
            "ToggleSwitchFillOn", "ToggleSwitchFillOnPointerOver", "ToggleSwitchFillOnPressed", "ProgressBarForeground",
        })
            Root.Resources[key] = look.Accent;
        var titleBar = AppWindow.TitleBar;
        var background = Look.Hex(look.Colours.Background);
        titleBar.BackgroundColor = titleBar.InactiveBackgroundColor = titleBar.ButtonBackgroundColor = titleBar.ButtonInactiveBackgroundColor = background;
        titleBar.ForegroundColor = titleBar.ButtonForegroundColor = Look.Hex(look.Colours.Text);
        titleBar.InactiveForegroundColor = titleBar.ButtonInactiveForegroundColor = Look.Hex(look.Colours.Subtext);

        foreach (var host in new Panel[] { railHost, shell }) host.Children.Clear();
        Root.Children.Clear();
        shell = new Grid();
        shell.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        shell.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        shell.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        shell.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        railHost.Background = look.Background;
        shell.Children.Add(railHost);
        if (contentHost.Children.Count == 0)
        {
            pageHost.Padding = new Thickness(16, 0, 32, 0);
            contentHost.Children.Add(pageHost);
            contentHost.Children.Add(noticeBar);
        }
        contentHost.Background = look.Background;
        Grid.SetColumn(contentHost, 1);
        shell.Children.Add(contentHost);
        var bar = BuildBar();
        Grid.SetRow(bar, 1);
        Grid.SetColumnSpan(bar, 2);
        shell.Children.Add(bar);
        miniView = BuildMini();
        shell.Visibility = mini ? Visibility.Collapsed : Visibility.Visible;
        miniView.Visibility = mini ? Visibility.Visible : Visibility.Collapsed;
        Root.Children.Add(shell);
        Root.Children.Add(miniView);
        UpdateBar();
    }

    private void DrawPage()
    {
        var fixedHeight = state.Connected && problem is null && screen is Screen.NowPlaying;
        pageHost.VerticalScrollMode = fixedHeight ? ScrollMode.Disabled : ScrollMode.Enabled;
        pageHost.VerticalScrollBarVisibility = fixedHeight ? ScrollBarVisibility.Disabled : ScrollBarVisibility.Auto;
        var y = pageHost.VerticalOffset;
        var same = drawnScreen == screen;
        pageHost.Content = problem is not null ? Waiting(problem, true)
            : !state.Connected ? Waiting(null, false)
            : PageFor(screen).Also(p => { if (p is FrameworkElement e && !fixedHeight) e.Margin = new Thickness(0, 0, 0, 36); });
        drawnScreen = screen;
        pageHost.UpdateLayout();
        pageHost.ChangeView(null, same ? y : 0, null, true);
    }

    /// <summary>While Noctorium is not there yet, or why it never will be.</summary>
    private UIElement Waiting(string? why, bool retry)
    {
        var column = Column(12);
        column.HorizontalAlignment = HorizontalAlignment.Center;
        column.VerticalAlignment = VerticalAlignment.Center;
        column.Margin = new Thickness(0, 180, 0, 0);
        if (why is null) column.Children.Add(new ProgressRing { IsActive = true, Width = 36, Height = 36 });
        column.Children.Add(Words(why ?? "Waiting for Noctorium…", 18, look.Text, bold: true, lines: 3).Also(t => t.TextAlignment = TextAlignment.Center));
        column.Children.Add(Words(retry ? "Noctorium opens this window from its Settings › Front end." : "This window shows Noctorium, which plays. It connects again by itself.", 14, look.Subtext, lines: 3).Also(t => t.TextAlignment = TextAlignment.Center));
        if (retry) column.Children.Add(Primary("Try again", Start).Also(b => b.HorizontalAlignment = HorizontalAlignment.Center));
        return column;
    }

    private void Notice(string text, bool error)
    {
        noticeBar.Message = text;
        noticeBar.Severity = error ? InfoBarSeverity.Error : InfoBarSeverity.Informational;
        noticeBar.IsOpen = true;
        noticeUntil = DateTime.UtcNow.AddSeconds(error ? 6 : 4);
    }

    // ------------------------------------------------------------------------------------------------------- Rail

    private void DrawRail()
    {
        railHost.Children.Clear();
        railHost.RowDefinitions.Clear();
        foreach (var height in new[] { GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto })
            railHost.RowDefinitions.Add(new RowDefinition { Height = height });
        railHost.Padding = new Thickness(12, 18, 12, 12);

        var top = Column(2);
        var mark = new Border
        {
            Width = 34,
            Height = 34,
            CornerRadius = new CornerRadius(11),
            Background = new ImageBrush
            {
                ImageSource = new Microsoft.UI.Xaml.Media.Imaging.BitmapImage(new Uri(Path.Combine(AppContext.BaseDirectory, "Assets",
                    state.Settings.AppIconStyle == "CLASSIC" ? "noctorium-classic.png" : "noctorium.png"))),
                Stretch = Stretch.UniformToFill,
            },
        };
        top.Children.Add(Row(9, mark, Words("Noctorium", 19, look.Text, bold: true)).Also(r => r.Margin = new Thickness(4, 0, 0, 22)));
        foreach (var (to, glyph, label) in new[]
        {
            (Screen.Home, Glyph.Home, "Home"), (Screen.Search, Glyph.Search, "Search"), (Screen.Link, Glyph.Link, "Paste link"),
            (Screen.Library, Glyph.Library, "Library"), (Screen.Downloads, Glyph.Download, "Downloads"),
        })
            top.Children.Add(NavItem(to, glyph, label));
        top.Children.Add(RailHeading("PLAYING"));
        top.Children.Add(NavItem(Screen.NowPlaying, Glyph.Music, "Now playing"));
        top.Children.Add(NavItem(Screen.Queue, Glyph.Queue, "Queue"));
        top.Children.Add(NavItem(Screen.Connect, Glyph.Connect, "Connect"));
        top.Children.Add(NavItem(Screen.Together, Glyph.People, "Listen together"));
        top.Children.Add(RailHeading("PLAYLISTS"));
        railHost.Children.Add(top);

        // Noctorium's own playlists, then the services' with pins first and liked songs next, scrolling on their own.
        var lists = Column(0);
        var pinned = state.Library.Pinned;
        foreach (var local in state.Library.Local.OrderBy(l => pinned.Contains("local:" + l.Id) ? 0 : 1))
            lists.Children.Add(RailPlaylist(local.Title, local.ArtworkUrl ?? local.Tracks.FirstOrDefault()?.ArtworkUrl, "Noctorium", pinned.Contains("local:" + local.Id), () => OpenLocal(local.Id)));
        foreach (var playlist in state.RailPlaylists)
            lists.Children.Add(RailPlaylist(playlist.Title, playlist.ArtworkUrl, State.ServiceName(playlist.Provider), pinned.Contains(playlist.Key), () => OpenPlaylist(playlist.Key)));
        if (state.Library.Loading && lists.Children.Count == 0) lists.Children.Add(Words("Loading…", 12, look.Subtext).Also(t => t.Margin = new Thickness(12, 0, 0, 0)));
        var scroller = new ScrollViewer { Content = lists };
        Grid.SetRow(scroller, 1);
        railHost.Children.Add(scroller);

        if (SettingsOnHome) return;
        var settings = NavItem(Screen.Settings, Glyph.Settings, "Settings");
        Grid.SetRow(settings, 2);
        railHost.Children.Add(settings);
    }

    private TextBlock RailHeading(string text) =>
        Words(text, 10, look.Faint, bold: true).Also(t => t.Margin = new Thickness(12, 18, 0, 6));

    private Button NavItem(Screen to, string glyph, string label)
    {
        var on = screen == to;
        var colour = on ? look.Accent : look.Subtext;
        var item = Plain(Row(14, Icon(glyph, 16, colour), Words(label, 14, on ? look.Text : look.Subtext, bold: on)), () => Go(to), new Thickness(12, 9, 12, 9));
        if (on) item.Background = look.Card;
        item.CornerRadius = new CornerRadius(8);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(item, label);
        return item;
    }

    private Button RailPlaylist(string title, string? artwork, string service, bool pinned, Action open)
    {
        var grid = new Grid { ColumnSpacing = 8 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(Cover(artwork, 22));
        var name = Words(title, 13, look.Subtext);
        ToolTipService.SetToolTip(name, $"{title} · {service}");
        Grid.SetColumn(name, 1);
        grid.Children.Add(name);
        if (pinned)
        {
            var pin = Icon(Glyph.Pin, 11, look.Accent);
            Grid.SetColumn(pin, 2);
            grid.Children.Add(pin);
        }
        var item = Plain(grid, open, new Thickness(12, 6, 12, 6));
        item.CornerRadius = new CornerRadius(8);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(item, title);
        return item;
    }

    // ------------------------------------------------------------------------------------------ The player bar

    private Grid barCover = new(), miniCover = new();
    private TextBlock barTitle = new(), barArtist = new(), positionText = new(), lengthText = new(), miniTitle = new(), miniArtist = new();
    private Button likeButton = new(), shuffleButton = new(), playButton = new(), repeatButton = new(), muteButton = new(), miniPlay = new();
    private Slider seek = new(), volume = new();
    private bool updating, seeking, holdingVolume;
    private string? barArtwork;

    /// <summary>The Inline player bar along the foot, as the Kotlin app's: the controls, the song, the seek bar, the volume.</summary>
    private Grid BuildBar()
    {
        var bar = new Grid { Background = look.Panel, Padding = new Thickness(16, 10, 16, 10), ColumnSpacing = 16, BorderBrush = look.Line, BorderThickness = new Thickness(0, 1, 0, 0) };
        foreach (var width in new[] { GridLength.Auto, GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto })
            bar.ColumnDefinitions.Add(new ColumnDefinition { Width = width });

        barCover = new Grid { Width = 44, Height = 44 };
        barArtwork = "\0";
        barTitle = Words("", 14, look.Text, bold: true);
        barArtist = Words("", 12.5, look.Subtext);
        likeButton = IconButton(Glyph.Heart, "Like", () => { if (state.Current is { } track) Send("like", new { track }); }, 34);
        var nowPlaying = Plain(Row(12, barCover, Column(2, barTitle, barArtist).Also(c => { c.Width = 170; c.VerticalAlignment = VerticalAlignment.Center; })), () => Go(Screen.NowPlaying), new Thickness(0));
        nowPlaying.HorizontalAlignment = HorizontalAlignment.Left;
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(nowPlaying, "Now playing");
        Grid.SetColumn(nowPlaying, 1);
        bar.Children.Add(nowPlaying);

        shuffleButton = IconButton(Glyph.Shuffle, "Shuffle", () => Send("shuffle"), 36);
        playButton = IconButton(Glyph.Play, "Play or pause", () => Send("toggle"), 42, fill: look.Accent);
        repeatButton = IconButton(Glyph.Repeat, "Repeat", () => Send("repeat"), 36);
        var buttons = Row(4, shuffleButton, IconButton(Glyph.Previous, "Previous", () => Send("previous"), 36), playButton,
            IconButton(Glyph.Next, "Next", () => Send("next"), 36), repeatButton, likeButton);
        bar.Children.Add(buttons);

        seek = new Slider { Minimum = 0, StepFrequency = 1000, IsThumbToolTipEnabled = false, VerticalAlignment = VerticalAlignment.Center };
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(seek, "Seek");
        seek.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, _) => seeking = true), true);
        seek.AddHandler(UIElement.PointerReleasedEvent, new PointerEventHandler((_, _) => SeekDone()), true);
        seek.AddHandler(UIElement.PointerCaptureLostEvent, new PointerEventHandler((_, _) => SeekDone()), true);
        seek.ValueChanged += (_, _) => { if (!updating && !seeking) Send("seek", new { positionMs = (long)seek.Value }); };
        positionText = Words("0:00", 12, look.Subtext).Also(t => { t.Width = 44; t.TextAlignment = TextAlignment.Right; });
        lengthText = Words("0:00", 12, look.Subtext).Also(t => t.Width = 44);
        var middle = new Grid { ColumnSpacing = 10, VerticalAlignment = VerticalAlignment.Center };
        foreach (var width in new[] { GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto })
            middle.ColumnDefinitions.Add(new ColumnDefinition { Width = width });
        foreach (var (part, column) in new (FrameworkElement, int)[] { (positionText, 0), (seek, 1), (lengthText, 2) })
        {
            part.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(part, column);
            middle.Children.Add(part);
        }
        Grid.SetColumn(middle, 2);
        bar.Children.Add(middle);

        muteButton = IconButton(Glyph.Volume, "Mute", () => Send("mute"), 34);
        volume = new Slider { Width = 110, Minimum = 0, Maximum = 100, StepFrequency = 1, IsThumbToolTipEnabled = true, VerticalAlignment = VerticalAlignment.Center };
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(volume, "Volume");
        volume.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, _) => holdingVolume = true), true);
        volume.AddHandler(UIElement.PointerReleasedEvent, new PointerEventHandler((_, _) => holdingVolume = false), true);
        volume.AddHandler(UIElement.PointerCaptureLostEvent, new PointerEventHandler((_, _) => holdingVolume = false), true);
        volume.ValueChanged += (_, e) => { if (!updating) Send("volume", new { value = (float)(e.NewValue / 100) }); };
        var right = Row(6, muteButton, volume,
            IconButton(Glyph.Queue, "Queue", () => Go(Screen.Queue), 34),
            IconButton(Glyph.Lyrics, "Now playing", () => Go(Screen.NowPlaying), 34),
            IconButton(Glyph.Mini, "Mini player", () => Mini(true), 34));
        Grid.SetColumn(right, 3);
        bar.Children.Add(right);
        return bar;
    }

    private void SeekDone()
    {
        if (!seeking) return;
        seeking = false;
        Send("seek", new { positionMs = (long)seek.Value });
    }

    /// <summary>The bar, the mini player, the title, the tray and Windows' media controls, after playback or the queue changed.</summary>
    private void UpdateBar()
    {
        var track = state.Current;
        var p = state.Playback;
        var artwork = track?.ArtworkUrl ?? track?.Album?.ArtworkUrl;
        if (artwork != barArtwork)
        {
            barArtwork = artwork;
            barCover.Children.Clear();
            miniCover.Children.Clear();
            if (track is not null)
            {
                barCover.Children.Add(Cover(artwork, 56));
                miniCover.Children.Add(Cover(artwork, 96));
            }
        }
        barTitle.Text = miniTitle.Text = track?.Title ?? (state.Connected ? "Nothing playing" : "");
        barArtist.Text = miniArtist.Text = track is null ? "" : Artists(track);
        var playingNow = p.Status is "playing" or "resolving";
        foreach (var button in new[] { playButton, miniPlay })
            if (button.Content is FontIcon icon) icon.Glyph = playingNow ? Glyph.Pause : Glyph.Play;
        var liked = track is not null && state.IsLiked(track);
        if (likeButton.Content is FontIcon heart)
        {
            heart.Glyph = liked ? Glyph.HeartFull : Glyph.Heart;
            heart.Foreground = liked ? look.Accent : look.Text;
        }
        likeButton.Visibility = track is null ? Visibility.Collapsed : Visibility.Visible;
        if (shuffleButton.Content is FontIcon shuffle) shuffle.Foreground = state.Queue.Shuffle ? look.Accent : look.Text;
        if (repeatButton.Content is FontIcon repeat)
        {
            var mode = state.Queue.Repeat.ToLowerInvariant();
            repeat.Glyph = mode == "one" ? Glyph.RepeatOne : Glyph.Repeat;
            repeat.Foreground = mode is "all" or "one" ? look.Accent : look.Text;
        }
        if (muteButton.Content is FontIcon speaker) speaker.Glyph = p.Muted ? Glyph.Mute : Glyph.Volume;
        updating = true;
        if (!holdingVolume) volume.Value = Math.Round(Math.Clamp(p.Volume, 0, 1) * 100);
        updating = false;
        Tick();

        Title = track is not null && p.Status == "playing" ? $"{track.Title} · {Artists(track)} — Noctorium" : "Noctorium";
        var cover = address is null ? null : Engine.Cover(address, artwork);
        media.Show(track is null ? null : p.Status, track?.Title, track is null ? null : Artists(track), track?.Album?.Title, cover);
        tray.Playing(track?.Title, track is null ? null : Artists(track));
    }

    /// <summary>Four times a second: where the song is, the lyric being sung, and the notice's time.</summary>
    private void Tick()
    {
        var length = state.Playback.DurationMs > 0 ? state.Playback.DurationMs : state.Current?.DurationMs ?? 0;
        var position = state.PositionMs;
        if (!seeking)
        {
            updating = true;
            seek.Maximum = Math.Max(1, length);
            seek.Value = Math.Min(position, Math.Max(1, length));
            updating = false;
            positionText.Text = State.Time(position);
        }
        lengthText.Text = State.Time(length);
        LightLyric(position);
        if (noticeBar.IsOpen && DateTime.UtcNow > noticeUntil) noticeBar.IsOpen = false;
    }

    // ---------------------------------------------------------------------------------------- The mini player

    private bool mini;
    private Windows.Graphics.RectInt32 fullPlace;

    private Grid BuildMini()
    {
        var view = new Grid { Background = look.Panel, Padding = new Thickness(14), ColumnSpacing = 14 };
        view.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        view.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        miniCover = new Grid { Width = 96, Height = 96, VerticalAlignment = VerticalAlignment.Center };
        barArtwork = "\0";
        view.Children.Add(miniCover);
        miniTitle = Words("", 15, look.Text, bold: true);
        miniArtist = Words("", 12.5, look.Subtext);
        miniPlay = IconButton(Glyph.Play, "Play or pause", () => Send("toggle"), 40, fill: look.Accent);
        var controls = Row(6, IconButton(Glyph.Previous, "Previous", () => Send("previous"), 34), miniPlay,
            IconButton(Glyph.Next, "Next", () => Send("next"), 34), IconButton(Glyph.Full, "Back to the full window", () => Mini(false), 34));
        controls.Margin = new Thickness(0, 10, 0, 0);
        var words = Column(2, miniTitle, miniArtist, controls);
        words.VerticalAlignment = VerticalAlignment.Center;
        Grid.SetColumn(words, 1);
        view.Children.Add(words);
        return view;
    }

    /// <summary>The mini player: small and above every window, or back to where and how big the window was.</summary>
    private void Mini(bool on)
    {
        if (on == mini || AppWindow.Presenter is not Microsoft.UI.Windowing.OverlappedPresenter presenter) return;
        mini = on;
        presenter.IsAlwaysOnTop = on;
        shell.Visibility = on ? Visibility.Collapsed : Visibility.Visible;
        miniView.Visibility = on ? Visibility.Visible : Visibility.Collapsed;
        if (on)
        {
            fullPlace = new(AppWindow.Position.X, AppWindow.Position.Y, AppWindow.Size.Width, AppWindow.Size.Height);
            var scale = Content?.XamlRoot?.RasterizationScale ?? 1.0;
            AppWindow.Resize(new Windows.Graphics.SizeInt32((int)(400 * scale), (int)(190 * scale)));
        }
        else
        {
            AppWindow.MoveAndResize(fullPlace);
        }
    }

    // -------------------------------------------------------------------------------------------------- Helpers

    /// <summary>The App icon setting's picture, CLASSIC or the new one, on the window and in the tray.</summary>
    private string? iconStyle;

    private void SetIcon(string style)
    {
        if (style == iconStyle) return;
        iconStyle = style;
        var file = Path.Combine(AppContext.BaseDirectory, "Assets", style == "CLASSIC" ? "noctorium-classic.ico" : "noctorium.ico");
        AppWindow.SetIcon(file);
        tray.SetIcon(file);
        Redraw(rail: true);
    }

    private static void OpenInBrowser(string address)
    {
        if (!Uri.TryCreate(address, UriKind.Absolute, out var uri) || uri.Scheme is not ("http" or "https")) return;
        try { Process.Start(new ProcessStartInfo(uri.AbsoluteUri) { UseShellExecute = true }); } catch (Exception) { }
    }
}
