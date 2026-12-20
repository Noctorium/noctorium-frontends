//! The window: Noctorium's state as the wire gives it, the rail down the left, the page beside it and the player bar
//! along the foot, laid out as the Kotlin desktop's `NoctoriumApp` lays them out. Nothing plays here: every button is
//! a command to Noctorium, and what it does comes back as a part of its state.

use crate::icons::{self, Icon};
use crate::look::{self, Look};
use crate::{pages, track_json, widgets};
use eframe::egui::{self, vec2, Align, Color32, Layout, RichText, Sense, Vec2};
use noctorium_client::parts::{Colours, Track};
use noctorium_client::{Client, News, State};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TITLE: &str = "Noctorium";

/// The pages, in the rail's order.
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
}

impl Page {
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
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Page::Home => "🏠",
            Page::Search => "🔍",
            Page::Link => "🔗",
            Page::Library => "📚",
            Page::Downloads => "⬇",
            Page::NowPlaying => "🎵",
            Page::Queue => "☰",
            Page::Connect => "📡",
            Page::Settings => "⚙",
        }
    }
}

/// What this window keeps of its own: where it is, what is typed, and the commands drawn this frame.
pub struct View {
    pub page: Page,
    pub address: String,
    pub look: Look,
    pub search: String,
    pub link: String,
    /// Now playing's panel shows the lyrics rather than what is next.
    pub lyrics_tab: bool,
    /// The song whose lyrics were asked for last, so they are asked for once.
    pub lyrics_asked: Option<String>,
    /// Where the seek bar is held, while it is.
    pub seeking: Option<f32>,
    /// The name being typed for a new playlist, while the Library asks for one.
    pub new_playlist: Option<String>,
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
            lyrics_tab: false,
            lyrics_asked: None,
            seeking: None,
            new_playlist: None,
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
}

pub struct App {
    client: Client,
    shared: Arc<Mutex<Shared>>,
    view: View,
    colours: Option<Colours>,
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
                _ => {}
            }
            if shared.state.apply(&news) || !matches!(news, News::Part(..) | News::Lost) {
                repaint.request_repaint();
            }
        });
        App { client, shared, view: View::new(address), colours: None }
    }

    /// Noctorium's state as this window last heard it.
    pub fn state(&self) -> State {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).state.clone()
    }

    pub fn page(&self) -> Page {
        self.view.page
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
            Ok(Box::new(App::new(cc.egui_ctx.clone(), address)))
        }),
    )
    .map_err(|e| e.to_string())
}

/// Covers, the typeface and the default look, before the first frame.
pub fn prepare(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    look::fonts(ctx);
    Look::night().apply(ctx);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let shared = self.shared.clone();
        let mut shared = shared.lock().unwrap_or_else(|e| e.into_inner());
        for url in shared.open.drain(..) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        for text in shared.copy.drain(..) {
            ctx.copy_text(text);
        }
        let now = Instant::now();
        shared.toasts.retain(|t| t.until > now);
        let state = &shared.state;
        let view = &mut self.view;

        // The look follows Noctorium's, re-applied only when it changes.
        if self.colours.as_ref() != Some(&state.settings.colours) && state.connected {
            view.look = Look::of(&state.settings.colours);
            view.look.apply(ctx);
            self.colours = Some(state.settings.colours.clone());
        }
        icons::set_icon_set(&state.settings.icon_set);
        let title = match state.current() {
            Some(t) if state.playback.status == "playing" => format!("{} · {} — {TITLE}", t.title, t.artist_line),
            _ => TITLE.to_string(),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        let look = view.look;
        egui::TopBottomPanel::bottom("bar")
            .exact_height(74.0)
            .frame(egui::Frame::new().fill(look.page))
            .show_separator_line(false)
            .show(ctx, |ui| widgets::player_bar(ui, view, state));
        egui::SidePanel::left("rail")
            .exact_width(196.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(look.page).inner_margin(egui::Margin::symmetric(16, 18)))
            .show(ctx, |ui| rail(ui, view, state));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(look.page).inner_margin(egui::Margin { left: 16, right: 32, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                if !state.connected {
                    waiting(ui, &look);
                } else {
                    pages::show(ui, view, state);
                }
            });
        toasts(ctx, &look, &shared.toasts);

        for command in view.out.drain(..) {
            self.client.command(command);
        }
        // The position moves on between messages, and a toast leaves by itself.
        if state.playback.status == "playing" || !shared.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

/// Before Noctorium has answered, or while it is gone: the window connects again by itself.
fn waiting(ui: &mut egui::Ui, look: &Look) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 2.0 - 40.0);
            ui.spinner();
            ui.label(RichText::new("Waiting for Noctorium…").font(look::bold(18.0)).color(look.text));
            ui.label(RichText::new("This window shows Noctorium, which plays. It connects again by itself.").color(look.subtext));
        });
    });
}

