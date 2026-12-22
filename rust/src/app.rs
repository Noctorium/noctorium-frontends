//! The window: Noctorium's state as the wire gives it, the rail down the left, the page beside it and the player bar,
//! laid out as the Kotlin desktop's `NoctoriumApp` lays them out. Nothing plays here: every button is a command to
//! Noctorium, and what it does comes back as a part of its state.

use crate::icons::{self, Icon};
use crate::look::{self, Look, Scripts, Typeface};
use crate::playlists::{self, Dialog};
use crate::sound::Sound;
use crate::widgets::{line, paint_cover};
use crate::year::Year;
use crate::{bars, keys, now, pages, seekbar, track_json, widgets};
use eframe::egui::{self, pos2, vec2, Align, Color32, Layout, Rect, RichText, Sense, Vec2};
use noctorium_client::parts::{Settings, Track};
use noctorium_client::{Client, News, State};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TITLE: &str = "Noctorium";

/// The pages, in the rail's order; the last three are reached from Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Search,
    Link,
    Library,
    Downloads,
    NowPlaying,
    Queue,
    Connect,
    Settings,
    Year,
    Account,
    Together,
}

impl Page {
    const ALL: [Page; 12] = [
        Page::Home, Page::Search, Page::Link, Page::Library, Page::Downloads, Page::NowPlaying, Page::Queue, Page::Connect, Page::Settings, Page::Year,
        Page::Account, Page::Together,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Search => "Search",
            Page::Link => "Paste link",
            Page::Library => "Library",
            Page::Downloads => "Downloads",
            Page::NowPlaying => "Now playing",
            Page::Queue => "Queue",
            Page::Connect => "Connect",
            Page::Settings => "Settings",
            Page::Year => "Your year",
            Page::Account => "Your account",
            Page::Together => "Listen together",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::Search => Icon::Search,
            Page::Link => Icon::Link,
            Page::Library => Icon::Library,
            Page::Downloads => Icon::Downloads,
            Page::NowPlaying => Icon::NowPlaying,
            Page::Queue => Icon::Queue,
            Page::Connect => Icon::Connect,
            Page::Settings => Icon::Settings,
            Page::Year => Icon::Insights,
            Page::Account => Icon::Account,
            Page::Together => Icon::People,
        }
    }

    /// Whether Noctorium's rail has it, by its `Destination`'s name.
    fn shown(self, state: &State) -> bool {
        let name = match self {
            Page::NowPlaying => "NOW_PLAYING".to_string(),
            Page::Link => "LINK".to_string(),
            page => page.label().to_uppercase(),
        };
        !state.settings.desktop.hidden_pages.iter().any(|h| *h == name)
    }
}

/// What the panel beside a page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    UpNext,
    Lyrics,
}

/// What this window keeps of its own: where it is, what is typed, and the commands drawn this frame.
pub struct View {
    pub page: Page,
    pub address: String,
    pub look: Look,
    pub search: String,
    pub link: String,
    /// What Settings is searched for, and its group on show.
    pub settings_words: String,
    pub settings_group: &'static str,
    /// What the panel shows, whether Now playing has it out, and whether the other pages do.
    pub panel: Panel,
    pub panel_open: bool,
    pub side_open: bool,
    /// The song whose lyrics were asked for last, so they are asked for once.
    pub lyrics_asked: Option<String>,
    /// Where the seek bar is held, while it is.
    pub seeking: Option<f32>,
    /// What is asked over the page, and the playlist whose songs are being drawn, where they can be changed.
    pub dialog: Option<Dialog>,
    pub within: Option<Value>,
    /// The people looked for, and text to be copied.
    pub people: String,
    pub copy: Option<String>,
    /// The pages before this one, whether this is a page's first frame, and whether it was gone back to.
    pub before: Vec<Page>,
    pub fresh: bool,
    pub went_back: bool,
    drawn: Option<Page>,
    pub caret_in_search: bool,
    /// The player in a small window of its own.
    pub mini: bool,
    /// How much of the page's foot a floating bar covers.
    pub foot: f32,
    /// The visualiser in place of Now playing's cover, what it hears, and what it asked for this frame.
    pub sound_shown: bool,
    pub sound: Sound,
    pub wants_sound: &'static str,
    pub year: Year,
    /// Commands from this frame, sent once it is drawn.
    pub out: Vec<Value>,
}

