//! Noctorium's state put on the screens: each part of the window filled again when a part of the state it shows changes.
//! Lists are changed row by row where they differ, so that nothing on the screen is made anew for nothing.

use crate::app::{open_kind, App, TITLE};
use crate::look::{self, Look as Colours};
use crate::{paint, pictures};
use crate::{
    Choice, Device, Find, Flow, Go, Home, Job, Kept, Leaf, Lib, Line, Line_up as LineUp, Link_up as LinkUp, List, Look, Lyric, Lyrics, Now, Pair, People, Person, Played, Player, Rail, Room, Set, Setting,
    Shelf, Song, Stage, Swatch, Theme, Toast, Volume, Year,
};
use noctorium_client::desktop::icon_paths::Icon;
use noctorium_client::desktop::settings::{accounts, bar_has, options, wanted, Kind, Own, GROUPS, LOOK, PARTS, SETTINGS};
use noctorium_client::desktop::{bars, clock, greeting, is_artist, line_now, lyrics_are_for, marks, playlist_line, seekbar, services_line, sung_line, tracks_line, volume::volume_look};
use noctorium_client::desktop::{Page, FILTERS, KINDS, LAYOUTS, MODES, MOODS};
use noctorium_client::parts::{LocalPlaylist, Playlist, Track};
use noctorium_client::like_key;
use serde_json::Value;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::{HashMap, HashSet};

