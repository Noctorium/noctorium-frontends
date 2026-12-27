//! The window and what happens in it: Noctorium's news comes in, what is pressed goes out as commands, and the screens
//! are filled again where something changed (`fill`). Nothing runs while nothing changes.

use crate::menus::{Ask, Line};
use crate::{fill, look, paint, pictures};
use crate::{AppWindow, Bridge, Find, Go, Kept, Lyrics, MiniWindow, Now, Over, Pictures, Player, Set, Smart, Stage, Typing, Volume};
use noctorium_client::desktop::settings::{change, clock as clock_text, minute_of, options, Kind, PARTS, SETTINGS};
use noctorium_client::desktop::year::{leaves, Leaf};
use noctorium_client::desktop::{bars, lyrics_are_for, seekbar, track_json, volume as sums, Page};
use noctorium_client::parts::{Library, Settings, Track};
use noctorium_client::{Client, News, State};
use serde_json::{json, Value};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const TITLE: &str = "Noctorium";

/// What is done to the window once the app is let go of, as it may call back into it.
type After = Box<dyn FnOnce(&AppWindow)>;

pub struct App {
    pub win: AppWindow,
    pub mini: Option<MiniWindow>,
    pub address: String,
    /// None in the tests that only draw.
    client: Option<Client>,
    /// What was sent, where nobody is there to send it to.
    pub sent: Vec<Value>,
    pub state: State,
    /// The parts of the state the screens have not caught up with.
    pub dirty: HashSet<String>,
    pub told: fill::Told,
    /// The settings the window is dressed in.
    pub settings: Option<Settings>,
    pub font: SharedString,
    fonts: (Option<String>, Option<String>),
    pub rev: i32,
    pub icons: i32,
    pub lead: (Color, Color),
    /// The pages before this one, for going back.
    before: Vec<i32>,
    /// Something was written in the search box, which is then the listener's own.
    pub typed: bool,
    pub group: &'static str,
    /// None until asked for; then its pages, or none with too few plays.
    pub year: Option<Option<Vec<Leaf>>>,
    year_asked: bool,
    pub toasts: Vec<(String, bool, Instant)>,
    pub sound: paint::Sound,
    pub drawn: Instant,
    heard: &'static str,
    lyrics_asked: String,
    link: (String, Instant),
    pub ask: Option<Ask>,
    pub menu: Vec<Line>,
    pub after: Vec<After>,
    started: Instant,
    clock: Timer,
    dance: Timer,
    toast: Timer,
    sure: Timer,
    minute: Timer,
}

thread_local! {
    static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
    /// The part of the state the player bar's buttons and the volume are drawn from, for what the window asks as it draws.
    static DRAWN_FROM: RefCell<State> = RefCell::new(State::default());
}

/// Does something with the app, then shows what came of it.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    let app = APP.with_borrow(Clone::clone)?;
    let (out, after, win) = {
        // Never held while the window calls back: whatever could make it do so waits in `after`.
        let Ok(mut app) = app.try_borrow_mut() else {
            debug_assert!(false, "the window called back while it was being filled");
            return None;
        };
        let out = f(&mut app);
        app.show();
        (out, std::mem::take(&mut app.after), app.win.clone_strong())
    };
    after.into_iter().for_each(|run| run(&win));
    Some(out)
}

/// Opens the window on Noctorium at `address`, and stays until it is closed.
pub fn run(address: String) -> Result<(), String> {
    let kept = Place::read();
    let win = open(address).map_err(|e| e.to_string())?;
    if let Some(place) = &kept {
        place.put(&win);
    }
    connect();
    win.show().map_err(|e| e.to_string())?;
    let shown = win.as_weak();
    Timer::single_shot(Duration::from_millis(50), move || {
        if let Some(win) = shown.upgrade() {
            Place::on_a_screen(&win);
        }
    });
    let ran = slint::run_event_loop().map_err(|e| e.to_string());
    let _ = win.hide();
    APP.set(None);
    ran
}

/// Starts listening to Noctorium.
pub fn connect() {
    with(|app| {
        app.client = Some(Client::connect(&app.address, |news| {
            let _ = slint::invoke_from_event_loop(move || {
                with(|app| app.hear(news));
            });
        }));
    });
}

/// The window, ready to be filled, with everything in it going to the app. Not shown yet.
pub fn open(address: String) -> Result<AppWindow, slint::PlatformError> {
    let win = AppWindow::new()?;
    let font = default_font();
    let app = App {
        win: win.clone_strong(),
        mini: None,
        address,
        client: None,
        sent: Vec::new(),
        state: State::default(),
        dirty: HashSet::from(["all".to_string()]),
        told: Default::default(),
        settings: None,
        font,
        fonts: (None, None),
        rev: 1,
        icons: 1,
        lead: (look::now().accent, look::now().wash(0.35)),
        before: Vec::new(),
        typed: false,
        group: fill::FIRST_GROUP,
        year: None,
        year_asked: false,
        toasts: Vec::new(),
        sound: Default::default(),
        drawn: Instant::now(),
        heard: "NONE",
        lyrics_asked: String::new(),
        link: (String::new(), Instant::now()),
        ask: None,
        menu: Vec::new(),
        after: Vec::new(),
        started: Instant::now(),
        clock: Timer::default(),
        dance: Timer::default(),
        toast: Timer::default(),
        sure: Timer::default(),
        minute: Timer::default(),
    };
    APP.set(Some(Rc::new(RefCell::new(app))));
    pictures::when_covers_come(covers_came);
    drawing(&win.global::<Pictures>(), &win.global::<Player>(), &win.global::<Volume>());
    pressing(&win.global::<Bridge>(), &win.global::<Go>());
    own(&win);
    watch(&win);
    with(|app| {
        app.win.global::<Now>().set_volume(1.0);
        app.minute.start(TimerMode::Repeated, Duration::from_secs(5), || {
            with(|app| {
                // The taskbar bar's clock, and Home's greeting.
                let now = App::time();
                if app.win.global::<Player>().get_time() != now {
                    app.win.global::<Player>().set_time(now);
                    app.dirty.insert("home".into());
                }
            });
        });
        app.win.global::<Player>().set_time(App::time());
    });
    Ok(win)
}