impl View {
    pub fn new(address: String) -> View {
        View {
            page: Page::Home,
            address,
            look: Look::night(),
            search: String::new(),
            link: String::new(),
            settings_words: String::new(),
            settings_group: "",
            panel: Panel::UpNext,
            panel_open: true,
            side_open: false,
            lyrics_asked: None,
            seeking: None,
            dialog: None,
            within: None,
            people: String::new(),
            copy: None,
            before: Vec::new(),
            fresh: false,
            went_back: false,
            drawn: None,
            caret_in_search: false,
            mini: false,
            foot: 0.0,
            sound_shown: false,
            sound: Sound::default(),
            wants_sound: "NONE",
            year: Year::default(),
            out: Vec::new(),
        }
    }

    /// One of WIRE.md's commands, by its type and fields.
    pub fn send(&mut self, kind: &str, fields: Value) {
        let mut command = if fields.is_object() { fields } else { json!({}) };
        command["type"] = json!(kind);
        self.out.push(command);
    }

    /// Plays `track` with `list` after it, as picked from `origin` (`home`, `search`, `artist`...).
    pub fn play(&mut self, track: &Track, list: &[Track], origin: &str) {
        let list: Vec<Value> = list.iter().map(track_json).collect();
        self.send("play", json!({ "track": track_json(track), "list": list, "origin": origin }));
    }

    /// Sends a command that takes one song.
    pub fn with_track(&mut self, kind: &str, track: &Track) {
        self.send(kind, json!({ "track": track_json(track) }));
    }

    /// A cover: the service's own address, loaded here as the web player loads it; anything else through Noctorium.
    pub fn cover(&self, artwork: Option<&str>) -> Option<String> {
        // Noctorium's /api/cover gives the playing song's cover whatever `url` it is asked for (0.70.0), so the
        // services' https addresses are fetched directly.
        let artwork = artwork.filter(|a| !a.is_empty())?;
        if artwork.starts_with("https://") || artwork.starts_with("http://") {
            Some(artwork.to_string())
        } else {
            noctorium_client::cover_address(&self.address, artwork)
        }
    }

    /// A service's playlist, opened in the Library as Noctorium's own window opens it.
    pub fn open_playlist(&mut self, key: &str) {
        self.send("openPlaylist", json!({ "key": key }));
        self.page = Page::Library;
    }

    pub fn open_local(&mut self, id: &str) {
        self.send("openLocal", json!({ "id": id }));
        self.page = Page::Library;
    }

    /// An artist's page on their service, from their name under a song.
    pub fn open_artist(&mut self, track: &Track, name: &str) {
        let provider = track.artists.iter().find(|a| a.name == name).map_or(track.provider.as_str(), |a| a.provider.as_str());
        self.send("openArtist", json!({ "provider": provider, "name": name, "sourceUrl": track.source_url }));
        self.page = Page::Library;
    }

    /// Notes the page this frame shows, and the one it came from.
    fn turned(&mut self) {
        self.fresh = self.drawn != Some(self.page);
        let from = self.drawn.replace(self.page);
        if let Some(from) = from.filter(|_| self.fresh && !self.went_back) {
            self.before.push(from);
            if self.before.len() > 50 {
                self.before.remove(0);
            }
        }
        self.went_back = false;
    }

    /// Whether the panel is out on this page, showing `panel`.
    pub fn shows(&self, panel: Panel) -> bool {
        self.panel == panel && if self.page == Page::NowPlaying { self.panel_open } else { self.side_open }
    }