/// `new` in the model that was there, changing only the rows that differ; or in a new one.
pub fn reuse<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>) -> ModelRc<T> {
    let Some(model) = old.as_any().downcast_ref::<VecModel<T>>() else { return ModelRc::new(VecModel::from(new)) };
    let count = new.len();
    for (i, value) in new.into_iter().enumerate() {
        match model.row_data(i) {
            Some(now) if now == value => {}
            Some(_) => model.set_row_data(i, value),
            None => model.push(value),
        }
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
    old
}

macro_rules! list {
    ($global:expr, $get:ident, $set:ident, $new:expr) => {{
        let kept = $crate::fill::reuse($global.$get(), $new);
        $global.$set(kept);
    }};
}
pub(crate) use list;

fn text(of: &Value, key: &str) -> SharedString {
    of[key].as_str().unwrap_or_default().into()
}

fn on(of: &Value, key: &str) -> bool {
    of[key].as_bool().unwrap_or(false)
}

fn letter(name: &str) -> SharedString {
    name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into()
}

fn choice(name: &str, title: impl Into<SharedString>, on: bool) -> Choice {
    Choice { name: name.into(), title: title.into(), on, about: "".into(), icon: -1 }
}

pub fn device_icon(kind: &str) -> i32 {
    (match kind.to_lowercase().as_str() {
        "phone" | "mobile" => Icon::Phone,
        "tv" => Icon::Tv,
        "car" => Icon::Car,
        _ => Icon::Computer,
    }) as i32
}

/// What is told of a song beside what it is: whether it is liked, and whether it is kept here.
#[derive(Default)]
pub struct Told {
    liked: HashSet<String>,
    kept: HashMap<String, (i32, f32)>,
}

impl App {
    fn needs(&self, parts: &[&str]) -> bool {
        self.dirty.contains("all") || parts.iter().any(|p| self.dirty.contains(*p))
    }

    /// Shows whatever has changed since the last time.
    pub fn show(&mut self) {
        if self.dirty.is_empty() {
            return;
        }
        if self.needs(&["likes"]) {
            self.told.liked = self.state.likes.keys.iter().cloned().collect();
        }
        if self.needs(&["downloads"]) {
            let d = &self.state.downloads;
            self.told.kept = d.active.iter().filter(|j| !j.stage.eq_ignore_ascii_case("failed")).map(|j| (j.track.key.clone(), (1, j.progress))).collect();
            self.told.kept.extend(d.entries.iter().map(|e| (e.track.key.clone(), (2, 1.0))));
        }
        if self.needs(&["settings"]) && self.state.connected {
            self.dress();
        }
        if self.needs(&["settings", "playback", "connect"]) {
            self.note_drawn_from();
        }
        self.win.global::<Go>().set_connected(self.state.connected);
        if self.needs(&["settings", "account", "page", "library"]) {
            self.rail();
        }
        if self.needs(&["playback", "queue", "settings", "likes", "downloads", "connect", "library", "covers"]) {
            self.now();
        }
        if self.needs(&["home", "account", "settings", "likes", "downloads", "queue", "playback"]) {
            self.home();
        }
        if self.needs(&["search", "account", "likes", "downloads", "library"]) {
            self.search();
        }
        if self.needs(&["library", "likes", "downloads"]) {
            self.library();
        }
        if self.needs(&["downloads", "likes", "link"]) {
            self.downloads();
        }
        if self.needs(&["queue", "settings", "playback", "likes", "downloads"]) {
            self.queue();
        }
        if self.needs(&["lyrics", "playback", "queue"]) {
            self.lyrics();
        }
        if self.needs(&["connect"]) {
            self.connect();
        }
        if self.needs(&["account", "people"]) {
            self.people();
        }
        if self.needs(&["together"]) {
            self.together();
        }
        if self.needs(&["settings", "account", "words", "service"]) {
            self.settings_page();
        }
        self.dirty.clear();
        self.follow();
    }

    fn part(&self, name: &str) -> Value {
        self.state.raw.get(name).cloned().unwrap_or(Value::Null)
    }

    /// A cover: the service's own address, loaded here as the web player loads it; anything else through Noctorium.
    pub fn cover(&self, artwork: Option<&str>) -> SharedString {
        match artwork.filter(|a| !a.is_empty()) {
            Some(a) if a.starts_with("https://") || a.starts_with("http://") => a.into(),
            Some(a) => noctorium_client::cover_address(&self.address, a).unwrap_or_default().into(),
            None => "".into(),
        }
    }

    pub fn song(&self, track: &Track) -> Song {
        let name = |i: usize| track.artists.get(i).map(|a| a.name.as_str()).unwrap_or_default().into();
        let more: Vec<&str> = track.artists.iter().skip(3).map(|a| a.name.as_str()).collect();
        let (kept, progress) = self.told.kept.get(&track.key).copied().unwrap_or_default();
        Song {
            key: (&track.key).into(),
            title: (&track.title).into(),
            line: (&track.artist_line).into(),
            a0: name(0),
            a1: name(1),
            a2: name(2),
            rest: more.join(", ").into(),
            provider: (&track.provider).into(),
            cover: self.cover(track.artwork_url.as_deref()),
            time: track.duration_ms.map(clock).unwrap_or_default().into(),
            liked: like_key(&track.provider, &track.id).is_some_and(|k| self.told.liked.contains(&k)),
            kept,
            progress,
            note: "".into(),
        }
    }

    fn songs(&self, tracks: &[Track]) -> Vec<Song> {
        tracks.iter().map(|t| self.song(t)).collect()
    }

    fn list(&self, playlist: &Playlist, line: String) -> List {
        List {
            key: (&playlist.key).into(),
            title: (&playlist.title).into(),
            line: line.into(),
            provider: (&playlist.provider).into(),
            cover: self.cover(playlist.artwork_url.as_deref()),
            round: is_artist(playlist),
            liked: playlist.liked,
            pinned: self.state.library.pinned.contains(&playlist.key),
        }
    }

    fn local(&self, local: &LocalPlaylist) -> List {
        let key = format!("local:{}", local.id);
        let line = if local.smart.is_some() { "Smart playlist • chosen each time it is opened".into() } else { format!("{} • made in Noctorium", tracks_line(local.tracks.len())) };
        List {
            pinned: self.state.library.pinned.contains(&key),
            key: key.into(),
            title: (&local.title).into(),
            line: line.into(),
            provider: "".into(),
            cover: self.cover(local.artwork_url.as_deref().or(local.tracks.first().and_then(|t| t.artwork_url.as_deref()))),
            round: false,
            liked: false,
        }
    }

    /// Shelves in the ones already there, by their ids, so that one scrolled sideways stays where it is.
    fn shelves(old: ModelRc<Shelf>, new: Vec<(Shelf, Vec<Song>, Vec<List>)>) -> ModelRc<Shelf> {
        let made = new.into_iter().map(|(mut shelf, songs, lists)| {
            let before = old.iter().find(|s| s.id == shelf.id);
            let (s, l) = before.map(|b| (b.songs, b.lists)).unwrap_or_default();
            shelf.songs = reuse(s, songs);
            shelf.lists = reuse(l, lists);
            shelf
        });
        let made = made.collect();
        reuse(old, made)
    }

    // ------------------------------------------------------------------------------------------ the look and the rail

    fn dress(&mut self) {
        let settings = &self.state.settings;
        if self.settings.as_ref() == Some(settings) {
            return;
        }
        let colours = Colours::of(&settings.colours);
        look::set(colours);
        self.icons += pictures::set_icon_set(&settings.icon_set) as i32;
        self.rev += 1;
        let (text, corners) = look::scales(settings);
        let look = Dress { colours, text, corners, moving: settings.animations, rev: self.rev, icons: self.icons, font: self.font.clone() };
        look.put(&self.win.global::<Look>(), &self.win.global::<crate::Pictures>());
        self.volume(&self.win.global::<Volume>());
        if let Some(mini) = &self.mini {
            look.put(&mini.global::<Look>(), &mini.global::<crate::Pictures>());
            self.volume(&mini.global::<Volume>());
        }
        self.settings = Some(settings.clone());
        self.typeface();
    }

    /// The mini player's window, dressed as the big one is.
    pub fn dress_mini(&mut self) {
        self.settings = None;
        self.dirty.insert("settings".into());
    }

    fn volume(&self, volume: &Volume) {
        let how = volume_look(&self.state);
        let c = look::now().volume(how.style);
        volume.set_shape(how.shape.into());
        volume.set_style(how.style.into());
        volume.set_opens(how.opens.into());
        volume.set_percentage(how.percentage);
        volume.set_mute(how.mute);
        volume.set_boost(how.boost);
        volume.set_speed(how.speed);
        volume.set_quick(how.quick);
        volume.set_scroll(how.scroll);
        volume.set_page(c.page);
        volume.set_track(c.card);
        volume.set_text(c.text);
        volume.set_subtext(c.subtext);
        volume.set_accent(c.accent);
        volume.set_raised(c.raised);
        volume.set_edge(c.line);
    }

    fn rail(&mut self) {
        let rail = self.win.global::<Rail>();
        let now = self.page() as usize;
        let items = |pages: &[Page]| -> Vec<Choice> {
            let item = |p: &Page| Choice { name: "".into(), title: p.label().into(), on: *p as usize == now, about: (*p as usize).to_string().into(), icon: p.icon() as i32 };
            pages.iter().filter(|p| p.shown(&self.state)).map(item).collect()
        };
        list!(rail, get_top, set_top, items(&[Page::Home, Page::Search, Page::Link, Page::Library, Page::Downloads]));
        list!(rail, get_playing, set_playing, items(&[Page::NowPlaying, Page::Queue, Page::Connect]));
        let settings = &self.state.settings;
        rail.set_settings_here(!matches!(settings.settings_button.as_str(), "" | "home"));
        rail.set_show_lists(settings.desktop.sidebar_playlists.unwrap_or(true));
        rail.set_loading(self.state.library.loading);
        let lists = self.state.library.local.iter().map(|l| self.local(l)).chain(self.state.sidebar_playlists().into_iter().map(|p| self.list(p, String::new())));
        list!(rail, get_lists, set_lists, lists.collect());
    }

    // ------------------------------------------------------------------------------------------------- what is playing

    fn now(&mut self) {
        let current = self.state.current().cloned();
        if let Some(track) = &current {
            let cover = self.cover(track.artwork_url.as_deref());
            let accent = look::now();
            let (lead, deep) = pictures::colours(&cover).unwrap_or((accent.accent, accent.wash(0.35)));
            self.lead = (lead, deep);
        }
        self.now_in(&self.win.global::<Now>(), &self.win.global::<Player>());
        let under = bars::floats(&self.state) && self.state.settings.desktop.bar_position != "TOP";
        self.win.global::<Go>().set_foot(if under { bars::height(&self.state) } else { 0.0 });
        if let Some(mini) = &self.mini {
            self.now_in(&mini.global::<Now>(), &mini.global::<Player>());
        }
        let state = &self.state;
        let title = match &current {
            Some(t) if state.playback.status == "playing" => format!("{} · {} — {TITLE}", t.title, t.artist_line),
            _ => TITLE.to_string(),
        };
        self.win.set_name(title.into());
        let stage = self.win.global::<Stage>();
        let layout = state.settings.desktop.now_playing_layout.as_str();
        stage.set_layout(if layout.is_empty() { "SIDE_BY_SIDE" } else { layout }.into());
        // The queue's covers near the one playing, the furthest first, so that the nearer lie over them.
        let at = state.queue.current_index.max(0);
        let near = |i: &i32| (0..state.queue.tracks.len() as i32).contains(i);
        let mut flow: Vec<i32> = if layout == "COVER_FLOW" { (at - 6..=at + 6).filter(near).collect() } else { Vec::new() };
        flow.sort_by_key(|i| -(i - at).abs());
        let flow = flow.into_iter().map(|index| {
            let track = &state.queue.tracks[index as usize];
            Flow { cover: self.cover(track.artwork_url.as_deref()), title: (&track.title).into(), index }
        });
        list!(stage, get_flow, set_flow, flow.collect());
        self.tick();
    }

    fn now_in(&self, now: &Now, player: &Player) {
        let state = &self.state;
        let (playback, queue, settings) = (&state.playback, &state.queue, &state.settings);
        let current = state.current();
        now.set_has(current.is_some());
        now.set_song(current.map(|t| self.song(t)).unwrap_or_default());
        now.set_album(current.and_then(|t| t.album.as_ref()).map(|a| a.title.as_str()).unwrap_or_default().into());
        now.set_error(playback.error.as_deref().unwrap_or_default().into());
        now.set_playing(playback.status == "playing");
        now.set_paused(playback.status == "paused");
        now.set_busy(matches!(playback.status.as_str(), "resolving" | "loading"));
        now.set_duration(seekbar::duration(state) as f32);
        now.set_remaining(seekbar::trailing(state, 0, 60_000).starts_with('-'));
        now.set_seek_style((&settings.progress_bar_style).into());
        now.set_lead(self.lead.0);
        now.set_deep(self.lead.1);
        now.set_shuffle(queue.shuffle);
        now.set_repeat(queue.repeat.eq_ignore_ascii_case("one") || queue.repeat.eq_ignore_ascii_case("all"));
        now.set_repeat_one(queue.repeat.eq_ignore_ascii_case("one"));
        now.set_queued(queue.tracks.len() as i32);
        now.set_index(queue.current_index);
        now.set_sleeping(bars::in_use(state).contains(&"SLEEP_TIMER"));
        now.set_sleep_hint(playback.sleep.remaining_ms.map_or("Sleep timer".into(), |ms| format!("Sleep timer, {} left", clock(ms))).into());
        now.set_elsewhere(state.connect.target.is_some() || state.connect.controlled_by.is_some());
        now.set_speed(settings.playback_speed);
        now.set_volume(playback.volume);
        now.set_muted(playback.muted);
        now.set_boost(playback.volume_boost_percent.max(100) as i32);
        player.set_style(if settings.player_bar_style.is_empty() { "INLINE" } else { settings.player_bar_style.as_str() }.into());
        player.set_top(settings.desktop.bar_position == "TOP");
        player.set_tall(bars::height(state));
        player.set_floats(bars::floats(state));
        player.set_clock(settings.taskbar_clock);
        // The buttons a bar has are asked for again as the settings change, or what is in use does.
        let used = bars::in_use(state).iter().map(|b| b.len() as i32).fold(0, |all, n| all * 16 + n);
        player.set_rev(self.rev.wrapping_mul(4096).wrapping_add(used));
    }

    /// The clock on the taskbar's own bar.
    pub fn time() -> SharedString {
        chrono::Local::now().format("%H:%M").to_string().into()
    }

    /// Now playing's foot: where it plays, the line sung, its album, or how it comes.
    pub fn foot(&self) -> SharedString {
        let state = &self.state;
        let Some(track) = state.current() else { return "".into() };
        match (&state.connect.target, sung_line(state, track), &track.album) {
            (Some(device), ..) => format!("Playing on {}", device.name),
            (_, Some(line), _) => line,
            (_, _, Some(album)) => album.title.clone(),
            _ => state.playback.format.clone().unwrap_or_default(),
        }
        .into()
    }

    fn queue(&mut self) {
        let line_up = self.win.global::<LineUp>();
        let queue = &self.state.queue;
        let count = tracks_line(queue.tracks.len());
        line_up.set_line(if queue.current_index >= 0 { format!("{count} • {} playing", queue.current_index + 1) } else { count }.into());
        let songs = self.songs(&queue.tracks);
        let first = usize::try_from(queue.current_index).map_or(0, |i| i + 1).min(songs.len());
        line_up.set_first(first as i32);
        list!(line_up, get_next, set_next, songs[first..].to_vec());
        list!(line_up, get_songs, set_songs, songs);
        list!(line_up, get_suggestions, set_suggestions, self.songs(&queue.suggestions));
        let from = queue.suggestions_from.as_ref();
        line_up.set_from(from.map_or("Autoplay".into(), |f| format!("Autoplay · {f}")).into());
        line_up.set_from_short(from.map_or("Autoplay".into(), |f| format!("Autoplay · from {f}")).into());
        line_up.set_autoplay(on(&self.part("settings"), "autoplay"));
        line_up.set_stops(self.state.playback.stop_after_current);
    }

    fn lyrics(&mut self) {
        let view = self.win.global::<Lyrics>();
        let lyrics = &self.state.lyrics;
        let ours = self.state.current().is_some_and(|t| lyrics_are_for(lyrics.track_key.as_deref(), t));
        let shown = lyrics.shown().filter(|s| !s.lines.is_empty());
        view.set_found(if lyrics.loading || !ours { 0 } else if shown.is_some() { 1 } else { 2 });
        view.set_message(lyrics.error.clone().unwrap_or_else(|| "No lyrics found for this song.".into()).into());
        let provider = shown.map(|s| s.provider.as_str());
        let sources = lyrics.sources.iter().filter(|s| !s.lines.is_empty()).map(|s| Lyric { name: (&s.name).into(), provider: (&s.provider).into(), on: provider == Some(&s.provider) });
        list!(view, get_sources, set_sources, sources.collect());
        let lines = shown.map(|s| s.lines.as_slice()).unwrap_or_default();
        let lines = lines.iter().map(|l| Line {
            text: if l.text.trim().is_empty() { "· · ·".into() } else { (&l.text).into() },
            start: l.start_ms.unwrap_or(0) as f32,
            timed: l.start_ms.is_some(),
        });
        list!(view, get_lines, set_lines, lines.collect());
        view.set_synced(shown.is_some_and(|s| s.synced));
        view.set_by(shown.and_then(|s| s.attribution.as_deref()).unwrap_or_default().into());
        self.sung();
    }

    /// The line sung now, and when the next one is.
    pub fn sung(&self) -> Option<u64> {
        let source = self.state.lyrics.shown().filter(|s| s.synced && !s.lines.is_empty());
        let starts: Vec<Option<u64>> = source.map(|s| s.lines.iter().map(|l| l.start_ms).collect()).unwrap_or_default();
        let position = self.state.position_ms();
        self.win.global::<Lyrics>().set_now(line_now(&starts, position).map_or(-1, |i| i as i32));
        starts.iter().flatten().find(|s| **s > position).map(|s| s - position)
    }

    // -------------------------------------------------------------------------------------------------------- the pages

    fn home(&mut self) {
        let view = self.win.global::<Home>();
        let state = &self.state;
        let home = &state.home;
        let now = chrono::Local::now();
        view.set_greeting(greeting(chrono::Timelike::hour(&now)).into());
        // Through December, as the year ends.
        view.set_season(chrono::Datelike::month(&now) == 12);
        view.set_settings_here(matches!(state.settings.settings_button.as_str(), "" | "home"));
        let account = self.part("account");
        let signed_in = on(&account, "signedIn");
        let name = account["name"].as_str().or(account["username"].as_str()).unwrap_or_default();
        view.set_signed_in(signed_in);
        view.set_face(if signed_in { self.cover(account["avatar"].as_str()) } else { "".into() });
        view.set_letter(if signed_in { letter(name) } else { "".into() });
        let filter = if home.filter.is_empty() { "ALL" } else { home.filter.as_str() };
        list!(view, get_filters, set_filters, FILTERS.iter().map(|(name, title)| choice(name, *title, filter.eq_ignore_ascii_case(name))).collect());
        let radio = state.queue.radio.as_deref().unwrap_or_default();
        let is = |title: &str| radio == format!("{title} radio");
        let moods = MOODS.iter().map(|(name, title)| Choice { icon: Icon::Radio as i32, ..choice(name, *title, is(title)) });
        list!(view, get_moods, set_moods, moods.collect());
        let doing = if state.playback.status == "resolving" { "Starting" } else { "Playing" };
        view.set_mood(if MOODS.iter().any(|(_, title)| is(title)) { format!("{doing} {radio}") } else { String::new() }.into());
        view.set_error(home.error.as_deref().unwrap_or_default().into());
        view.set_loading(home.loading);
        let mut shelves = Vec::new();
        let mut songs = |id: &str, title: &str, line: &str, tracks: &[Track]| {
            if !tracks.is_empty() {
                let mixed = tracks.iter().any(|t| t.provider != tracks[0].provider);
                shelves.push((Shelf { id: id.into(), title: title.into(), line: line.into(), mixed, ..Default::default() }, self.songs(tracks), Vec::new()));
            }
        };
        songs("pinned", "Pinned", "Kept here by you", &home.pinned);
        songs("recent", "Jump back in", "Where you left off", &home.recent);
        for section in &home.sections {
            let line = section.subtitle.as_deref().unwrap_or_default();
            if section.playlists.is_empty() {
                let mixed = section.tracks.iter().any(|t| t.provider != section.tracks[0].provider);
                shelves.push((Shelf { id: (&section.id).into(), title: (&section.title).into(), line: line.into(), mixed, ..Default::default() }, self.songs(&section.tracks), Vec::new()));
            } else {
                shelves.push(self.list_shelf(&section.id, &section.title, line, &section.playlists));
            }
        }
        view.set_shelves(Self::shelves(view.get_shelves(), shelves));
    }

    fn list_shelf(&self, id: &str, title: &str, line: &str, playlists: &[Playlist]) -> (Shelf, Vec<Song>, Vec<List>) {
        let mixed = playlists.iter().any(|p| p.provider != playlists[0].provider);
        let lists = playlists.iter().map(|p| self.list(p, playlist_line(p))).collect();
        (Shelf { id: id.into(), title: title.into(), line: line.into(), mixed, ..Default::default() }, Vec::new(), lists)
    }

    fn search(&mut self) {
        let view = self.win.global::<Find>();
        let found = &self.state.search;
        let kind = if found.kind.is_empty() { "MUSIC" } else { found.kind.as_str() };
        let mode = if found.mode.is_empty() { "HYBRID" } else { found.mode.as_str() };
        let known = self.part("account")["username"].is_string();
        view.set_kind(kind.into());
        list!(view, get_kinds, set_kinds, KINDS.iter().filter(|(name, _)| known || *name != "USERS").map(|(name, title)| choice(name, *title, *name == kind)).collect());
        list!(view, get_modes, set_modes, MODES.iter().map(|(name, title)| choice(name, *title, *name == mode)).collect());
        view.set_hint(
            match kind {
                "PLAYLISTS" => "A playlist's name or a mood: “lofi”, “gym”, “90s hits”, or !ytm, !sc for one service",
                "ARTISTS" => "An artist's name, on every service or with !ytm, !sc, !sp, !bc, !am, !dz, !td for one",
                "LYRICS" => "A line of the words; YouTube Music finds the song",
                "USERS" => "Somebody on Noctorium, by @username or name",
                _ => "Artists, songs, albums and playlists, or !ytm, !sc, !sp, !bc, !am, !dz, !td for one service",
            }
            .into(),
        );
        // What was searched is Noctorium's: the box takes its words when they come from elsewhere.
        if view.get_text().is_empty() && !found.query.is_empty() && !self.typed {
            view.set_text((&found.query).into());
        }
        view.set_loading(found.loading);
        let asked = !found.query.trim().is_empty();
        view.set_asked(asked);
        view.set_nothing(format!("Search {}", MODES.iter().find(|(name, _)| *name == mode).map_or("everywhere", |(_, title)| title)).into());
        view.set_nothing_line(if mode == "HYBRID" { "YouTube Music, YouTube videos, SoundCloud and Bandcamp results appear together." } else { "What Noctorium finds shows here." }.into());
        let mut lists: Vec<&Playlist> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for p in &found.playlists {
            if !lists.iter().any(|q| q.key == p.key) {
                lists.push(p);
                if !names.contains(&marks::name(&p.provider)) {
                    names.push(marks::name(&p.provider));
                }
            }
        }
        let grid = matches!(kind, "PLAYLISTS" | "ARTISTS");
        view.set_grid(grid);
        view.set_from(format!("From {}", services_line(&names)).into());
        view.set_lists_title(if found.tracks.is_empty() { "Playlists" } else { "Albums and artists" }.into());
        let none = lists.is_empty();
        list!(view, get_lists, set_lists, lists.into_iter().map(|p| self.list(p, playlist_line(p))).collect());
        // By service, as the Hybrid search's answer is: each service's songs under its name.
        let mut providers: Vec<&str> = Vec::new();
        for t in found.tracks.iter().filter(|_| !grid) {
            if !providers.contains(&t.provider.as_str()) {
                providers.push(&t.provider);
            }
        }
        let shelves = providers.iter().map(|provider| {
            let songs = found.tracks.iter().filter(|t| t.provider == *provider).map(|t| self.song(t)).collect();
            (Shelf { id: format!("found:{provider}").into(), title: format!("Songs on {}", marks::name(provider)).into(), provider: (*provider).into(), ..Default::default() }, songs, Vec::new())
        });
        view.set_songs(Self::shelves(view.get_songs(), shelves.collect()));
        let words = match kind {
            _ if found.loading => "",
            "ARTISTS" if none => "No artists by that name.",
            "PLAYLISTS" if none => "No playlists by that name.",
            "ARTISTS" | "PLAYLISTS" => "",
            _ if found.tracks.is_empty() => "Nothing found.",
            _ => "",
        };
        view.set_none(words.into());
    }

    fn library(&mut self) {
        let view = self.win.global::<Lib>();
        let lib = &self.state.library;
        let liked = lib.playlists.iter().filter(|p| p.liked).map(|p| {
            let songs = p.track_count.map_or("Liked songs".into(), |n| format!("{n} songs"));
            self.list(p, format!("{} · {songs}", marks::name(&p.provider)))
        });
        list!(view, get_liked, set_liked, liked.collect());
        list!(view, get_local, set_local, lib.local.iter().map(|l| self.local(l)).collect());
        list!(view, get_others, set_others, lib.playlists.iter().filter(|p| !p.liked).map(|p| self.list(p, playlist_line(p))).collect());
        view.set_loading(lib.loading);
        view.set_error([&lib.error, &lib.open_error].into_iter().flatten().cloned().collect::<Vec<_>>().join("\n").into());
        let empty = lib.playlists.is_empty() && lib.local.is_empty() && !lib.loading;
        view.set_empty(if empty { "Sign in to YouTube Music or SoundCloud in Noctorium, and their playlists show here." } else { "" }.into());

        let kind = open_kind(lib);
        view.set_open(kind.into());
        view.set_open_loading(lib.open_loading);
        let mut shown = Shown::default();
        let tracks = self.songs_in("open");
        match (kind, &lib.artist, &lib.open, &lib.open_local) {
            ("artist", Some(artist), Some(open), _) => {
                let count = open.tracks.as_deref().unwrap_or_default().len();
                let mut line = vec![marks::name(&artist.provider).to_string()];
                line.extend((count > 0).then(|| format!("{count} songs")));
                line.extend(artist.followers.clone());
                shown = Shown {
                    key: open.key.clone(),
                    kind: "Artist".into(),
                    title: artist.name.clone(),
                    line: line.join(" · "),
                    cover: artist.picture.clone(),
                    about: artist.about.clone().unwrap_or_default(),
                    url: artist.page_url.clone().unwrap_or_default(),
                    url_line: format!("Their page on {}", marks::name(&artist.provider)),
                    ..Shown::default()
                };
            }
            ("local", _, _, Some(local)) => {
                shown = Shown {
                    key: format!("local:{}", local.id),
                    kind: if local.smart.is_some() { "Smart playlist" } else { "Noctorium playlist" }.into(),
                    title: local.title.clone(),
                    line: format!("{} songs", local.tracks.len()),
                    cover: local.artwork_url.clone(),
                    editable: local.smart.is_none(),
                    none: if !local.tracks.is_empty() { "" } else if local.smart.is_some() { "No songs match its rules yet." } else { "No songs yet: add some from any song's menu." },
                    ..Shown::default()
                };
            }
            ("list", _, Some(open), _) => {
                let count = format!("{} songs", open.track_count.unwrap_or(tracks.len() as u32));
                shown = Shown {
                    key: open.key.clone(),
                    kind: if open.liked { "Liked songs".into() } else { format!("Playlist · {}", marks::name(&open.provider)) },
                    title: open.title.clone(),
                    line: [open.owner_name.clone(), Some(count)].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                    cover: open.artwork_url.clone(),
                    editable: open.editable,
                    ..Shown::default()
                };
            }
            _ => {}
        }
        view.set_open_key(shown.key.into());
        view.set_kind(shown.kind.into());
        view.set_title(shown.title.into());
        view.set_line(shown.line.into());
        view.set_cover(self.cover(shown.cover.as_deref().or(tracks.first().and_then(|t| t.artwork_url.as_deref()))));
        view.set_editable(shown.editable);
        view.set_about(shown.about.into());
        view.set_page_url(shown.url.into());
        view.set_page_line(shown.url_line.into());
        view.set_none(shown.none.into());
        list!(view, get_songs, set_songs, tracks.iter().map(|t| self.song(t)).collect());
        let rows = lib.artist.iter().filter(|_| kind == "artist").flat_map(|a| &a.rows).map(|row| self.list_shelf(&row.title, &row.title, "", &row.playlists));
        view.set_rows(Self::shelves(view.get_rows(), rows.collect()));
    }

    fn downloads(&mut self) {
        let view = self.win.global::<Kept>();
        let d = &self.state.downloads;
        let megabytes = |bytes: u64| format!("{:.1} MB", bytes as f64 / 1_048_576.0);
        let whole = d.entries.iter().map(|e| e.bytes).sum();
        view.set_line(if d.entries.is_empty() { "Nothing kept yet".to_string() } else { format!("{} • {} on this computer", tracks_line(d.entries.len()), megabytes(whole)) }.into());
        view.set_message(d.message.as_deref().unwrap_or_default().into());
        let jobs = d.active.iter().map(|job| {
            let failed = job.stage.eq_ignore_ascii_case("failed");
            let line = job.detail.clone().unwrap_or_else(|| if failed { "Failed".into() } else { format!("{:.0}%", job.progress * 100.0) });
            Job { key: (&job.track.key).into(), title: (&job.track.title).into(), line: line.into(), cover: self.cover(job.track.artwork_url.as_deref()), progress: job.progress, failed }
        });
        list!(view, get_jobs, set_jobs, jobs.collect());
        list!(view, get_songs, set_songs, d.entries.iter().map(|e| Song { note: megabytes(e.bytes).into(), ..self.song(&e.track) }).collect());
        let link = self.part("link");
        let status = link["status"].as_str().unwrap_or("idle");
        view.set_link_busy(status == "opening");
        view.set_link_bad(status == "failed");
        view.set_link_says(match status {
            "opening" => "Opening…".into(),
            "done" | "failed" => link["message"].as_str().map_or_else(|| format!("{} songs", link["trackCount"].as_u64().unwrap_or(0)), str::to_string).into(),
            _ => "".into(),
        });
    }

    fn connect(&mut self) {
        let view = self.win.global::<LinkUp>();
        let c = &self.state.connect;
        view.set_enabled(c.enabled);
        view.set_available(c.available);
        view.set_this_device((&c.this_device).into());
        view.set_controlled_by(c.controlled_by.as_deref().unwrap_or_default().into());
        view.set_target(c.target.as_ref().map(|t| t.name.as_str()).unwrap_or_default().into());
        view.set_busy(c.busy);
        let devices = c.devices.iter().map(|d| Device { id: (&d.id).into(), name: (&d.name).into(), icon: device_icon(&d.kind), on: c.target.as_ref().is_some_and(|t| t.id == d.id) });
        list!(view, get_devices, set_devices, devices.collect());
    }

    fn person(&self, person: &Value, opened: bool) -> Person {
        let line = [person["line"].as_str(), person["about"].as_str().filter(|_| opened)].into_iter().flatten().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
        Person {
            name: text(person, "name"),
            username: text(person, "username"),
            line: line.into(),
            face: self.cover(person["avatar"].as_str()),
            letter: letter(person["name"].as_str().unwrap_or_default()),
            follow: text(person, "followLabel"),
            following: on(person, "following"),
            follows_you: on(person, "followsYou"),
            host: on(person, "host"),
        }
    }

    fn people(&mut self) {
        let view = self.win.global::<People>();
        let (account, people) = (self.part("account"), self.part("people"));
        let username = text(&account, "username");
        let about = format!("{} songs · {:.0} hours", account["streams"].as_u64().unwrap_or(0), account["hours"].as_f64().unwrap_or(0.0));
        view.set_signed_in(on(&account, "signedIn"));
        view.set_name(text(&account, "name"));
        view.set_line(if username.is_empty() { about } else { format!("@{username} · {about}") }.into());
        view.set_username(username);
        view.set_face(self.cover(account["avatar"].as_str()));
        view.set_letter(letter(account["name"].as_str().unwrap_or_default()));
        view.set_profile_error(text(&account, "profileError"));
        view.set_private(on(&account, "private"));
        view.set_searching(on(&people, "searching"));
        let chosen = people["list"].as_str().unwrap_or_default();
        let lists = [("friends", "Friends"), ("followers", "Followers"), ("following", "Following")];
        list!(view, get_lists, set_lists, lists.iter().map(|(id, label)| choice(id, format!("{label} {}", account[*id].as_u64().unwrap_or(0)), chosen == *id)).collect());
        view.set_error(text(&people, "error"));
        view.set_loading(on(&people, "loading"));
        view.set_nobody(text(&people, "nobody"));
        list!(view, get_found, set_found, people["found"].as_array().into_iter().flatten().map(|p| self.person(p, false)).collect());
        let opened = &people["opened"];
        view.set_opened(opened.is_object());
        view.set_open(self.person(opened, true));
        let visible = opened.is_object() && opened["visible"].as_bool() != Some(false);
        let plays = opened["recentPlays"].as_array().filter(|_| visible);
        view.set_closed(if visible && plays.is_none() { format!("{} keeps what they listen to to themselves.", opened["name"].as_str().unwrap_or_default()) } else { String::new() }.into());
        let now = &opened["nowPlaying"];
        view.set_plays_now(plays.is_some() && now.is_object());
        view.set_now_title(text(now, "title"));
        view.set_now_line(format!("{} · playing now", now["artist"].as_str().unwrap_or_default()).into());
        view.set_now_cover(self.cover(now["artworkUrl"].as_str()));
        let plays = plays.into_iter().flatten().map(|p| Played { text: format!("{} · {}", p["title"].as_str().unwrap_or_default(), p["artist"].as_str().unwrap_or_default()).into() });
        list!(view, get_played, set_played, plays.collect());
    }

    fn together(&mut self) {
        let view = self.win.global::<Room>();
        let room = self.part("together");
        view.set_says(text(&room, "says"));
        view.set_message(text(&room, "message"));
        view.set_busy(on(&room, "busy"));
        view.set_code(text(&room, "code"));
        view.set_link(text(&room, "link"));
        view.set_host(on(&room, "isHost"));
        view.set_everyone(on(&room, "everyone"));
        view.set_party(on(&room, "party"));
        let link = text(&room, "partyLink");
        view.set_party_line(link.trim_start_matches("https://").into());
        if view.get_party_link() != link {
            view.set_qr(if link.is_empty() { Default::default() } else { pictures::qr(&link) });
            view.set_party_link(link);
        }
        list!(view, get_members, set_members, room["members"].as_array().into_iter().flatten().map(|m| self.person(m, false)).collect());
    }

    // -------------------------------------------------------------------------------------------------------- settings

    pub fn settings_page(&mut self) {
        let view = self.win.global::<Set>();
        let raw = self.part("settings");
        let words = view.get_words().trim().to_string();
        let group = self.group;
        list!(view, get_groups, set_groups, GROUPS.iter().map(|g| choice(g, *g, words.is_empty() && *g == group)).collect());
        view.set_shown(format!("{group}/{words}").into());
        let before = view.get_settings();
        // An older Noctorium does not send every one of them.
        let wanted = SETTINGS.iter().filter(|s| if words.is_empty() { s.group == group } else { wanted(s, &words) }).filter(|s| s.at.is_empty() || raw.pointer(s.at).is_some());
        let settings = wanted.map(|s| {
            let now = raw.pointer(s.at).cloned().unwrap_or(Value::Null);
            let mut made = Setting { title: s.title.into(), about: s.about.into(), command: s.command.into(), ..Default::default() };
            made.kind = kind_name(&s.kind).into();
            match s.kind {
                Kind::Switch => made.on = now.as_bool().unwrap_or(false),
                Kind::Clock => made.value = now.as_f64().unwrap_or(0.0) as f32,
                Kind::Slider(_, least, most, step, unit) => {
                    made.value = now.as_f64().unwrap_or(least) as f32;
                    (made.least, made.most, made.step, made.unit) = (least as f32, most as f32, step as f32, unit.into());
                }
                Kind::Own(_) => {}
                _ => {
                    let old = before.iter().find(|b| b.title == made.title).map(|b| b.choices).unwrap_or_default();
                    let all = options(s, &raw).into_iter().map(|(value, title, about)| Choice { about: about.unwrap_or_default().into(), ..choice("", title, value == now) });
                    made.choices = reuse(old, all.collect());
                }
            }
            made
        });
        let settings = settings.collect();
        list!(view, get_settings, set_settings, settings);

        let look = look::now();
        let array = |of: &Value| of.as_array().cloned().unwrap_or_default();
        let theme = |t: &Value| {
            let colour = |part: &str| look::hex(t[part].as_str().unwrap_or_default(), look.card);
            Theme { name: text(t, "name"), title: text(t, "title"), page: colour("background"), card: colour("card"), accent: colour("accent"), text: colour("text"), on: t["name"] == self.state.settings.theme.as_str() }
        };
        list!(view, get_themes, set_themes, array(&raw["themes"]).iter().map(theme).collect());
        let colours = PARTS.iter().map(|(part, title)| {
            let colour = look::hex(raw["colours"][*part].as_str().unwrap_or_default(), look.card);
            Swatch { part: (*part).into(), title: (*title).into(), colour, hex: look::written(colour).into() }
        });
        list!(view, get_colours, set_colours, colours.collect());
        let saved = array(&raw["more"]["savedThemes"]);
        list!(view, get_saved, set_saved, saved.iter().map(|t| Choice { about: text(t, "code"), ..choice(t["name"].as_str().unwrap_or_default(), text(t, "name"), false) }).collect());
        let looks = array(&raw["more"]["looks"]);
        list!(view, get_looks, set_looks, looks.iter().map(|l| Choice { about: if on(l, "own") { "own" } else { "" }.into(), ..choice(l["name"].as_str().unwrap_or_default(), text(l, "name"), false) }).collect());
        view.set_undo(on(&raw["more"], "canUndoLook"));
        let bar = self.win.global::<Player>().get_style();
        list!(view, get_bars, set_bars, bars::STYLES.iter().map(|(name, title)| choice(name, *title, bar == *name)).collect());
        let layout = self.state.settings.desktop.now_playing_layout.as_str();
        list!(view, get_layouts, set_layouts, LAYOUTS.iter().map(|(name, title)| choice(name, *title, layout == *name || (layout.is_empty() && *name == "SIDE_BY_SIDE"))).collect());
        let buttons = array(&raw["desktop"]["buttons"]);
        let button = |b: &Value| {
            let name = b["name"].as_str().unwrap_or_default();
            choice(name, b["title"].as_str().unwrap_or(name), bar_has(&raw, name))
        };
        list!(view, get_buttons, set_buttons, buttons.iter().map(button).collect());
        let hybrid = array(&raw["hybridSearch"]);
        let services = array(&raw["hybridServices"]);
        list!(view, get_hybrid, set_hybrid, services.iter().filter_map(Value::as_str).map(|name| choice(name, marks::name(name), hybrid.iter().any(|h| h == name))).collect());
        let signed_in = accounts(&raw, &self.part("account")).into_iter().map(|(name, on, who)| {
            let words = if !on { "Not signed in".into() } else if who.is_empty() { "Signed in".into() } else { who };
            Pair { left: name.into(), right: words.into(), heading: false, lit: on }
        });
        list!(view, get_accounts, set_accounts, signed_in.collect());
        view.set_version(format!("Noctorium {} · Noctorium Slint {}", self.state.settings.version, crate::version()).into());
    }

    pub fn year(&self) {
        let view = self.win.global::<Year>();
        let pages = match &self.year {
            None => {
                view.set_found(0);
                return;
            }
            Some(None) => {
                view.set_found(2);
                return;
            }
            Some(Some(pages)) => pages,
        };
        let leaf = |l: &noctorium_client::desktop::year::Leaf| Leaf { big: (&l.big).into(), about: (&l.about).into(), list: ModelRc::new(VecModel::from_iter(l.list.iter().map(SharedString::from))) };
        view.set_pages(ModelRc::new(VecModel::from_iter(pages.iter().map(leaf))));
        view.set_at(0);
        view.set_found(1);
    }

    pub fn show_toasts(&self) {
        let toasts = self.toasts.iter().map(|(text, bad, _)| Toast { text: text.into(), bad: *bad });
        list!(self.win.global::<crate::Over>(), get_toasts, set_toasts, toasts.collect());
    }

    /// The visualiser moved on by the time since it was last drawn. False once there is nothing left to move.
    pub fn draw_sound(&mut self) -> bool {
        let stage = self.win.global::<Stage>();
        let playing = self.state.playback.status == "playing";
        let now = std::time::Instant::now();
        let since = now.duration_since(self.drawn).as_secs_f32().min(0.1);
        self.drawn = now;
        let bands = if playing { std::mem::take(&mut self.sound.bands) } else { Vec::new() };
        self.sound.motion.step(&bands, since, self.state.settings.animations);
        if playing {
            self.sound.bands = bands;
        }
        let shapes = paint::visualiser(&look::now(), self.sound_style(), stage.get_sound_w(), stage.get_sound_h(), &self.sound, playing);
        list!(stage, get_sound, set_sound, shapes);
        playing || self.sound.motion.bars.iter().chain(&self.sound.motion.caps).any(|b| *b > 0.002)
    }
}

/// What is said of whatever is open in the Library.
#[derive(Default)]
struct Shown {
    key: String,
    kind: String,
    title: String,
    line: String,
    cover: Option<String>,
    editable: bool,
    about: String,
    url: String,
    url_line: String,
    none: &'static str,
}

struct Dress {
    colours: Colours,
    text: f32,
    corners: f32,
    moving: bool,
    rev: i32,
    icons: i32,
    font: SharedString,
}

impl Dress {
    fn put(&self, look: &Look, pictures: &crate::Pictures) {
        let c = &self.colours;
        look.set_page(c.page);
        look.set_panel(c.panel);
        look.set_card(c.card);
        look.set_raised(c.raised);
        look.set_line(c.line);
        look.set_text(c.text);
        look.set_subtext(c.subtext);
        look.set_faint(c.faint);
        look.set_accent(c.accent);
        look.set_on_accent(c.on_accent);
        look.set_error(c.error);
        look.set_light(c.light);
        look.set_moving(self.moving);
        look.set_text_scale(self.text);
        look.set_corner_scale(self.corners);
        look.set_rev(self.rev);
        look.set_font(self.font.clone());
        pictures.set_icons(self.icons);
    }
}

fn kind_name(kind: &Kind) -> &'static str {
    match kind {
        Kind::Switch => "switch",
        Kind::Slider(..) => "slider",
        Kind::Clock => "clock",
        Kind::Own(own) => match own {
            Own::Themes => "themes",
            Own::Colours => "colours",
            Own::SavedThemes => "saved",
            Own::Looks => "looks",
            Own::PlayerBar => "bars",
            Own::BarButtons => "buttons",
            Own::Layouts => "layouts",
            Own::Hybrid => "hybrid",
            Own::EmptyCache => "cache",
            Own::Accounts => "accounts",
            Own::Version => "version",
        },
        _ => "choices",
    }
}

/// The group Settings opens on.
pub const FIRST_GROUP: &str = LOOK;