/// Segoe UI is Windows' own; elsewhere Inter, which comes with the program.
fn default_font() -> SharedString {
    if cfg!(windows) {
        return "Segoe UI".into();
    }
    for bytes in [&include_bytes!("../../rust/assets/fonts/inter_regular.ttf")[..], &include_bytes!("../../rust/assets/fonts/inter_bold.ttf")[..]] {
        register(bytes.to_vec(), "Noctorium Inter", None);
    }
    "Noctorium Inter".into()
}

fn register(bytes: Vec<u8>, family: &str, weight: Option<f32>) {
    use slint::fontique_012::{fontique, shared_collection};
    let named = fontique::FontInfoOverride { family_name: Some(family), weight: weight.map(fontique::FontWeight::new), ..Default::default() };
    shared_collection().register_fonts(fontique::Blob::new(std::sync::Arc::new(bytes)), Some(named));
}

// ------------------------------------------------------------------------------------------------- what is drawn here

fn drawing(pictures: &Pictures, player: &Player, volume: &Volume) {
    pictures.on_icon(|which, _| pictures::icon(which));
    pictures.on_mark(|provider| pictures::mark(&provider));
    pictures.on_mark_colour(|provider, _| pictures::mark_colour(&provider));
    pictures.on_name_of(|provider| if provider.is_empty() { "".into() } else { noctorium_client::desktop::marks::name(&provider).into() });
    pictures.on_cover(|url, w, h, r, _| pictures::cover(&url, w, h, r));
    pictures.on_logo(pictures::logo);
    player.on_shown(|style, narrow, tight, _| {
        let has = DRAWN_FROM.with_borrow(|state| bars::buttons(state, &style, narrow, tight));
        let is = |name| has.contains(&name);
        crate::Shown {
            shuffle: is("SHUFFLE"),
            repeat: is("REPEAT"),
            like: is("LIKE"),
            lyrics: is("LYRICS"),
            queue: is("QUEUE"),
            sleep: is("SLEEP_TIMER"),
            volume: is("VOLUME"),
            speed: is("SPEED"),
            devices: is("DEVICES"),
            stop: is("STOP"),
        }
    });
    player.on_seek(|style, w, h, along, head, hot, phase, amplitude, key, duration, _| {
        let song = paint::Song { fraction: along, head, key: &key, duration_ms: duration as u64, phase, amplitude, hot };
        model(paint::seek(&look::now(), &style, w, h, &song))
    });
    player.on_seek_to(|along| {
        with(|app| app.seek((along as f64 * seekbar::duration(&app.state) as f64) as u64));
    });
    let style = || DRAWN_FROM.with_borrow(|state| sums::volume_look(state).style.to_string());
    volume.on_face(move |shape, w, h, level, hot, _| {
        let style = style();
        model(paint::face(&look::now().volume(&style), &style, &shape, w, h, level, hot))
    });
    volume.on_lit(move |level, _| {
        let style = style();
        look::lit(&look::now().volume(&style), &style, level)
    });
    volume.on_turned(sums::turned);
    volume.on_set(|level| {
        with(|app| app.set_volume(level));
    });
    volume.on_notch(|by| {
        with(|app| {
            let step = sums::volume_look(&app.state).step;
            app.set_volume(sums::stepped(app.state.playback.volume, step, by));
        });
    });
    volume.on_set_boost(|percent| {
        with(|app| app.send("boostPercent", json!({ "percent": f64::from(percent.round()) })));
    });
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Covers have come: they are asked for again, and the colours the big ones give with them.
fn covers_came() {
    with(|app| {
        for pictures in [Some(app.win.global::<Pictures>()), app.mini.as_ref().map(|m| m.global::<Pictures>())].into_iter().flatten() {
            pictures.set_covers(pictures.get_covers().wrapping_add(1));
        }
        app.dirty.insert("covers".into());
    });
}

// ------------------------------------------------------------------------------------------------- what is pressed

/// A number as the wire takes it: whole ones without a point.
fn number(value: f32) -> Value {
    if value.fract() == 0.0 { json!(value as i64) } else { json!((f64::from(value) * 1000.0).round() / 1000.0) }
}

fn pressing(bridge: &Bridge, go: &Go) {
    bridge.on_send(|kind| {
        with(|app| app.send(&kind, json!({})));
    });
    bridge.on_send_text(|kind, field, value| {
        with(|app| app.send(&kind, json!({ field.as_str(): value.as_str() })));
    });
    bridge.on_send_number(|kind, field, value| {
        with(|app| app.send(&kind, json!({ field.as_str(): number(value) })));
    });
    bridge.on_send_flag(|kind, field, value| {
        with(|app| app.send(&kind, json!({ field.as_str(): value })));
    });
    bridge.on_play(|list, i| {
        with(|app| app.play_from(&list, i as usize));
    });
    bridge.on_song(|what, list, i| {
        with(|app| {
            let Some(track) = app.songs_in(&list).into_iter().nth(i as usize) else { return };
            match what.as_str() {
                "cancelDownload" => app.send("cancelDownload", json!({ "key": track.key })),
                what => app.with_track(what, &track),
            }
        });
    });
    bridge.on_song_menu(|list, i, x, y| {
        with(|app| app.song_menu(&list, i as usize, x, y));
    });
    bridge.on_artist(|list, i, name| {
        with(|app| {
            if let Some(track) = app.songs_in(&list).into_iter().nth(i as usize) {
                app.open_artist(&track, &name);
            }
        });
    });
    bridge.on_open_list(|key| {
        with(|app| app.open_list(&key));
    });
    bridge.on_list_menu(|key, x, y| {
        with(|app| app.list_menu(&key, x, y));
    });
    bridge.on_menu(|which, x, y| {
        with(|app| app.button_menu(&which, x, y));
    });
    bridge.on_play_open(|shuffle| {
        with(|app| app.play_open(shuffle));
    });
    bridge.on_move(|list, from, to| {
        with(|app| {
            let mut fields = match (list.as_str(), app.within()) {
                ("queue", _) => json!({}),
                (_, Some(within)) => within,
                _ => return,
            };
            if to < 0 || to as usize >= app.songs_in(&list).len() {
                return;
            }
            (fields["from"], fields["to"]) = (json!(from), json!(to));
            app.send(if list == "queue" { "moveQueue" } else { "movePlaylistTrack" }, fields);
        });
    });
    bridge.on_dialog(|which| {
        with(|app| app.new_playlist(which == "smart"));
    });
    bridge.on_copy(|text| {
        with(|app| app.copy(text.as_str()));
    });
    bridge.on_open_url(|url| {
        with(|app| app.browse(&url));
    });
    bridge.on_link(|text, action| {
        with(|app| app.open_link(&text, &action));
    });
    bridge.on_typed_link(|text, action| {
        with(|app| {
            // Pasted rather than typed: a whole link at once. That is meant to be opened.
            let before = std::mem::replace(&mut app.link.0, text.to_string());
            if text.len() > before.len() + 7 && is_link(&text) {
                app.open_link(&text, &action);
            }
        });
    });
    bridge.on_key(|text, control, shift, alt, meta, typing, repeat| with(|app| app.key(&text, control, shift, alt, meta, typing, repeat)).unwrap_or(false));
    bridge.on_pasted(|text| {
        with(|app| {
            if is_link(text.trim()) {
                app.send("openLink", json!({ "text": text.trim(), "action": "PLAY" }));
            }
        });
    });
    bridge.on_looked(|| {
        // Something else is on the screen: lyrics and sound are asked for only while they are.
        with(|app| app.follow());
    });
    bridge.on_delete_all(|| {
        with(|app| {
            let kept = app.win.global::<Kept>();
            if kept.get_sure() {
                kept.set_sure(false);
                app.send("deleteAllDownloads", json!({}));
                return;
            }
            kept.set_sure(true);
            app.sure.start(TimerMode::SingleShot, Duration::from_secs(6), || {
                with(|app| app.win.global::<Kept>().set_sure(false));
            });
        });
    });
    go.on_to(|page| {
        with(|app| app.go(page));
    });
    go.on_back(|| {
        with(App::back);
    });
    go.on_toggle_panel(|panel| {
        with(|app| app.toggle_panel(panel));
    });
    go.on_want_mini(|on| {
        with(|app| app.want_mini(on));
    });
}

fn is_link(text: &str) -> bool {
    text.starts_with("https://") || text.starts_with("http://")
}

/// What only the big window has.
fn own(win: &AppWindow) {
    let find = win.global::<Find>();
    find.on_typed(|text| {
        with(|app| {
            app.typed = true;
            app.send("search", json!({ "query": text.as_str() }));
        });
    });
    find.on_entered(|text| {
        with(|app| {
            if is_link(text.trim()) {
                app.send("openLink", json!({ "text": text.trim(), "action": "PLAY" }));
            }
        });
    });
    win.global::<Lyrics>().on_look_again(|| {
        with(|app| {
            if let Some(track) = app.state.current().cloned() {
                app.send("lyrics", json!({ "track": track_json(&track), "force": true }));
            }
        });
    });

    let over = win.global::<Over>();
    over.on_pick(|i| {
        with(|app| app.pick(i as usize));
    });
    over.on_answer(|yes| {
        with(|app| app.answer(yes));
    });
    let smart = win.global::<Smart>();
    smart.on_start_from(|i| {
        with(|app| app.smart_start(i as usize));
    });
    smart.on_match_all(|all| {
        with(|app| app.smart_set("matchAll", json!(all)));
    });
    smart.on_number(|i, value| {
        with(|app| app.smart_rule(i as usize, "number", json!(value.trim().parse::<i64>().unwrap_or(0).clamp(0, 99_999))));
    });
    smart.on_written(|i, value| {
        with(|app| app.smart_rule(i as usize, "text", json!(value.as_str())));
    });
    smart.on_service(|i, x, y| {
        with(|app| app.smart_service(i as usize, x, y));
    });
    smart.on_remove(|i| {
        with(|app| app.smart_remove(i as usize));
    });
    smart.on_add(|x, y| {
        with(|app| app.smart_add(x, y));
    });
    smart.on_limit(|i| {
        with(|app| app.smart_set("limit", json!(crate::menus::LIMITS[i as usize])));
    });
    smart.on_order(|i| {
        with(|app| app.smart_set("order", json!(noctorium_client::desktop::playlists::ORDERS[i as usize].0)));
    });

    let people = win.global::<crate::People>();
    people.on_typed(|text| {
        with(|app| app.send("peopleSearch", json!({ "query": text.as_str() })));
    });
    people.on_play_here(|| {
        with(|app| {
            let now = app.state.raw.get("people").map(|p| p["opened"]["nowPlaying"].clone()).unwrap_or_default();
            let words = format!("{} {}", now["artist"].as_str().unwrap_or_default(), now["title"].as_str().unwrap_or_default());
            app.typed = true;
            app.win.global::<Find>().set_text(words.trim().into());
            app.send("searchKind", json!({ "kind": "MUSIC" }));
            app.send("search", json!({ "query": words.trim() }));
            app.go(Page::Search as i32);
        });
    });
    people.on_profile(|action, value| {
        let field = if action == "privacy" { "private" } else { action.as_str() };
        with(|app| app.send("noctoriumProfile", json!({ "action": action.as_str(), field: value.as_str() })));
    });
    let year = win.global::<crate::Year>();
    year.on_ask(|| {
        with(App::ask_year);
    });
    year.on_ask_again(|| {
        with(|app| {
            (app.year, app.year_asked) = (None, false);
            app.ask_year();
        });
    });

    settings(&win.global::<Set>());

    let stage = win.global::<Stage>();
    stage.on_leaning(|url, side, off, _, _| pictures::leaning(&url, side, off));
    stage.on_poster(poster);
    stage.on_poster_lines(|title, w, size| {
        let mut lines = poster_lines(&title, w, size);
        // What does not fit three lines even at the smallest is cut at the end of the third.
        if lines.len() > 3 {
            let rest = lines.split_off(2).join(" ");
            lines.push(rest);
        }
        model(lines.into_iter().map(SharedString::from).collect())
    });
    stage.on_arm(arm);
}

fn settings(set: &Set) {
    /// Sends the setting called `title` as `value` says, and leaves the row as Noctorium answers.
    fn to(app: &mut App, title: &str, value: impl FnOnce(&noctorium_client::desktop::settings::Setting, &Value) -> Option<Value>) {
        let raw = app.state.raw.get("settings").cloned().unwrap_or_default();
        let Some(setting) = SETTINGS.iter().find(|s| s.title == title) else { return };
        if let Some(value) = value(setting, &raw) {
            app.send(setting.command, change(setting, &raw, value));
        }
    }
    let raw = |app: &App| app.state.raw.get("settings").cloned().unwrap_or_default();
    set.on_searched(|_| {
        with(|app| app.dirty.insert("words".into()));
    });
    set.on_group(|i| {
        with(|app| {
            app.group = noctorium_client::desktop::settings::GROUPS[i as usize];
            app.win.global::<Set>().set_words("".into());
            app.dirty.insert("words".into());
        });
    });
    set.on_switch(|title, on| {
        with(|app| to(app, &title, |_, _| Some(json!(on))));
    });
    set.on_choose(|title, i| {
        with(|app| to(app, &title, |setting, raw| options(setting, raw).into_iter().nth(i as usize).map(|(value, ..)| value).filter(|v| raw.pointer(setting.at) != Some(v))));
    });
    set.on_slide(|title, value| {
        with(|app| {
            to(app, &title, |setting, _| match setting.kind {
                Kind::Slider(_, least, most, step, _) => {
                    let value = f64::from(value).clamp(least, most);
                    Some(if step >= 1.0 { json!(value.round() as i64) } else { json!((value * 1000.0).round() / 1000.0) })
                }
                _ => None,
            })
        });
    });
    set.on_clock(|title, text| {
        with(|app| to(app, &title, |_, _| minute_of(&text).map(|m| json!(m))));
    });
    set.on_colour(move |part, hex| {
        with(|app| {
            // All six at once: changing one makes a theme of them.
            let now = raw(app);
            let card = look::now().card;
            let mut whole = serde_json::Map::new();
            for (other, _) in PARTS {
                let was = look::hex(now["colours"][other].as_str().unwrap_or_default(), card);
                whole.insert(other.into(), json!(look::written(if part == other { look::hex(&hex, was) } else { was })));
            }
            app.send("customTheme", Value::Object(whole));
        });
    });
    set.on_use_look(move |i| {
        with(|app| {
            let look = raw(app)["more"]["looks"][i as usize].clone();
            app.send("lookUse", json!({ "name": look["name"], "own": look["own"].as_bool().unwrap_or(false) }));
        });
    });
    set.on_look_menu(move |i, x, y| {
        with(|app| {
            let look = raw(app)["more"]["looks"][i as usize].clone();
            if look["own"] == true {
                app.open_menu(vec![Line::new("Forget", move |app| app.send("lookForget", json!({ "name": look["name"] })))], x, y);
            }
        });
    });
    set.on_button(|i| {
        with(|app| {
            if let Some(button) = app.win.global::<Set>().get_buttons().row_data(i as usize) {
                app.send("playerButton", json!({ "name": button.name.as_str(), "on": !button.on }));
            }
        });
    });
    set.on_service(|i| {
        with(|app| {
            let services = app.win.global::<Set>().get_hybrid();
            let Some(service) = services.row_data(i as usize) else { return };
            // The last one stays: a search of nothing finds nothing.
            if !(service.on && services.iter().filter(|s| s.on).count() == 1) {
                app.send("hybridSearch", json!({ "provider": service.name.as_str(), "on": !service.on }));
            }
        });
    });
    set.on_hex(|colour| look::written(colour).into());
    set.on_clock_text(|minute| clock_text(minute as i64).into());
}

/// The poster's title over as many lines as it needs, `w` wide at `size`.
/// shortcut: the letters' widths are a guess by their shape, good to a few in a hundred; measure them if a title is cut.
fn poster_lines(title: &str, w: f32, size: f32) -> Vec<String> {
    let wide = |c: char| match c {
        ' ' => 0.27,
        'i' | 'l' | 'j' | 'I' | '.' | ',' | '\'' | '!' | '|' | ':' | ';' => 0.3,
        't' | 'f' | 'r' | '(' | ')' | '-' => 0.4,
        'm' | 'w' | 'M' | 'W' => 0.92,
        c if (c as u32) > 0x2e80 => 1.0,
        c if c.is_uppercase() => 0.7,
        _ => 0.58,
    };
    let long = |text: &str| text.chars().map(|c| (wide(c) - 0.035) * size).sum::<f32>();
    let mut lines = vec![String::new()];
    for word in title.split_whitespace() {
        let line = lines.last_mut().expect("never empty");
        if !line.is_empty() && long(line) + long(" ") + long(word) > w {
            lines.push(word.to_string());
        } else {
            line.push_str(if line.is_empty() { "" } else { " " });
            line.push_str(word);
        }
        // A word too long for a line of its own, as most of a title in Japanese is, is broken over the next ones.
        while let Some(last) = lines.last().filter(|l| long(l) > w && l.chars().count() > 1).cloned() {
            let fits = (1..last.chars().count()).rev().find(|n| long(&last.chars().take(*n).collect::<String>()) <= w).unwrap_or(1);
            *lines.last_mut().expect("never empty") = last.chars().take(fits).collect();
            lines.push(last.chars().skip(fits).collect());
        }
    }
    lines
}

/// The largest the poster's title goes in `w` by `h`: three lines at most, and no word broken while it can be helped.
fn poster(title: SharedString, w: f32, h: f32, scale: f32) -> f32 {
    let words = title.split_whitespace().count();
    let mut size = 220.0_f32;
    while size > 28.0 {
        let lines = poster_lines(&title, w, size);
        let whole = lines.iter().map(|l| l.split_whitespace().count()).sum::<usize>() == words;
        if lines.len() <= 3 && whole && lines.len() as f32 * size * 1.02 <= h {
            break;
        }
        size = (size * 0.86).floor();
    }
    size.max(28.0) / scale.max(0.1)
}

/// The turntable's arm, in degrees: at rest beside the record until a song is loaded, then from its rim to its label.
fn arm(along: f32, loaded: bool) -> f32 {
    // In the deck's heights; the deck is 1.42 of them wide.
    let (middle, pivot, length, disc) = ((0.52_f32, 0.5_f32), (1.42 * 0.9_f32, 0.16_f32), 0.74_f32, 0.44_f32);
    let reach = if loaded { disc * (0.95 - 0.53 * along) } else { disc * 1.16 };
    let (x, y) = (middle.0 - pivot.0, middle.1 - pivot.1);
    let d = x.hypot(y);
    let bend = ((length * length + d * d - reach * reach) / (2.0 * length * d)).clamp(-1.0, 1.0).acos();
    (y.atan2(x) - bend).to_degrees()
}

// ---------------------------------------------------------------------------------------------------- the window itself

/// What Slint does not tell of: where the pointer is, the mouse's back button, and being minimised.
fn watch(win: &AppWindow) {
    use winit::event::{ElementState, MouseButton, WindowEvent};
    let weak = win.as_weak();
    win.window().on_winit_window_event(move |window, event| {
        let Some(win) = weak.upgrade() else { return EventResult::Propagate };
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let at = position.to_logical::<f32>(f64::from(window.scale_factor()));
                let over = win.global::<Over>();
                over.set_mouse_x(at.x);
                over.set_mouse_y(at.y);
            }
            WindowEvent::CursorLeft { .. } => win.global::<Over>().set_mouse_x(-1.0),
            // A press anywhere is the end of writing, unless it is on a box, which then takes the caret itself.
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                if win.global::<Typing>().get_fields() > 0 {
                    win.invoke_take_keys();
                }
                if *button == MouseButton::Back {
                    with(App::back);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::Occluded(_) | WindowEvent::Focused(_) => {
                let hidden = matches!(event, WindowEvent::Occluded(true)) || window.with_winit_window(|w| w.is_minimized() == Some(true)).unwrap_or(false);
                if win.global::<Go>().get_awake() == hidden {
                    win.global::<Go>().set_awake(!hidden);
                    with(App::wake);
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
    win.window().on_close_requested(|| {
        with(|app| {
            Place::of(app).inspect(Place::write);
            app.want_mini(false);
        });
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
}

/// Where the window was left, and on which page.
#[derive(Debug, PartialEq)]
struct Place {
    at: (i32, i32),
    size: (f32, f32),
    maximised: bool,
    page: String,
}

impl Place {
    fn file() -> Option<std::path::PathBuf> {
        let var = |name: &str| std::env::var_os(name).map(std::path::PathBuf::from);
        let folder = if cfg!(windows) {
            var("APPDATA")?.join("Noctorium Slint")
        } else if cfg!(target_os = "macos") {
            var("HOME")?.join("Library/Application Support/Noctorium Slint")
        } else {
            var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?.join("noctorium-slint")
        };
        Some(folder.join("window.json"))
    }

    fn read() -> Option<Place> {
        Place::from(&serde_json::from_slice(&std::fs::read(Place::file()?).ok()?).ok()?)
    }

    fn from(v: &Value) -> Option<Place> {
        let whole = |key: &str| v[key].as_i64().and_then(|n| i32::try_from(n).ok());
        let place = Place {
            at: (whole("x")?, whole("y")?),
            size: (v["width"].as_f64()? as f32, v["height"].as_f64()? as f32),
            maximised: v["maximised"].as_bool().unwrap_or(false),
            page: v["page"].as_str().unwrap_or_default().into(),
        };
        // Written by hand or by accident, a window of no size would not be found again.
        (place.size.0 >= 400.0 && place.size.1 >= 300.0 && place.size.0 < 20_000.0 && place.size.1 < 20_000.0).then_some(place)
    }

    /// None while it is minimised, when it has no place.
    fn of(app: &App) -> Option<Place> {
        let window = app.win.window();
        if window.is_minimized() || !app.win.global::<Go>().get_awake() {
            return None;
        }
        let (at, size) = (window.position(), window.size().to_logical(window.scale_factor()));
        Some(Place { at: (at.x, at.y), size: (size.width, size.height), maximised: window.is_maximized(), page: app.page().label().into() })
    }

    fn write(&self) {
        let Some(file) = Place::file() else { return };
        // Maximised, the size is the screen's: the one it had before is kept.
        let before = Place::read().filter(|_| self.maximised);
        let (at, size) = before.map_or((self.at, self.size), |b| (b.at, b.size));
        let text = json!({ "x": at.0, "y": at.1, "width": size.0, "height": size.1, "maximised": self.maximised, "page": self.page }).to_string();
        let _ = file.parent().map(std::fs::create_dir_all);
        // A place not kept is not worth a word to the listener.
        let _ = std::fs::write(file, text);
    }

    fn put(&self, win: &AppWindow) {
        let window = win.window();
        window.set_size(slint::LogicalSize::new(self.size.0, self.size.1));
        window.set_position(slint::PhysicalPosition::new(self.at.0, self.at.1));
        window.set_maximized(self.maximised);
        // Your year, the account and rooms are reached from Home, and opened from there again.
        if let Some(at) = Page::ALL.iter().position(|p| p.label() == self.page).filter(|at| *at <= Page::Settings as usize) {
            win.global::<Go>().set_page(at as i32);
        }
    }

    /// Back where it can be seen, when the screen it was on is gone.
    fn on_a_screen(win: &AppWindow) {
        win.window().with_winit_window(|w| {
            let (Ok(at), size) = (w.outer_position(), w.outer_size()) else { return };
            // Enough of its top to take hold of.
            let (left, right, top) = (at.x + 80, at.x + size.width as i32 - 80, at.y + 10);
            let seen = w.available_monitors().any(|m| {
                let (p, s) = (m.position(), m.size());
                right > p.x && left < p.x + s.width as i32 && top >= p.y && top < p.y + s.height as i32
            });
            if let Some(m) = w.primary_monitor().or_else(|| w.available_monitors().next()).filter(|_| !seen) {
                w.set_outer_position(winit::dpi::PhysicalPosition::new(m.position().x + 60, m.position().y + 60));
            }
        });
    }
}

/// What is open in the Library.
pub fn open_kind(lib: &Library) -> &'static str {
    if lib.artist.is_some() && lib.open.is_some() {
        "artist"
    } else if lib.open_local.is_some() {
        "local"
    } else if lib.open.is_some() {
        "list"
    } else if lib.open_loading {
        "loading"
    } else {
        ""
    }
}

impl App {
    pub fn page(&self) -> Page {
        Page::ALL[self.win.global::<Go>().get_page().clamp(0, Page::ALL.len() as i32 - 1) as usize]
    }

    pub fn send(&mut self, kind: &str, fields: Value) {
        match &self.client {
            Some(client) => client.send(kind, fields),
            None => {
                let mut command = fields;
                command["type"] = json!(kind);
                self.sent.push(command);
            }
        }
    }

    /// Nobody to send to from here on: what is sent is kept in `sent`, for the tests.
    pub fn unplug(&mut self) {
        self.client = None;
    }

    pub fn with_track(&mut self, kind: &str, track: &Track) {
        self.send(kind, json!({ "track": track_json(track) }));
    }

    // ------------------------------------------------------------------------------------------------ what comes in

    pub fn hear(&mut self, news: News) {
        let connected = self.state.connected;
        self.state.apply(&news);
        match news {
            News::Part(name, _) => {
                if name == "playback" || name == "queue" || name == "connect" {
                    self.dirty.insert("page".into());
                }
                self.dirty.insert(name);
            }
            News::Notice(text, bad) => self.say(text, bad),
            News::Open(url) => self.browse(&url),
            News::Copy(text) => self.copy(&text),
            News::Sound { bands, peaks, rms } => {
                (self.sound.bands, self.sound.peaks, self.sound.rms) = (bands, peaks, rms);
                self.dance();
            }
            News::Lost => {}
        }
        if self.state.connected != connected {
            // Asked for again: Noctorium started anew knows nothing of it.
            self.heard = "NONE";
            self.lyrics_asked.clear();
            self.dirty.insert("all".into());
        }
    }

    fn say(&mut self, text: String, bad: bool) {
        self.toasts.push((text, bad, Instant::now() + Duration::from_secs(if bad { 6 } else { 4 })));
        self.toast_out();
    }

    fn toast_out(&mut self) {
        let now = Instant::now();
        self.toasts.retain(|t| t.2 > now);
        self.show_toasts();
        if let Some(first) = self.toasts.iter().map(|t| t.2).min() {
            self.toast.start(TimerMode::SingleShot, first - now + Duration::from_millis(5), || {
                with(App::toast_out);
            });
        }
    }

    pub fn copy(&mut self, text: &str) {
        let text = SharedString::from(text);
        self.after.push(Box::new(move |win| win.invoke_copy(text)));
    }

    pub fn browse(&mut self, url: &str) {
        if is_link(url) {
            let url = SharedString::from(url);
            self.after.push(Box::new(move |win| win.invoke_browse(url)));
        }
    }

    fn open_link(&mut self, text: &str, action: &str) {
        let text = text.trim();
        // The box says a paste twice: once as its button is pressed, and once as its words change.
        let again = self.link.0 == format!("{action} {text}") && self.link.1.elapsed() < Duration::from_millis(500);
        if text.is_empty() || again {
            return;
        }
        self.link = (format!("{action} {text}"), Instant::now());
        self.send("openLink", json!({ "text": text, "action": action }));
        if action == "DOWNLOAD" {
            self.win.global::<Kept>().set_link("".into());
        }
    }

    // --------------------------------------------------------------------------------------------- going places

    pub fn go(&mut self, page: i32) {
        let go = self.win.global::<Go>();
        let now = go.get_page();
        if now != page {
            // A box being written in goes with its page, and must not take the keyboard with it.
            self.after.push(Box::new(|win| win.invoke_take_keys()));
            self.before.push(now);
            if self.before.len() > 50 {
                self.before.remove(0);
            }
        }
        self.turn_to(page);
    }

    fn turn_to(&mut self, page: i32) {
        let go = self.win.global::<Go>();
        if go.get_page() != page {
            go.set_page(page);
            self.win.set_turned(self.win.get_turned().wrapping_add(1));
            self.dirty.insert("page".into());
        }
    }

    /// Out of an open playlist, or to the page before this one.
    pub fn back(&mut self) {
        let lib = &self.state.library;
        if self.page() == Page::Library && lib.open_local.is_some() {
            self.send("closeLocal", json!({}));
        } else if self.page() == Page::Library && (lib.open.is_some() || lib.open_loading) {
            self.send("closePlaylist", json!({}));
        } else if let Some(page) = self.before.pop() {
            self.turn_to(page);
        }
    }

    pub fn toggle_panel(&mut self, panel: i32) {
        let go = self.win.global::<Go>();
        let now = self.page() == Page::NowPlaying;
        let out = if now { go.get_panel_open() } else { go.get_side_open() };
        let open = !(out && go.get_panel() == panel);
        go.set_panel(panel);
        if now {
            go.set_panel_open(open);
        } else {
            go.set_side_open(open);
        }
    }

    pub fn open_list(&mut self, key: &str) {
        match key.strip_prefix("local:") {
            Some(id) => self.send("openLocal", json!({ "id": id })),
            None => self.send("openPlaylist", json!({ "key": key })),
        }
        self.go(Page::Library as i32);
    }

    /// An artist's page on their service, from their name under a song.
    pub fn open_artist(&mut self, track: &Track, name: &str) {
        let provider = track.artists.iter().find(|a| a.name == name).map_or(track.provider.as_str(), |a| a.provider.as_str());
        self.send("openArtist", json!({ "provider": provider, "name": name, "sourceUrl": track.source_url }));
        self.go(Page::Library as i32);
    }

    // --------------------------------------------------------------------------------------------- songs and lists

    /// The songs of a list by the name its rows go by.
    pub fn songs_in(&self, list: &str) -> Vec<Track> {
        let state = &self.state;
        match list {
            "now" => state.current().cloned().into_iter().collect(),
            "queue" => state.queue.tracks.clone(),
            "suggestions" => state.queue.suggestions.clone(),
            "downloads" => state.downloads.entries.iter().map(|e| e.track.clone()).collect(),
            "home:pinned" => state.home.pinned.clone(),
            "home:recent" => state.home.recent.clone(),
            "open" => match (open_kind(&state.library), &state.library) {
                ("local", lib) => lib.open_local.as_ref().map(|l| l.tracks.clone()).unwrap_or_default(),
                ("artist", lib) => {
                    let most = lib.artist.as_ref().map_or(0, |a| a.popular as usize);
                    let tracks = lib.open.as_ref().and_then(|o| o.tracks.clone()).unwrap_or_default();
                    tracks.into_iter().take(if most == 0 { usize::MAX } else { most }).collect()
                }
                (_, lib) => lib.open.as_ref().and_then(|o| o.tracks.clone()).unwrap_or_default(),
            },
            _ => {
                if let Some(id) = list.strip_prefix("home:") {
                    return state.home.sections.iter().find(|s| s.id == id).map(|s| s.tracks.clone()).unwrap_or_default();
                }
                let provider = list.strip_prefix("found:").unwrap_or_default();
                state.search.tracks.iter().filter(|t| t.provider == provider).cloned().collect()
            }
        }
    }

    fn play_from(&mut self, list: &str, index: usize) {
        let tracks = self.songs_in(list);
        let Some(track) = tracks.get(index).cloned() else { return };
        let (whole, origin) = match list {
            "queue" => return self.send("jump", json!({ "index": index })),
            "now" => return self.send("toggle", json!({})),
            "downloads" => return self.send("playDownloads", json!({ "startAt": track.key })),
            "open" => {
                let (kind, mut fields) = self.play_command();
                fields["startAt"] = json!(track.key);
                return self.send(kind, fields);
            }
            // Only the first is a suggestion Noctorium takes orders for; the others are songs picked here.
            "suggestions" => (vec![track.clone()], "queue"),
            list if list.starts_with("home:") => (tracks, "home"),
            // Every service's songs follow, not only those under this one's name.
            _ => (self.state.search.tracks.clone(), "search"),
        };
        let whole: Vec<Value> = whole.iter().map(track_json).collect();
        self.send("play", json!({ "track": track_json(&track), "list": whole, "origin": origin }));
    }

    /// Plays what is open in the Library.
    fn play_command(&self) -> (&'static str, Value) {
        let lib = &self.state.library;
        match (open_kind(lib), &lib.open_local, &lib.open) {
            ("local", Some(local), _) => ("playLocal", json!({ "id": local.id })),
            (_, _, open) => ("playPlaylist", json!({ "key": open.as_ref().map(|o| o.key.as_str()).unwrap_or_default() })),
        }
    }

    fn play_open(&mut self, shuffle: bool) {
        let (kind, mut fields) = self.play_command();
        if shuffle {
            fields["shuffle"] = json!(true);
        }
        self.send(kind, fields);
    }

    /// What names the open playlist for the commands that change it, where it can be changed.
    pub fn within(&self) -> Option<Value> {
        let lib = &self.state.library;
        match open_kind(lib) {
            "local" => lib.open_local.as_ref().filter(|l| l.smart.is_none()).map(|l| json!({ "localId": l.id })),
            "list" => lib.open.as_ref().filter(|o| o.editable).map(|o| json!({ "key": o.key })),
            _ => None,
        }
    }

    // ------------------------------------------------------------------------------------------------- playing

    pub fn seek(&mut self, to: u64) {
        self.send("seek", json!({ "positionMs": to }));
        // Where it was let go of until Noctorium answers, rather than back where it was.
        self.state.playback.position_ms = to;
        self.state.playback.at = noctorium_client::now_ms();
        self.tick();
    }

    pub fn set_volume(&mut self, level: f32) {
        let level = level.clamp(0.0, 1.0);
        self.state.playback.volume = level;
        self.each_now(|now| now.set_volume(level));
        self.send("volume", json!({ "value": (f64::from(level) * 1000.0).round() / 1000.0 }));
    }

    fn each_now(&self, set: impl Fn(&Now)) {
        set(&self.win.global::<Now>());
        if let Some(mini) = &self.mini {
            set(&mini.global::<Now>());
        }
    }

    /// The song's place in the bars, now and at each moment it next looks different.
    pub fn tick(&mut self) {
        let state = &self.state;
        let position = state.position_ms();
        let phase = if seekbar::moves(state) {
            let long = if state.settings.progress_bar_style == "NEON" { 2.6 } else { 1.6 };
            (self.started.elapsed().as_secs_f64() / long).fract() as f32
        } else {
            0.0
        };
        let foot = self.foot();
        self.each_now(|now| {
            now.set_position(position as f32);
            now.set_phase(phase);
            now.set_foot(foot.clone());
        });
        let line = self.sung();
        let seen = self.win.global::<Go>().get_awake() || self.mini.is_some();
        if state.playback.status != "playing" || !seen {
            self.clock.stop();
            return;
        }
        let wait = if seekbar::moves(state) {
            33
        } else {
            let a_pixel = seekbar::duration(state) as f32 / self.win.window().size().width.max(1) as f32;
            (a_pixel.max(250.0) as u64).min(1005 - position % 1000).min(line.unwrap_or(1000).max(15))
        };
        self.clock.start(TimerMode::SingleShot, Duration::from_millis(wait), || {
            with(App::tick);
        });
    }

    /// Seen again, or hidden.
    fn wake(&mut self) {
        self.tick();
        self.follow();
    }

    /// Asks for what is on the screen and nothing else: this song's lyrics, and the sound for the visualiser.
    pub fn follow(&mut self) {
        let go = self.win.global::<Go>();
        let (now, awake) = (self.page() == Page::NowPlaying, go.get_awake());
        let beside = if now { go.get_panel_open() } else { go.get_side_open() };
        let sings = now && self.win.global::<Stage>().get_layout() == "SING_ALONG";
        if self.state.connected && ((beside && go.get_panel() == 1) || sings) {
            let lyrics = &self.state.lyrics;
            if let Some(track) = self.state.current().filter(|t| t.key != self.lyrics_asked).cloned() {
                let here = lyrics_are_for(lyrics.track_key.as_deref(), &track);
                self.lyrics_asked = track.key.clone();
                if !here {
                    self.with_track("lyrics", &track);
                }
            }
        }
        let watched = now && awake && self.state.connected && self.win.global::<Stage>().get_sound_shown();
        let wanted = match self.sound_style() {
            _ if !watched => "NONE",
            "LEVEL_METER" => "LEVELS",
            _ => "SPECTRUM",
        };
        if self.heard != wanted {
            self.heard = wanted;
            self.send("analysis", json!({ "kind": wanted }));
        }
        if watched {
            self.dance();
        } else {
            self.dance.stop();
        }
    }

    pub fn sound_style(&self) -> &str {
        match self.state.settings.visualiser.as_str() {
            "" | "OFF" => "BARS",
            style => style,
        }
    }

    /// Moves the visualiser until it has nothing left to move.
    fn dance(&mut self) {
        if self.heard == "NONE" || self.dance.running() {
            return;
        }
        self.drawn = Instant::now();
        self.dance.start(TimerMode::Repeated, Duration::from_millis(16), || {
            with(|app| {
                if !app.draw_sound() {
                    app.dance.stop();
                }
            });
        });
    }

    /// Hands what is drawn as the window asks for it the state it is drawn from.
    pub fn note_drawn_from(&self) {
        DRAWN_FROM.with_borrow_mut(|to| {
            to.playback = self.state.playback.clone();
            to.settings = self.state.settings.clone();
            to.connect = self.state.connect.clone();
            to.raw.clear();
            if let Some(settings) = self.state.raw.get("settings") {
                to.raw.insert("settings".into(), settings.clone());
            }
        });
    }

    // ------------------------------------------------------------------------------------------- what comes from afar

    /// The chosen typeface, fetched from Noctorium when it changes.
    pub fn typeface(&mut self) {
        let desktop = &self.state.settings.desktop;
        let wanted = (desktop.font_file.clone().filter(|f| !f.is_empty()), desktop.font_bold_file.clone().filter(|f| !f.is_empty()));
        if self.fonts == wanted {
            return;
        }
        self.fonts = wanted.clone();
        let Some(regular) = wanted.0.as_ref().and_then(|f| noctorium_client::font_address(&self.address, f)) else {
            return self.wear(if cfg!(windows) { "Segoe UI".into() } else { "Noctorium Inter".into() });
        };
        let bold = wanted.1.as_ref().and_then(|f| noctorium_client::font_address(&self.address, f));
        let _ = std::thread::Builder::new().name("typeface".into()).spawn(move || {
            let fetch = |url: String| ehttp::fetch_blocking(&ehttp::Request::get(url)).ok().filter(|r| r.ok && r.bytes.len() > 1000).map(|r| r.bytes);
            let Some(regular) = fetch(regular) else { return };
            let bold = bold.and_then(fetch);
            let _ = slint::invoke_from_event_loop(move || {
                with(|app| {
                    if app.fonts != wanted {
                        return;
                    }
                    let family = format!("Noctorium {}", wanted.0.as_deref().unwrap_or_default());
                    register(regular, &family, bold.is_some().then_some(400.0));
                    if let Some(bold) = bold {
                        register(bold, &family, Some(700.0));
                    }
                    app.wear(family.into());
                });
            });
        });
    }

    fn wear(&mut self, font: SharedString) {
        if self.font != font {
            self.font = font;
            self.settings = None;
            self.dirty.insert("settings".into());
        }
    }

    /// Asks Noctorium for the year, and for the month where the year has too little in it.
    fn ask_year(&mut self) {
        self.year();
        let signed_in = self.state.raw.get("account").is_some_and(|a| a["signedIn"] == true);
        if self.year_asked || !signed_in {
            return;
        }
        self.year_asked = true;
        let address = self.address.clone();
        let zone = chrono::Local::now().offset().local_minus_utc() / 60;
        let _ = std::thread::Builder::new().name("year".into()).spawn(move || {
            let fetch = |range: &str, span: &str| {
                let url = noctorium_client::stats_address(&address, range, zone)?;
                let reply = ehttp::fetch_blocking(&ehttp::Request::get(url)).ok().filter(|r| r.ok)?;
                leaves(&serde_json::from_slice(&reply.bytes).ok()?, span)
            };
            let pages = fetch("365d", "Your year").or_else(|| fetch("30d", "Your month")).filter(|p| !p.is_empty());
            let _ = slint::invoke_from_event_loop(move || {
                with(|app| {
                    app.year = Some(pages);
                    app.year();
                });
            });
        });
    }

    // ---------------------------------------------------------------------------------------------- the mini player

    pub fn want_mini(&mut self, on: bool) {
        if on && self.mini.is_none() {
            let Ok(mini) = MiniWindow::new() else { return };
            drawing(&mini.global::<Pictures>(), &mini.global::<Player>(), &mini.global::<Volume>());
            pressing(&mini.global::<Bridge>(), &mini.global::<Go>());
            mini.global::<Go>().set_connected(true);
            mini.window().on_close_requested(|| {
                with(|app| app.want_mini(false));
                slint::CloseRequestResponse::HideWindow
            });
            let shown = mini.clone_strong();
            self.after.push(Box::new(move |_| {
                let _ = shown.show();
            }));
            self.mini = Some(mini);
            self.dress_mini();
            self.dirty.insert("playback".into());
        } else if let Some(mini) = self.mini.take_if(|_| !on) {
            self.after.push(Box::new(move |_| {
                let _ = mini.hide();
            }));
        }
        self.win.global::<Go>().set_mini(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_comes_back_as_it_was_kept() {
        let kept = json!({ "x": -1200, "y": 40, "width": 1000.0, "height": 700.0, "maximised": true, "page": "Queue" });
        assert_eq!(Place::from(&kept), Some(Place { at: (-1200, 40), size: (1000.0, 700.0), maximised: true, page: "Queue".into() }));
        assert_eq!(Place::from(&json!({ "x": 0, "y": 0, "width": 0.0, "height": 0.0 })), None);
        assert_eq!(Place::from(&json!("nonsense")), None);
    }

    #[test]
    fn numbers_go_out_whole_where_they_are() {
        assert_eq!(number(3.0), json!(3));
        assert_eq!(number(1.25), json!(1.25));
        assert_eq!(number(0.1), json!(0.1));
    }

    #[test]
    fn a_poster_title_fills_the_room_and_no_more() {
        assert_eq!(poster("Hey".into(), 900.0, 600.0, 1.0), 220.0);
        let long = poster("A rather long title that goes on for quite some time".into(), 500.0, 600.0, 1.0);
        assert!((28.0..90.0).contains(&long), "{long}");
        assert_eq!(poster_lines("One two", 1000.0, 100.0), ["One two"]);
        assert_eq!(poster_lines("One two", 220.0, 100.0), ["One", "two"]);
        assert_eq!(poster_lines("夜の散歩道", 210.0, 100.0).concat(), "夜の散歩道");
        assert_eq!(poster_lines("", 210.0, 100.0), [""]);
    }

    #[test]
    fn the_arm_crosses_the_record_as_the_song_goes() {
        let (rest, first, last) = (arm(0.0, false), arm(0.0, true), arm(1.0, true));
        assert!(rest < first && first < last, "{rest} {first} {last}");
    }
}