    /// The bar's Queue and Lyrics buttons: `panel` out beside the page, or away again.
    pub fn toggle_panel(&mut self, panel: Panel) {
        let open = !self.shows(panel);
        self.panel = panel;
        if self.page == Page::NowPlaying {
            self.panel_open = open;
        } else {
            self.side_open = open;
        }
    }
}

struct Toast {
    text: String,
    error: bool,
    until: Instant,
}

/// What the connection's thread hands the window.
#[derive(Default)]
struct Shared {
    state: State,
    toasts: Vec<Toast>,
    /// Addresses to open and text to copy, which only the drawing thread can do.
    open: Vec<String>,
    copy: Vec<String>,
    /// The latest of what the music sounds like, for the visualiser.
    sound: Option<(Vec<f32>, Vec<f32>, Vec<f32>)>,
    /// The scripts written in anything Noctorium has sent, and the typeface it was asked for.
    scripts: Scripts,
    typeface: Option<(String, Typeface)>,
}

pub struct App {
    client: Client,
    shared: Arc<Mutex<Shared>>,
    view: View,
    settings: Option<Settings>,
    /// The typeface's file and the scripts the window's letters are made for.
    lettered: (Option<String>, Scripts),
    asked_typeface: Option<String>,
    heard: &'static str,
    /// Where the floating bar was drawn, which is all of it that takes the pointer.
    bar: Rect,
    hidden: bool,
    /// eframe's note of the window's place, from when it last had one.
    place: String,
}

impl App {
    pub fn new(ctx: egui::Context, address: String) -> App {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (heard, repaint) = (shared.clone(), ctx.clone());
        let client = Client::connect(&address, move |news| {
            let mut shared = heard.lock().unwrap_or_else(|e| e.into_inner());
            match &news {
                News::Notice(text, error) => shared.toasts.push(Toast {
                    text: text.clone(),
                    error: *error,
                    until: Instant::now() + Duration::from_secs(if *error { 6 } else { 4 }),
                }),
                News::Open(url) => shared.open.push(url.clone()),
                News::Copy(text) => shared.copy.push(text.clone()),
                News::Sound { bands, peaks, rms } => {
                    // Drawn at the visualiser's own pace.
                    shared.sound = Some((bands.clone(), peaks.clone(), rms.clone()));
                    return;
                }
                News::Part(name, value) if name != "settings" => shared.scripts = shared.scripts.or(Scripts::of(value)),
                _ => {}
            }
            if shared.state.apply(&news) || !matches!(news, News::Part(..) | News::Lost) {
                repaint.request_repaint();
            }
        });
        App { client, shared, view: View::new(address), settings: None, lettered: (None, Scripts::default()), asked_typeface: None, heard: "NONE", bar: Rect::NOTHING, hidden: false, place: String::new() }
    }

