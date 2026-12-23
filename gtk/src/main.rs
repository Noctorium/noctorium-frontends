//! Noctorium GTK: a front-end of Noctorium, opened from its Settings › Front end.
//!
//! Noctorium's screens drawn with GTK 4's own widgets: the sidebar, Home, Search, Paste a link, Library and its
//! playlists, Downloads, Now playing, Queue, Connect and Settings, with Noctorium's player bar along the foot and its
//! theme's colours. Nothing plays here: Noctorium does, and this window shows and steers it over the page's
//! `/api/live` on this computer (noctorium-client). A second launch brings the first window forward.

mod covers;
mod pages;
mod style;

use covers::Covers;
use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use noctorium_client::parts::{Colours, Track};
use noctorium_client::{track_json, Client, News, State};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const APP_ID: &str = "app.noctorium.gtk";
const MARK: &[u8] = include_bytes!("../data/app.noctorium.gtk.png");
const CLASSIC_MARK: &[u8] = include_bytes!("../data/app.noctorium.gtk-classic.png");

/// The screens, as the app's Destination has them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Search,
    Link,
    Library,
    Playlist,
    Downloads,
    NowPlaying,
    Queue,
    Connect,
    Together,
    Settings,
}

impl Page {
    fn named(name: &str) -> Option<Page> {
        use Page::*;
        [Home, Search, Link, Library, Downloads, NowPlaying, Queue, Connect, Together, Settings].into_iter().find(|p| format!("{p:?}") == name)
    }
}

/// What the playlist page shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Open {
    Service(String),
    Local(String),
}

struct Bar {
    play: gtk::Button,
    shuffle: gtk::Button,
    repeat: gtk::Button,
    like: gtk::Button,
    title: gtk::Label,
    artist: gtk::Label,
    cover: gtk::Picture,
    seek: gtk::Scale,
    at: gtk::Label,
    length: gtk::Label,
    volume: gtk::Scale,
}

pub struct App {
    client: Client,
    news: Receiver<News>,
    pub state: RefCell<State>,
    pub covers: Covers,
    page: Cell<Page>,
    pub open: RefCell<Option<Open>>,
    pub lyrics_tab: Cell<bool>,
    pub focus_entry: Cell<bool>,
    content: gtk::Box,
    nav: RefCell<Vec<(Page, gtk::Button)>>,
    playlists: gtk::Box,
    bar: Bar,
    css: gtk::CssProvider,
    window: gtk::ApplicationWindow,
    notice: gtk::Label,
    notice_id: Rc<Cell<u64>>,
    drawn_song: RefCell<String>,
    /// The song lyrics were last asked for.
    pub asked_lyrics: RefCell<String>,
    /// The lyrics on the page, for tick() to light the line being sung.
    pub sung: RefCell<Option<Sung>>,
}

/// Lyrics as drawn: each line's start and label, and which one is lit.
pub struct Sung {
    pub lines: Vec<(Option<u64>, gtk::Label)>,
    pub now: Option<usize>,
    pub body: gtk::Box,
    pub scroll: gtk::ScrolledWindow,
}

impl Sung {
    /// Lights the line sung at `at` and brings it to the middle.
    fn follow(&mut self, at: u64) {
        let now = self.lines.iter().rposition(|(start, _)| start.is_some_and(|s| s <= at));
        if now == self.now {
            return;
        }
        if let Some((_, was)) = self.now.and_then(|i| self.lines.get(i)) {
            was.remove_css_class("now");
        }
        self.now = now;
        let Some((_, line)) = now.and_then(|i| self.lines.get(i)) else { return };
        line.add_css_class("now");
        if let Some(place) = line.compute_bounds(&self.body) {
            let view = self.scroll.vadjustment();
            view.set_value(place.y() as f64 + place.height() as f64 / 2.0 - view.page_size() / 2.0);
        }
    }
}

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(activate);
    // Ended by the session or Ctrl+C, it closes as if its window were closed.
    #[cfg(unix)]
    for signal in [15, 2] {
        let app = app.clone();
        glib::unix_signal_add_local(signal, move || {
            app.quit();
            glib::ControlFlow::Break
        });
    }
    app.run()
}