/// The rail: the mark, the pages, PLAYING, the playlists (pinned first, then liked, with their services' badges), and
/// Settings at the foot.
fn rail(ui: &mut egui::Ui, view: &mut View, state: &State) {
    let look = view.look;
    ui.horizontal(|ui| {
        widgets::mark(ui, 34.0);
        ui.add_space(9.0);
        ui.label(RichText::new("Noctorium").font(look::bold(19.0)).color(look.text));
    });
    let compact = ui.available_height() < 600.0;
    ui.add_space(if compact { 14.0 } else { 26.0 });
    let item = |ui: &mut egui::Ui, view: &mut View, page: Page| {
        if nav_item(ui, &look, page, view.page == page, compact).clicked() {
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
    ui.add_space(if compact { 10.0 } else { 18.0 });
    heading(ui, &look, "PLAYLISTS");
    let settings_height = if compact { 36.0 } else { 48.0 };
    let pinned = &state.library.pinned;
    egui::ScrollArea::vertical()
        .id_salt("rail-playlists")
        .max_height((ui.available_height() - settings_height).max(0.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for local in &state.library.local {
                let first = local.tracks.first();
                let cover = view.cover(first.and_then(|t| t.artwork_url.as_deref()));
                let is_pinned = pinned.contains(&format!("local:{}", local.id));
                if widgets::sidebar_playlist(ui, &look, cover, &local.title, None, is_pinned, false, compact).clicked() {
                    view.open_local(&local.id);
                }
            }
            for playlist in state.sidebar_playlists() {
                let cover = view.cover(playlist.artwork_url.as_deref());
                let is_pinned = pinned.contains(&playlist.key);
                if widgets::sidebar_playlist(ui, &look, cover, &playlist.title, Some(&playlist.provider), is_pinned, playlist.liked, compact).clicked() {
                    view.open_playlist(&playlist.key);
                }
            }
            if state.library.loading && state.library.playlists.is_empty() && state.library.local.is_empty() {
                ui.label(RichText::new("   Loading…").size(12.0).color(look.subtext));
            }
        });
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| item(ui, view, Page::Settings));
}

fn heading(ui: &mut egui::Ui, look: &Look, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new(text).font(look::bold(10.0)).color(look.subtext.gamma_multiply(0.6)));
    });
    ui.add_space(6.0);
}

/// One of the rail's pages, as `NavItem`: lit with the accent's wash when it is the page shown.
fn nav_item(ui: &mut egui::Ui, look: &Look, page: Page, selected: bool, compact: bool) -> egui::Response {
    let height = if compact { 32.0 } else { 44.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let rect = rect.shrink2(vec2(0.0, 2.0));
    if selected {
        ui.painter().rect_filled(rect, 10.0, look.wash(0.32));
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 10.0, look.raised);
    }
    let colour = if selected { look.accent } else { look.subtext };
    let left = rect.left() + 12.0;
    ui.painter().text(egui::pos2(left + 11.0, rect.center().y), egui::Align2::CENTER_CENTER, page.symbol(), look::regular(18.0), colour);
    let font = if selected { look::bold(14.0) } else { look::regular(14.0) };
    ui.painter().text(egui::pos2(left + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, page.label(), font, colour);
    labelled(&response, page.label());
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Names a painted control for screen readers (and the tests), as egui's own buttons are named.
pub fn labelled(response: &egui::Response, label: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
}

/// Noctorium's notices, in the corner above the player bar.
fn toasts(ctx: &egui::Context, look: &Look, toasts: &[Toast]) {
    if toasts.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-20.0, -90.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            for toast in toasts {
                egui::Frame::new()
                    .fill(look.card)
                    .stroke(egui::Stroke::new(1.0_f32, if toast.error { look.error } else { look.line }))
                    .corner_radius(10)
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
    if response.hovered() {
        ui.painter().circle_filled(rect.center(), size / 2.0, look.raised);
    }
    let colour = if active { look.accent } else if response.hovered() { look.text } else { look.subtext };
    icons::paint(ui.painter(), egui::Rect::from_center_size(rect.center(), Vec2::splat(size * 0.52)), icon, colour);
    if active {
        ui.painter().circle_filled(rect.center_bottom() + vec2(0.0, -2.0), 2.0, look.accent);
    }
    labelled(&response, hint);
    response.on_hover_text(hint)
}

/// The filled round button for play and pause.
pub fn play_button(ui: &mut egui::Ui, look: &Look, playing: bool, busy: bool, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let fill = if response.hovered() { look::mix(look.accent, Color32::WHITE, 0.12) } else { look.accent };
    ui.painter().circle_filled(rect.center(), size / 2.0, fill);
    if busy {
        egui::Spinner::new().size(size * 0.42).color(look.on_accent).paint_at(ui, egui::Rect::from_center_size(rect.center(), Vec2::splat(size * 0.42)));
    } else {
        let icon = if playing { Icon::Pause } else { Icon::Play };
        icons::paint(ui.painter(), egui::Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5)), icon, look.on_accent);
    }
    labelled(&response, if playing { "Pause" } else { "Play" });
    response.on_hover_text(if playing { "Pause" } else { "Play" })
}