    /// Noctorium's state as this window last heard it.
    pub fn state(&self) -> State {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).state.clone()
    }

    pub fn page(&self) -> Page {
        self.view.page
    }

    /// One of WIRE.md's commands, for the tests.
    pub fn command(&self, kind: &str, fields: Value) {
        self.client.send(kind, fields);
    }

    /// Opens on the page the window was closed on.
    fn remember(&mut self, storage: Option<&dyn eframe::Storage>) {
        self.place = storage.and_then(|s| s.get_string("window")).unwrap_or_default();
        let last = storage.and_then(|s| s.get_string("page"));
        if let Some(page) = Page::ALL.into_iter().find(|p| Some(p.label()) == last.as_deref()) {
            self.view.page = page;
        }
    }

    /// The colours, corners, text size and typeface, set again only when Noctorium's change.
    fn dress(&mut self, ctx: &egui::Context, state: &State, scripts: Scripts, typeface: Option<&(String, Typeface)>) {
        let settings = &state.settings;
        let wanted = settings.desktop.font_file.clone();
        if self.settings.as_ref() != Some(settings) && state.connected {
            look::set_scales(settings);
            self.view.look = Look::of(&settings.colours);
            self.view.look.apply(ctx, settings.animations);
            icons::set_icon_set(&settings.icon_set);
            self.settings = Some(settings.clone());
        }
        if self.asked_typeface != wanted {
            self.asked_typeface = wanted.clone();
            if let Some(file) = wanted.clone() {
                let (shared, address, ctx, bold) = (self.shared.clone(), self.view.address.clone(), ctx.clone(), settings.desktop.font_bold_file.clone());
                let _ = std::thread::Builder::new().name("typeface".into()).spawn(move || {
                    let fetch = |file: &str| {
                        let url = noctorium_client::font_address(&address, file)?;
                        ehttp::fetch_blocking(&ehttp::Request::get(url)).ok().filter(|r| r.ok && r.bytes.len() > 1000).map(|r| r.bytes)
                    };
                    if let Some(regular) = fetch(&file) {
                        let bold = bold.as_deref().and_then(fetch);
                        shared.lock().unwrap_or_else(|e| e.into_inner()).typeface = Some((file, (regular, bold)));
                        ctx.request_repaint();
                    }
                });
            }
        }
        // The system's own until the chosen one has come.
        let chosen = typeface.filter(|(file, _)| Some(file) == wanted.as_ref());
        let lettered = (chosen.map(|c| c.0.clone()), scripts);
        if self.lettered != lettered {
            look::fonts(ctx, chosen.map(|c| &c.1), scripts);
            self.lettered = lettered;
        }
    }
}

/// Opens the window on Noctorium at `address`: wgpu first, OpenGL where wgpu finds nothing (`NOCTORIUM_RENDERER=glow` for it alone).
pub fn run(address: String) -> Result<(), String> {
    let wanted_glow = std::env::var("NOCTORIUM_RENDERER").is_ok_and(|r| r.eq_ignore_ascii_case("glow"));
    let order = if wanted_glow { vec![eframe::Renderer::Glow] } else { vec![eframe::Renderer::Wgpu, eframe::Renderer::Glow] };
    let mut failures = Vec::new();
    for renderer in order {
        match open_window(address.clone(), renderer) {
            Ok(()) => return Ok(()),
            Err(why) => failures.push(format!("{renderer:?}: {why}")),
        }
    }
    Err(failures.join("\n"))
}

fn open_window(address: String, renderer: eframe::Renderer) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_app_id("noctorium-rust")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([860.0, 560.0])
            .with_icon(widgets::app_icon()),
        renderer,
        #[cfg(windows)]
        wgpu_options: {
            use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
            let mut setup = WgpuSetupCreateNew::default();
            // Vulkan kept a core busy with the window idle (AMD, 2026-12); DirectX 12 does not. WGPU_BACKEND still wins.
            setup.instance_descriptor.backends = eframe::wgpu::Backends::from_env().unwrap_or(eframe::wgpu::Backends::DX12);
            WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(setup), ..Default::default() }
        },
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            prepare(&cc.egui_ctx);
            let mut app = App::new(cc.egui_ctx.clone(), address);
            app.remember(cc.storage);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}

/// The icons' loader, the typeface and the default look, before the first frame.
pub fn prepare(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    look::fonts(ctx, None, Scripts::default());
    Look::night().apply(ctx, true);
}