fn activate(application: &gtk::Application) {
    if let Some(window) = application.active_window() {
        window.present();
        return;
    }
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
    }
    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title("Noctorium")
        .default_width(1280)
        .default_height(820)
        .icon_name(APP_ID)
        .build();
    window.set_size_request(720, 520);
    match noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()) {
        Ok(address) => App::start(&window, &address),
        Err(why) => window.set_child(Some(&message(&why))),
    }
    window.present();
}

/// The App icon setting's picture as the window's icon. GTK 4 names a window's icon from the icon theme, so the classic
/// picture is written once to a folder of its own that the theme is told to look in.
fn set_icon(window: &gtk::ApplicationWindow, style: &str) {
    if style != "CLASSIC" {
        window.set_icon_name(Some(APP_ID));
        return;
    }
    let folder = glib::user_data_dir().join("noctorium-gtk");
    let file = folder.join(format!("{APP_ID}-classic.png"));
    if !file.exists() && (std::fs::create_dir_all(&folder).is_err() || std::fs::write(&file, CLASSIC_MARK).is_err()) {
        return;
    }
    gtk::IconTheme::for_display(&WidgetExt::display(window)).add_search_path(&folder);
    window.set_icon_name(Some(&format!("{APP_ID}-classic")));
}

/// A page with only something to say on it.
pub fn message(text: &str) -> gtk::Widget {
    let words = gtk::Label::new(Some(text));
    words.add_css_class("subtle");
    words.set_wrap(true);
    words.set_justify(gtk::Justification::Center);
    words.set_valign(gtk::Align::Center);
    words.set_vexpand(true);
    words.set_hexpand(true);
    words.upcast()
}

/// A label that keeps to one line, left-aligned, in `class` ("" for none).
pub fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_ellipsize(pango::EllipsizeMode::End);
    if !class.is_empty() {
        label.add_css_class(class);
    }
    label
}

pub fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub fn hbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

/// `picture` in a frame `size` square. A picture asks for its own size, so the frame is measured without it.
fn framed(picture: &gtk::Picture, size: i32, round: bool) -> gtk::Widget {
    picture.set_content_fit(gtk::ContentFit::Cover);
    let space = hbox(0);
    space.set_size_request(size, size);
    let frame = gtk::Overlay::builder().child(&space).overflow(gtk::Overflow::Hidden).build();
    frame.add_css_class("cover");
    if round {
        frame.add_css_class("round-cover");
    }
    frame.set_valign(gtk::Align::Center);
    frame.set_halign(gtk::Align::Start);
    frame.add_overlay(picture);
    frame.upcast()
}

/// A round button with a symbolic icon and what it does as its tooltip.
pub fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let button = gtk::Button::builder().icon_name(icon).tooltip_text(tip).build();
    button.add_css_class("round");
    button.set_valign(gtk::Align::Center);
    button
}

/// A button with words; `class` "accent" for the main one.
pub fn text_button(text: &str, class: &str) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    button.add_css_class("button");
    button.set_valign(gtk::Align::Center);
    if !class.is_empty() {
        button.add_css_class(class);
    }
    button
}

pub fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).hexpand(true).child(child).build()
}

/// 3:07, or 1:02:03.
pub fn time(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Home's greeting, by the hour, as the app says it.
pub fn greeting(hour: i32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        18..=22 => "Good evening",
        _ => "Still up",
    }
}