impl eframe::App for App {
    /// The window's size and place are eframe's to keep; the page is added to them.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("page", self.view.page.label().to_string());
        // Minimised, the window has no size, and would open the next time as a speck.
        if self.hidden {
            storage.set_string("window", self.place.clone());
        } else {
            self.place = storage.get_string("window").unwrap_or_default();
        }
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let shared = self.shared.clone();
        let mut shared = shared.lock().unwrap_or_else(|e| e.into_inner());
        for url in shared.open.drain(..) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        for text in shared.copy.drain(..) {
            ctx.copy_text(text);
        }
        if let Some((bands, peaks, rms)) = shared.sound.take() {
            (self.view.sound.bands, self.view.sound.peaks, self.view.sound.rms) = (bands, peaks, rms);
        }
        let clock = Instant::now();
        shared.toasts.retain(|t| t.until > clock);
        let shared = &*shared;
        let state = &shared.state;
        self.dress(ctx, state, shared.scripts, shared.typeface.as_ref());
        let title = match state.current() {
            Some(t) if state.playback.status == "playing" => format!("{} · {} — {TITLE}", t.title, t.artist_line),
            _ => TITLE.to_string(),
        };
        if ctx.input(|i| i.viewport().title.as_deref() != Some(&title)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }

        if state.connected {
            keys::listen(ctx, &mut self.view, state);
        }
        self.view.turned();
        let look = self.view.look;
        self.view.wants_sound = "NONE";
        let top = state.settings.desktop.bar_position == "TOP";
        let (tall, floats) = (bars::height(state), bars::floats(state) && state.connected);
        egui::SidePanel::left("rail")
            .exact_width(196.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(look.page).inner_margin(egui::Margin { left: 16, right: 16, top: 18, bottom: 12 }))
            .show(ctx, |ui| rail(ui, &mut self.view, state));
        if !floats {
            let panel = if top { egui::TopBottomPanel::top("bar") } else { egui::TopBottomPanel::bottom("bar") };
            panel.exact_height(tall).frame(egui::Frame::new().fill(look.page)).show_separator_line(false).show(ctx, |ui| {
                let rect = ui.max_rect();
                bars::show(ui, &mut self.view, state, rect);
            });
        }
        let page = self.view.page;
        if self.view.side_open && page != Page::NowPlaying && state.connected {
            egui::SidePanel::right("beside")
                .exact_width(340.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(look.panel).inner_margin(18))
                .show(ctx, |ui| match state.current().cloned() {
                    Some(track) => {
                        now::panel_song(ui, &mut self.view, &track);
                        now::panel(ui, &mut self.view, state, &track);
                    }
                    None => widgets::empty(ui, &look, "Nothing playing", "Choose a song, and what follows it shows here."),
                });
        }
        self.view.foot = if floats && !top { tall } else { 0.0 };
        let inset = if floats && top { tall as i8 } else { 0 };
        let margin = if page == Page::NowPlaying { egui::Margin::ZERO } else { egui::Margin { left: 16, right: 32, top: inset, bottom: 0 } };
        let area = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(look.page).inner_margin(margin))
            .show(ctx, |ui| {
                if !state.connected {
                    waiting(ui, &look);
                } else {
                    // A page fades in as it is opened.
                    let came = fade(ui.ctx(), page, state.settings.animations);
                    ui.set_opacity(came);
                    pages::show(ui, &mut self.view, state);
                }
            })
            .response
            .rect;
        if floats {
            let place = if top { Rect::from_min_size(area.min, vec2(area.width(), tall)) } else { Rect::from_min_max(pos2(area.left(), area.bottom() - tall), area.max) };
            let at = if place.contains_rect(self.bar) { self.bar.min } else { place.min };
            egui::Area::new(egui::Id::new("bar")).order(egui::Order::Middle).fixed_pos(at).constrain(false).show(ctx, |ui| {
                ui.set_clip_rect(place);
                self.bar = bars::show(ui, &mut self.view, state, place);
                ui.allocate_rect(self.bar, Sense::hover());
            });
        }
        toasts(ctx, &look, &shared.toasts, if top { 20.0 } else { tall + 16.0 });
        if self.view.mini {
            let window = egui::ViewportBuilder::default()
                .with_title("Noctorium — mini player")
                .with_inner_size([400.0, 140.0])
                .with_resizable(false)
                .with_always_on_top()
                .with_icon(widgets::app_icon());
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("mini"), window, |ctx, _| {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(look.page)).show(ctx, |ui| bars::mini_player(ui, &mut self.view, state));
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.view.mini = false;
                }
            });
        }

        playlists::show(ctx, &mut self.view);
        if let Some(text) = self.view.copy.take() {
            ctx.copy_text(text);
        }
        if self.heard != self.view.wants_sound {
            self.heard = self.view.wants_sound;
            self.view.send("analysis", json!({ "kind": self.heard }));
        }
        for command in self.view.out.drain(..) {
            self.client.command(command);
        }
        // Drawn again only for what moves, and not at all while nobody can see it.
        let (minimised, closing) = ctx.input(|i| (i.viewport().minimized == Some(true), i.viewport().close_requested()));
        self.hidden = minimised;
        if minimised && !self.view.mini {
            // It closes on the frame after the one that heard it should.
            if closing {
                ctx.request_repaint();
            }
            return;
        }
        if state.playback.status == "playing" {
            ctx.request_repaint_after(next_move(state, ctx.screen_rect().width() * ctx.pixels_per_point()));
        }
        if let Some(first) = shared.toasts.iter().map(|t| t.until).min() {
            ctx.request_repaint_after(first.saturating_duration_since(clock) + Duration::from_millis(5));
        }
    }
}