impl App {
    fn start(window: &gtk::ApplicationWindow, address: &str) {
        let (tell, news) = channel();
        let client = Client::connect(address, move |n| {
            let _ = tell.send(n);
        });
        let css = gtk::CssProvider::new();
        css.load_from_string(&style::css(&Colours::default()));
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        let content = vbox(0);
        content.set_hexpand(true);
        content.set_vexpand(true);
        let notice = gtk::Label::new(None);
        notice.add_css_class("notice");
        notice.set_visible(false);
        notice.set_halign(gtk::Align::Center);
        notice.set_valign(gtk::Align::End);
        notice.set_margin_bottom(14);
        let app = Rc::new(App {
            client,
            news,
            state: RefCell::default(),
            covers: Covers::new(address),
            page: Cell::new(Page::Home),
            open: RefCell::default(),
            lyrics_tab: Cell::new(false),
            focus_entry: Cell::new(false),
            content,
            nav: RefCell::default(),
            playlists: vbox(2),
            bar: Bar::new(),
            css,
            window: window.clone(),
            notice,
            notice_id: Rc::new(Cell::new(0)),
            drawn_song: RefCell::default(),
            asked_lyrics: RefCell::default(),
            sung: RefCell::default(),
        });
        let body = hbox(0);
        body.append(&app.rail());
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&app.content));
        overlay.add_overlay(&app.notice);
        overlay.set_hexpand(true);
        body.append(&overlay);
        body.set_vexpand(true);
        let root = vbox(0);
        root.add_css_class("app");
        root.append(&body);
        root.append(&app.lay_out_bar());
        window.set_child(Some(&root));
        // For the pictures CI takes, which have nobody to press the sidebar.
        if let Some(page) = std::env::var("NOCTORIUM_PAGE").ok().and_then(|p| Page::named(&p)) {
            app.page.set(page);
            app.lyrics_tab.set(page == Page::NowPlaying);
        }
        app.draw();
        let pump = app.clone();
        glib::timeout_add_local(Duration::from_millis(30), move || {
            pump.pump();
            glib::ControlFlow::Continue
        });
        let tick = app.clone();
        glib::timeout_add_local(Duration::from_millis(250), move || {
            tick.tick();
            glib::ControlFlow::Continue
        });
    }

    /// A command to Noctorium, as WIRE.md has it.
    pub fn send(&self, kind: &str, fields: Value) {
        self.client.send(kind, fields);
    }

    /// Plays `track` from `list`, as a click on a song in the app does.
    pub fn play(&self, track: &Track, list: &[Track], origin: &str) {
        let list: Vec<Value> = list.iter().map(track_json).collect();
        self.send("play", json!({ "track": track_json(track), "list": list, "origin": origin }));
    }

    pub fn go(self: &Rc<Self>, page: Page) {
        self.page.set(page);
        self.draw();
    }

    pub fn open_playlist(self: &Rc<Self>, key: &str) {
        self.send("openPlaylist", json!({ "key": key }));
        *self.open.borrow_mut() = Some(Open::Service(key.into()));
        self.go(Page::Playlist);
    }

    pub fn open_local(self: &Rc<Self>, id: &str) {
        self.send("openLocal", json!({ "id": id }));
        *self.open.borrow_mut() = Some(Open::Local(id.into()));
        self.go(Page::Playlist);
    }

    /// Something said for a few seconds over the page.
    fn say(&self, text: &str) {
        self.notice.set_text(text);
        self.notice.set_visible(true);
        let id = self.notice_id.get() + 1;
        self.notice_id.set(id);
        let notice = self.notice.downgrade();
        let latest = self.notice_id.clone();
        glib::timeout_add_local_once(Duration::from_secs(4), move || {
            // Only the latest notice hides itself.
            if latest.get() == id {
                if let Some(notice) = notice.upgrade() {
                    notice.set_visible(false);
                }
            }
        });
    }

    /// Takes in what Noctorium said, and redraws what it changed.
    fn pump(self: &Rc<Self>) {
        self.covers.take_in();
        let mut changed: Vec<String> = Vec::new();
        let mut lost = false;
        while let Ok(news) = self.news.try_recv() {
            match &news {
                News::Notice(text, _) => self.say(text),
                News::Open(url) => {
                    if url.starts_with("http://") || url.starts_with("https://") {
                        let _ = gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>);
                    }
                }
                News::Copy(text) => self.window.clipboard().set_text(text),
                News::Part(name, _) if !changed.contains(name) => changed.push(name.clone()),
                _ => {}
            }
            let did = self.state.borrow_mut().apply(&news);
            lost |= matches!(news, News::Lost) && did;
        }
        if changed.is_empty() && !lost {
            return;
        }
        let has = |n: &str| lost || changed.iter().any(|c| c == n);
        if has("settings") {
            let state = self.state.borrow();
            self.css.load_from_string(&style::css(&state.settings.colours));
            set_icon(&self.window, &state.settings.app_icon_style);
        }
        if has("library") {
            self.fill_playlists();
        }
        self.update_bar();
        let redraw = match self.page.get() {
            Page::Home => has("home") || has("account"),
            Page::Search => has("search"),
            Page::Link => has("link"),
            Page::Library | Page::Playlist => has("library"),
            Page::Downloads => has("downloads"),
            Page::Queue => has("queue"),
            Page::Connect => has("connect"),
            Page::Together => has("together") || has("account"),
            Page::Settings => has("settings"),
            Page::NowPlaying => has("queue") || has("lyrics") || (has("playback") && *self.drawn_song.borrow() != self.song_mark()),
        };
        if redraw || lost {
            self.draw();
        }
    }

    /// The song and whether it plays: what Now playing is drawn for.
    pub fn song_mark(&self) -> String {
        let state = self.state.borrow();
        format!("{}|{}", state.current().map_or("", |t| t.key.as_str()), state.playback.status)
    }

    /// Draws the page shown, afresh.
    pub fn draw(self: &Rc<Self>) {
        *self.sung.borrow_mut() = None;
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
        let page = self.page.get();
        for (shown, button) in self.nav.borrow().iter() {
            button.set_visible(*shown != Page::Settings || !self.settings_on_home());
            if *shown == page || (page == Page::Playlist && *shown == Page::Library) {
                button.add_css_class("on");
            } else {
                button.remove_css_class("on");
            }
        }
        if !self.state.borrow().connected {
            self.content.append(&message("Waiting for Noctorium…"));
            return;
        }
        let widget = match page {
            Page::Home => self.home(),
            Page::Search => self.search(),
            Page::Link => self.link(),
            Page::Library => self.library(),
            Page::Playlist => self.playlist(),
            Page::Downloads => self.downloads(),
            Page::NowPlaying => {
                *self.drawn_song.borrow_mut() = self.song_mark();
                self.now_playing()
            }
            Page::Queue => self.queue(),
            Page::Connect => self.connect(),
            Page::Together => self.together(),
            Page::Settings => self.settings(),
        };
        self.content.append(&widget);
    }

    /// Whether Settings is Home's gear rather than the sidebar's last row, as Noctorium's own setting has it.
    pub fn settings_on_home(&self) -> bool {
        matches!(self.state.borrow().settings.settings_button.as_str(), "" | "home")
    }

    /// The sidebar, as the app has it: the name and mark, the pages, PLAYING, PLAYLISTS, and Settings at the foot.
    fn rail(self: &Rc<Self>) -> gtk::Widget {
        let rail = vbox(2);
        rail.add_css_class("sidebar");
        rail.set_size_request(232, -1);
        // The playlists fill the height and would take half the width with it.
        rail.set_hexpand(false);
        let brand = hbox(10);
        brand.add_css_class("brand");
        if let Ok(mark) = gdk::Texture::from_bytes(&glib::Bytes::from_static(MARK)) {
            let picture = gtk::Picture::for_paintable(&mark);
            picture.set_size_request(28, 28);
            picture.set_can_shrink(true);
            brand.append(&picture);
        }
        brand.append(&label("Noctorium", ""));
        rail.append(&brand);
        let pages = [
            (Page::Home, "Home", "go-home-symbolic"),
            (Page::Search, "Search", "system-search-symbolic"),
            (Page::Link, "Paste link", "insert-link-symbolic"),
            (Page::Library, "Library", "folder-music-symbolic"),
            (Page::Downloads, "Downloads", "folder-download-symbolic"),
        ];
        for (page, title, icon) in pages {
            rail.append(&self.nav_button(page, title, icon));
        }
        rail.append(&label("PLAYING", "group"));
        for (page, title, icon) in [
            (Page::NowPlaying, "Now playing", "audio-x-generic-symbolic"),
            (Page::Queue, "Queue", "view-list-symbolic"),
            (Page::Connect, "Connect", "network-wireless-symbolic"),
            (Page::Together, "Listen together", "system-users-symbolic"),
        ] {
            rail.append(&self.nav_button(page, title, icon));
        }
        rail.append(&label("PLAYLISTS", "group"));
        rail.append(&scrolled(&self.playlists));
        rail.append(&self.nav_button(Page::Settings, "Settings", "emblem-system-symbolic"));
        rail.upcast()
    }

    fn nav_button(self: &Rc<Self>, page: Page, title: &str, icon: &str) -> gtk::Button {
        let inside = hbox(12);
        inside.append(&gtk::Image::from_icon_name(icon));
        inside.append(&label(title, ""));
        let button = gtk::Button::builder().child(&inside).build();
        button.add_css_class("nav");
        let app = self.clone();
        button.connect_clicked(move |_| app.go(page));
        self.nav.borrow_mut().push((page, button.clone()));
        button
    }

    /// The sidebar's playlists: pinned first, then each service's liked songs, then the rest.
    fn fill_playlists(self: &Rc<Self>) {
        while let Some(child) = self.playlists.first_child() {
            self.playlists.remove(&child);
        }
        let lists: Vec<_> = self.state.borrow().sidebar_playlists().into_iter().cloned().collect();
        for playlist in lists {
            let inside = hbox(10);
            inside.append(&self.cover(playlist.artwork_url.as_deref(), 26, false));
            inside.append(&label(&playlist.title, ""));
            let button = gtk::Button::builder().child(&inside).build();
            button.add_css_class("nav");
            let app = self.clone();
            button.connect_clicked(move |_| app.open_playlist(&playlist.key));
            self.playlists.append(&button);
        }
    }

    /// A cover, `size` square, through Noctorium; round for an artist.
    pub fn cover(&self, artwork: Option<&str>, size: i32, round: bool) -> gtk::Widget {
        let picture = gtk::Picture::new();
        self.covers.show(&picture, artwork);
        framed(&picture, size, round)
    }

    /// Noctorium's Inline player bar: the controls, like, the song, the seek bar, and lyrics, queue and volume.
    fn lay_out_bar(self: &Rc<Self>) -> gtk::Widget {
        let bar = &self.bar;
        let row = hbox(8);
        row.add_css_class("bar");
        for (button, kind) in [(&bar.shuffle, "shuffle"), (&bar.repeat, "repeat"), (&bar.play, "toggle")] {
            let app = self.clone();
            button.connect_clicked(move |_| app.send(kind, json!({})));
        }
        let previous = icon_button("media-skip-backward-symbolic", "Previous");
        let next = icon_button("media-skip-forward-symbolic", "Next");
        for (button, kind) in [(&previous, "previous"), (&next, "next")] {
            let app = self.clone();
            button.connect_clicked(move |_| app.send(kind, json!({})));
        }
        let app = self.clone();
        bar.like.connect_clicked(move |_| {
            let track = app.state.borrow().current().cloned();
            if let Some(track) = track {
                app.send("like", json!({ "track": track_json(&track) }));
            }
        });
        row.append(&bar.shuffle);
        row.append(&previous);
        row.append(&bar.play);
        row.append(&next);
        row.append(&bar.repeat);
        row.append(&bar.like);
        let song = hbox(10);
        song.append(&framed(&bar.cover, 44, false));
        let words = vbox(0);
        words.set_valign(gtk::Align::Center);
        words.append(&bar.title);
        words.append(&bar.artist);
        song.append(&words);
        song.set_size_request(230, -1);
        let button = gtk::Button::builder().child(&song).build();
        button.add_css_class("plain");
        button.add_css_class("card");
        let app = self.clone();
        button.connect_clicked(move |_| app.go(Page::NowPlaying));
        row.append(&button);
        row.append(&bar.at);
        bar.seek.set_hexpand(true);
        let app = self.clone();
        bar.seek.connect_change_value(move |_, _, value| {
            app.send("seek", json!({ "positionMs": value.max(0.0) as u64 }));
            glib::Propagation::Proceed
        });
        row.append(&bar.seek);
        row.append(&bar.length);
        for (icon, tip, page) in [("format-justify-left-symbolic", "Lyrics", Page::NowPlaying), ("view-list-symbolic", "Queue", Page::Queue)] {
            let button = icon_button(icon, tip);
            let app = self.clone();
            button.connect_clicked(move |_| {
                app.lyrics_tab.set(tip == "Lyrics");
                app.go(page);
            });
            row.append(&button);
        }
        let mute = icon_button("audio-volume-high-symbolic", "Mute");
        let app = self.clone();
        mute.connect_clicked(move |_| app.send("mute", json!({})));
        row.append(&mute);
        let app = self.clone();
        bar.volume.connect_change_value(move |_, _, value| {
            app.send("volume", json!({ "value": value.clamp(0.0, 1.0) }));
            glib::Propagation::Proceed
        });
        row.append(&bar.volume);
        row.upcast()
    }

    /// The bar from the state.
    fn update_bar(&self) {
        let bar = &self.bar;
        let state = self.state.borrow();
        let track = state.current();
        bar.title.set_text(track.map_or("Nothing playing", |t| t.title.as_str()));
        bar.artist.set_text(track.map_or("", |t| t.artist_line.as_str()));
        match track.and_then(|t| t.artwork_url.as_deref()) {
            Some(art) => self.covers.show(&bar.cover, Some(art)),
            None => bar.cover.set_paintable(None::<&gdk::Paintable>),
        }
        let playing = state.playback.status == "playing";
        bar.play.set_icon_name(if playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
        bar.play.set_tooltip_text(Some(if playing { "Pause" } else { "Play" }));
        lit(&bar.shuffle, state.queue.shuffle);
        lit(&bar.repeat, state.queue.repeat != "off" && !state.queue.repeat.is_empty());
        bar.repeat.set_icon_name(if state.queue.repeat == "one" { "media-playlist-repeat-song-symbolic" } else { "media-playlist-repeat-symbolic" });
        lit(&bar.like, track.is_some_and(|t| state.is_liked(t)));
        bar.volume.set_value(f64::from(state.playback.volume));
        drop(state);
        self.tick();
    }

    /// The position, moved on while it plays.
    fn tick(&self) {
        let state = self.state.borrow();
        let length = state.playback.duration_ms;
        let at = state.position_ms();
        if let Some(sung) = self.sung.borrow_mut().as_mut() {
            sung.follow(at);
        }
        self.bar.seek.set_range(0.0, length.max(1) as f64);
        self.bar.seek.set_value(at as f64);
        self.bar.at.set_text(&if length > 0 { time(at) } else { "–:––".into() });
        self.bar.length.set_text(&if length > 0 { time(length) } else { "–:––".into() });
    }
}