/// How long until the seek bar or its clock next looks different, `wide` pixels across at most.
fn next_move(state: &State, wide: f32) -> Duration {
    if seekbar::moves(state) {
        return Duration::from_millis(33);
    }
    let a_pixel = seekbar::duration(state) as f32 / wide.max(1.0);
    let a_second = 1005 - state.position_ms() % 1000;
    Duration::from_millis((a_pixel.max(250.0) as u64).min(a_second))
}

/// 0 to 1 over the first moment on `page`.
fn fade(ctx: &egui::Context, page: Page, moving: bool) -> f32 {
    let id = egui::Id::new("page-since");
    let now = ctx.input(|i| i.time);
    let (last, since) = ctx.data(|d| d.get_temp::<(Page, f64)>(id)).unwrap_or((page, f64::MIN));
    let since = if last == page { since } else { now };
    ctx.data_mut(|d| d.insert_temp(id, (page, since)));
    let along = ((now - since) / 0.16).clamp(0.0, 1.0) as f32;
    if !moving {
        return 1.0;
    }
    if along < 1.0 {
        ctx.request_repaint();
    }
    along
}

/// Before Noctorium has answered, or while it is gone: the window connects again by itself.
fn waiting(ui: &mut egui::Ui, look: &Look) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 2.0 - 40.0);
        ui.spinner();
        ui.add_space(8.0);
        ui.label(RichText::new("Waiting for Noctorium…").font(look::bold(18.0)).color(look.text));
        ui.label(RichText::new("This window shows Noctorium, which plays. It connects again by itself.").color(look.subtext));
    });
}