/// Lit while `on`, as the app lights shuffle, repeat and like.
pub fn lit(button: &gtk::Button, on: bool) {
    if on {
        button.add_css_class("on");
    } else {
        button.remove_css_class("on");
    }
}

impl Bar {
    fn new() -> Bar {
        let seek = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1000.0);
        seek.set_draw_value(false);
        let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.01);
        volume.set_draw_value(false);
        volume.set_size_request(110, -1);
        let play = icon_button("media-playback-start-symbolic", "Play");
        play.add_css_class("big");
        let title = label("Nothing playing", "");
        title.set_max_width_chars(26);
        let artist = label("", "subtle");
        artist.set_max_width_chars(26);
        let cover = gtk::Picture::new();
        Bar {
            play,
            shuffle: icon_button("media-playlist-shuffle-symbolic", "Shuffle"),
            repeat: icon_button("media-playlist-repeat-symbolic", "Repeat"),
            like: icon_button("emblem-favorite-symbolic", "Like"),
            title,
            artist,
            cover,
            seek,
            at: label("–:––", "subtle"),
            length: label("–:––", "subtle"),
            volume,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greeting_follows_the_hour_as_the_app_says_it() {
        assert_eq!(greeting(5), "Good morning");
        assert_eq!(greeting(12), "Good afternoon");
        assert_eq!(greeting(22), "Good evening");
        assert_eq!(greeting(23), "Still up");
        assert_eq!(greeting(3), "Still up");
    }

    #[test]
    fn times_read_as_the_player_bar_writes_them() {
        assert_eq!(time(187_000), "3:07");
        assert_eq!(time(3_723_000), "1:02:03");
        assert_eq!(time(0), "0:00");
    }
}