/// The rail: the mark, the pages, PLAYING, the playlists (pinned first, then liked, with their services' badges), and
/// Settings at the foot where Home does not have it.
fn rail(ui: &mut egui::Ui, view: &mut View, state: &State) {
    let look = view.look;
    let compact = ui.available_height() < 640.0;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.horizontal(|ui| {
        widgets::mark(ui, 34.0);
        ui.add_space(9.0);
        ui.label(RichText::new("Noctorium").font(look::bold(19.0)).color(look.text));
    });
    ui.add_space(if compact { 14.0 } else { 24.0 });
    let item = |ui: &mut egui::Ui, view: &mut View, page: Page| {
        if page.shown(state) && nav_item(ui, &look, page, view.page == page, compact).clicked() {
            view.page = page;
        }
    };
    for page in [Page::Home, Page::Search, Page::Link, Page::Library, Page::Downloads] {
        item(ui, view, page);
    }
    ui.add_space(if compact { 10.0 } else { 18.0 });
    heading(ui, &look, "PLAYING");
    for page in [Page::NowPlaying, Page::Queue, Page::Connect] {
        item(ui, view, page);
    }
    let settings_here = !matches!(state.settings.settings_button.as_str(), "" | "home");
    let foot = if settings_here { if compact { 36.0 } else { 52.0 } } else { 0.0 };
    if state.settings.desktop.sidebar_playlists.unwrap_or(true) {
        ui.add_space(if compact { 10.0 } else { 18.0 });
        heading(ui, &look, "PLAYLISTS");
        let pinned = &state.library.pinned;
        let height = (ui.available_height() - foot).max(0.0);
        egui::ScrollArea::vertical().id_salt("rail-playlists").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            for local in &state.library.local {
                let cover = view.cover(local.artwork_url.as_deref().or(local.tracks.first().and_then(|t| t.artwork_url.as_deref())));
                let is_pinned = pinned.contains(&format!("local:{}", local.id));
                let row = widgets::sidebar_playlist(ui, &look, cover, &local.title, None, is_pinned, false, compact);
                if row.clicked() {
                    view.open_local(&local.id);
                }
                row.context_menu(|ui| playlists::local_menu(ui, view, state, local));
            }
            for playlist in state.sidebar_playlists() {
                let cover = view.cover(playlist.artwork_url.as_deref());
                let is_pinned = pinned.contains(&playlist.key);
                let row = widgets::sidebar_playlist(ui, &look, cover, &playlist.title, Some(&playlist.provider), is_pinned, playlist.liked, compact);
                if row.clicked() {
                    view.open_playlist(&playlist.key);
                }
                row.context_menu(|ui| playlists::menu(ui, view, state, playlist));
            }
            if state.library.loading && state.library.playlists.is_empty() && state.library.local.is_empty() {
                ui.label(RichText::new("   Loading…").font(look::regular(12.0)).color(look.subtext));
            }
        });
    }
    if settings_here {
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| item(ui, view, Page::Settings));
    }
}

fn heading(ui: &mut egui::Ui, look: &Look, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new(text).font(look::bold(10.0)).extra_letter_spacing(1.0).color(look.subtext.gamma_multiply(0.6)));
    });
    ui.add_space(6.0);
}

/// One of the rail's pages, as `NavItem`: lit with the accent's wash when it is the page shown.
fn nav_item(ui: &mut egui::Ui, look: &Look, page: Page, selected: bool, compact: bool) -> egui::Response {
    let height = if compact { 34.0 } else { 52.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let rect = rect.shrink2(vec2(0.0, if compact { 1.0 } else { 3.0 }));
    let on = ui.ctx().animate_bool(response.id, selected);
    let hover = ui.ctx().animate_bool(response.id.with("hover"), response.hovered());
    ui.painter().rect_filled(rect, look::corner(11.0), look.ink(0.06 * hover * (1.0 - on)));
    ui.painter().rect_filled(rect, look::corner(11.0), look.accent.gamma_multiply(0.2 * on));
    let colour = look::mix(look.subtext, look.accent, on);
    let side = if compact { 20.0 } else { 24.0 };
    let place = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(side));
    icons::paint(ui.painter(), place, page.icon(), colour);
    let size = if compact { 14.0 } else { 16.0 };
    let font = if selected { look::semibold(size) } else { look::regular(size) };
    line(ui.painter(), pos2(rect.left() + 48.0, rect.center().y), page.label(), font, colour, rect.width() - 52.0);
    labelled(&response, page.label());
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The listener's own picture, or the first letter of their name.
pub fn avatar(ui: &mut egui::Ui, view: &View, state: &State, size: f32) -> egui::Response {
    let look = view.look;
    let account = state.raw.get("account").unwrap_or(&Value::Null);
    let signed_in = account["signedIn"].as_bool().unwrap_or(false);
    let name = account["name"].as_str().or(account["username"].as_str()).unwrap_or_default();
    let (picture, name) = if signed_in { (account["avatar"].as_str().unwrap_or_default(), name) } else { ("", "") };
    let response = face(ui, view, picture, name, size).interact(Sense::click());
    if response.hovered() {
        ui.painter().circle_stroke(response.rect.center(), size / 2.0, egui::Stroke::new(2.0_f32, look.accent));
    }
    labelled(&response, "Your account");
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Somebody's picture, round: the first letter of their name without one, and a head without either.
pub fn face(ui: &mut egui::Ui, view: &View, picture: &str, name: &str, size: f32) -> egui::Response {
    let look = view.look;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    match (view.cover(Some(picture)), name.chars().next()) {
        (Some(url), _) => {
            // Round whatever the corners are set to.
            let px = (size * ui.ctx().pixels_per_point()).round() as u32;
            match crate::covers::texture(ui.ctx(), &url, px, px) {
                Some(texture) => widgets::paint_texture(ui.painter(), rect, texture, size / 2.0, Color32::WHITE),
                None => paint_cover(ui, &look, None, rect, 100.0, Icon::Person),
            }
        }
        (None, Some(letter)) => {
            ui.painter().circle_filled(rect.center(), size / 2.0, look.wash(0.4));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, letter.to_uppercase(), look::bold(size * 0.45), look.text);
        }
        _ => {
            ui.painter().circle_filled(rect.center(), size / 2.0, look.ink(0.1));
            icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(size * 0.6)), Icon::Person, look.subtext);
        }
    }
    response
}

/// Names a painted control for screen readers (and the tests), as egui's own buttons are named.
pub fn labelled(response: &egui::Response, label: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
}

/// Noctorium's notices, in the corner clear of the player bar.
fn toasts(ctx: &egui::Context, look: &Look, toasts: &[Toast], up: f32) {
    if toasts.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::new("toasts")).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-20.0, -up)).order(egui::Order::Foreground).show(ctx, |ui| {
        for toast in toasts {
            egui::Frame::new()
                .fill(look.card)
                .stroke(egui::Stroke::new(1.0_f32, if toast.error { look.error } else { look.line }))
                .corner_radius(look::radius(10.0))
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_max_width(360.0);
                    let colour = if toast.error { look.error } else { look.text };
                    ui.label(RichText::new(&toast.text).color(colour));
                });
            ui.add_space(6.0);
        }
    });
}

/// A small round icon button, as the Kotlin bar's `IconButton`: lit when `active`.
pub fn icon_button(ui: &mut egui::Ui, look: &Look, icon: Icon, size: f32, active: bool, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    let press = if response.is_pointer_button_down_on() { 0.06 } else { 0.0 };
    ui.painter().circle_filled(rect.center(), size / 2.0, look.ink(0.08 * hover + press));
    let colour = if active { look.accent } else { look::mix(look.subtext, look.text, hover) };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat((size * 0.54).round())), icon, colour);
    labelled(&response, hint);
    response.on_hover_text(hint)
}

/// The filled round button for play and pause.
pub fn play_button(ui: &mut egui::Ui, look: &Look, playing: bool, busy: bool, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover = ui.ctx().animate_bool(response.id, response.hovered());
    ui.painter().circle_filled(rect.center(), size / 2.0, look::mix(look.accent, Color32::WHITE, 0.12 * hover));
    let inside = Rect::from_center_size(rect.center(), Vec2::splat((size * 0.54).round()));
    if busy {
        egui::Spinner::new().size(size * 0.42).color(look.on_accent).paint_at(ui, inside);
    } else {
        icons::paint(ui.painter(), inside, if playing { Icon::Pause } else { Icon::Play }, look.on_accent);
    }
    labelled(&response, if playing { "Pause" } else { "Play" });
    response.on_hover_text(if playing { "Pause" } else { "Play" })
}
