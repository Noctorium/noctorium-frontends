//! The screens, each drawn afresh from the state when its part changes (see `App::pump`), in the Kotlin app's order
//! and layout.

use crate::{greeting, hbox, icon_button, label, lit, message, scrolled, text_button, time, vbox, App, Open, Page};
use gtk::glib;
use gtk::prelude::*;
use noctorium_client::parts::{Playlist, Track};
use noctorium_client::track_json;
use serde_json::{json, Value};
use std::rc::Rc;

const FILTERS: [(&str, &str); 8] = [
    ("all", "All"),
    ("youtube_music", "YouTube Music"),
    ("soundcloud", "SoundCloud"),
    ("bandcamp", "Bandcamp"),
    ("spotify", "Spotify"),
    ("deezer", "Deezer"),
    ("tidal", "Tidal"),
    ("apple_music", "Apple Music"),
];
const MOODS: [(&str, &str); 7] =
    [("FOCUS", "Focus"), ("GYM", "Gym"), ("CHILL", "Chill"), ("PARTY", "Party"), ("SLEEP", "Sleep"), ("SAD", "Sad"), ("HAPPY", "Happy")];
/// The settings drawn here as switches: (the part's field and the command, which share a name; what it is called).
const SWITCHES: [(&str, &str); 7] = [
    ("autoplay", "Autoplay when the queue ends"),
    ("avoidRecent", "Autoplay avoids songs played lately"),
    ("keepQueue", "Keep the queue between runs"),
    ("skipNonMusic", "Skip the parts of videos that aren't music"),
    ("songCache", "Load whole songs ahead"),
    ("animations", "Animations"),
    ("discord", "Show what's playing on Discord"),
];

fn page_box() -> gtk::Box {
    let page = vbox(8);
    page.add_css_class("page");
    page
}

fn chip(text: &str, on: bool) -> gtk::Button {
    let chip = gtk::Button::with_label(text);
    chip.add_css_class("chip");
    lit(&chip, on);
    chip
}

fn chips() -> gtk::Box {
    let row = hbox(8);
    row.set_margin_top(6);
    row
}

fn plural(count: usize, one: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") }
}

impl App {
    fn chip_sending(self: &Rc<Self>, text: &str, on: bool, kind: &'static str, fields: Value) -> gtk::Button {
        let chip = chip(text, on);
        let app = self.clone();
        chip.connect_clicked(move |_| app.send(kind, fields.clone()));
        chip
    }

    /// A song as a row: its cover, title and artists, and its length. `pick` is what a click does.
    fn song_row(self: &Rc<Self>, track: &Track, on: bool, pick: impl Fn() + 'static) -> gtk::Widget {
        let inside = hbox(12);
        inside.append(&self.cover(track.artwork_url.as_deref(), 44, false));
        let words = vbox(0);
        words.set_hexpand(true);
        words.set_valign(gtk::Align::Center);
        words.append(&label(&track.title, ""));
        words.append(&label(&track.artist_line, "subtle"));
        inside.append(&words);
        inside.append(&label(&track.duration_ms.map(time).unwrap_or_default(), "subtle"));
        let row = gtk::Button::builder().child(&inside).build();
        row.add_css_class("row");
        lit(&row, on);
        row.connect_clicked(move |_| pick());
        row.upcast()
    }

    /// Songs that play from `list` when clicked.
    fn songs(self: &Rc<Self>, tracks: &[Track], origin: &str) -> gtk::Box {
        let list = vbox(6);
        let all: Rc<Vec<Track>> = Rc::new(tracks.to_vec());
        for track in tracks {
            let (app, all, track2, origin) = (self.clone(), all.clone(), track.clone(), origin.to_string());
            list.append(&self.song_row(track, false, move || app.play(&track2, &all, &origin)));
        }
        list
    }

    fn card(self: &Rc<Self>, art: Option<&str>, title: &str, sub: &str, round: bool, pick: impl Fn() + 'static) -> gtk::Widget {
        let inside = vbox(6);
        inside.append(&self.cover(art, 150, round));
        let title = label(title, "");
        title.set_max_width_chars(17);
        title.set_wrap(true);
        title.set_lines(2);
        inside.append(&title);
        let sub = label(sub, "subtle");
        sub.set_max_width_chars(17);
        inside.append(&sub);
        let card = gtk::Button::builder().child(&inside).build();
        card.add_css_class("card");
        card.connect_clicked(move |_| pick());
        card.upcast()
    }

    fn song_card(self: &Rc<Self>, track: &Track, list: &Rc<Vec<Track>>, origin: &str) -> gtk::Widget {
        let (app, list, track2, origin) = (self.clone(), list.clone(), track.clone(), origin.to_string());
        self.card(track.artwork_url.as_deref(), &track.title, &track.artist_line, false, move || app.play(&track2, &list, &origin))
    }

    fn playlist_card(self: &Rc<Self>, playlist: &Playlist) -> gtk::Widget {
        let sub = playlist.owner_name.clone().unwrap_or_default();
        let (app, key) = (self.clone(), playlist.key.clone());
        self.card(playlist.artwork_url.as_deref(), &playlist.title, &sub, false, move || app.open_playlist(&key))
    }

    /// A titled row of cards, scrolled sideways, as Home's shelves are.
    fn shelf(&self, title: &str, subtitle: Option<&str>, items: Vec<gtk::Widget>) -> gtk::Widget {
        let shelf = vbox(2);
        shelf.append(&label(title, "title-2"));
        if let Some(subtitle) = subtitle.filter(|s| !s.is_empty()) {
            shelf.append(&label(subtitle, "subtle"));
        }
        let row = hbox(4);
        for item in items {
            row.append(&item);
        }
        let sideways = gtk::ScrolledWindow::builder()
            .vscrollbar_policy(gtk::PolicyType::Never)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .child(&row)
            // Room for a title on two lines: a least content height counts for nothing with the vertical policy Never.
            .height_request(240)
            .propagate_natural_height(true)
            .build();
        shelf.append(&sideways);
        shelf.upcast()
    }

    pub fn home(self: &Rc<Self>) -> gtk::Widget {
        let home = self.state.borrow().home.clone();
        let radio = self.state.borrow().queue.radio.clone().unwrap_or_default();
        let page = page_box();
        let head = hbox(16);
        let hour = glib::DateTime::now_local().map_or(12, |t| t.hour());
        // The greeting over the services' chips, and the gear, the year and the account beside both.
        let hello = vbox(6);
        hello.set_hexpand(true);
        hello.append(&label(greeting(hour), "title-1"));
        let filters = chips();
        let filter = if home.filter.is_empty() { "all" } else { home.filter.as_str() };
        for (id, title) in FILTERS {
            filters.append(&self.chip_sending(title, filter.eq_ignore_ascii_case(id), "filter", json!({ "filter": id })));
        }
        let sideways = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::External).child(&filters).build();
        hello.append(&sideways);
        head.append(&hello);
        if self.settings_on_home() {
            let gear = icon_button("emblem-system-symbolic", "Settings");
            let app = self.clone();
            gear.connect_clicked(move |_| app.go(Page::Settings));
            head.append(&gear);
        }
        // The year in review, through December as the app has it.
        if glib::DateTime::now_local().is_ok_and(|t| t.month() == 12) {
            let year = self.chip_sending("Your year", false, "showWindow", json!({ "page": "year" }));
            year.set_valign(gtk::Align::Center);
            head.append(&year);
        }
        head.append(&self.account());
        page.append(&head);
        let moods = chips();
        for (id, title) in MOODS {
            moods.append(&self.chip_sending(title, radio == format!("{title} radio"), "moodRadio", json!({ "mood": id })));
        }
        page.append(&moods);
        if !home.pinned.is_empty() {
            let list = Rc::new(home.pinned.clone());
            let cards = home.pinned.iter().map(|t| self.song_card(t, &list, "Pinned")).collect();
            page.append(&self.shelf("Pinned", Some("Kept here by you"), cards));
        }
        if !home.recent.is_empty() {
            let list = Rc::new(home.recent.clone());
            let cards = home.recent.iter().map(|t| self.song_card(t, &list, "Jump back in")).collect();
            page.append(&self.shelf("Jump back in", Some("Where you left off"), cards));
        }
        for section in &home.sections {
            let list = Rc::new(section.tracks.clone());
            let mut cards: Vec<gtk::Widget> = section.playlists.iter().map(|p| self.playlist_card(p)).collect();
            cards.extend(section.tracks.iter().map(|t| self.song_card(t, &list, &section.title)));
            page.append(&self.shelf(&section.title, section.subtitle.as_deref(), cards));
        }
        if let Some(error) = &home.error {
            page.append(&label(error, "subtle"));
        }
        if home.sections.is_empty() && home.recent.is_empty() {
            page.append(&if home.loading { gtk::Spinner::builder().spinning(true).build().upcast() } else { message("Nothing here yet. Play something, or sign in to a service in Noctorium.") });
        }
        scrolled(&page).upcast()
    }

    /// The account's picture, which opens a choice of what Noctorium's own window shows of it.
    fn account(self: &Rc<Self>) -> gtk::MenuButton {
        let button = gtk::MenuButton::builder().has_frame(false).valign(gtk::Align::Center).tooltip_text("Your account").build();
        match self.state.borrow().account_picture() {
            Some(picture) => button.set_child(Some(&self.cover(Some(picture), 36, true))),
            None => button.set_icon_name("avatar-default-symbolic"),
        }
        let choices = vbox(2);
        let popover = gtk::Popover::builder().child(&choices).build();
        for (text, page) in [("Account", "account"), ("Year in review", "year")] {
            let choice = gtk::Button::builder().label(text).has_frame(false).build();
            let (app, popover) = (self.clone(), popover.downgrade());
            choice.connect_clicked(move |_| {
                if let Some(popover) = popover.upgrade() {
                    popover.popdown();
                }
                app.send("showWindow", json!({ "page": page }));
            });
            choices.append(&choice);
        }
        button.set_popover(Some(&popover));
        button
    }

    /// An entry that sends `kind` with its text in `field`, focused again after a redraw it caused.
    fn entry(self: &Rc<Self>, placeholder: &str, text: &str, kind: &'static str, field: &'static str) -> gtk::Entry {
        let entry = gtk::Entry::builder().placeholder_text(placeholder).text(text).hexpand(true).build();
        let app = self.clone();
        entry.connect_activate(move |entry| {
            let text = entry.text().trim().to_string();
            if !text.is_empty() {
                app.focus_entry.set(true);
                let mut fields = serde_json::Map::new();
                fields.insert(field.into(), json!(text));
                app.send(kind, Value::Object(fields));
            }
        });
        if self.focus_entry.replace(false) {
            let focus = entry.clone();
            glib::idle_add_local_once(move || {
                focus.grab_focus();
                focus.set_position(-1);
            });
        }
        entry
    }

    pub fn search(self: &Rc<Self>) -> gtk::Widget {
        let search = self.state.borrow().search.clone();
        let page = page_box();
        page.append(&label("Search", "title-1"));
        page.append(&self.entry(
            "Artists, songs, albums and playlists, or !ytm, !sc, !sp, !bc, !am, !dz, !td for one service",
            &search.query,
            "search",
            "query",
        ));
        let kinds = chips();
        let kind = if search.kind.is_empty() { "MUSIC" } else { search.kind.as_str() };
        for (id, title) in [("MUSIC", "Everything"), ("PLAYLISTS", "Playlists"), ("LYRICS", "Lyrics")] {
            kinds.append(&self.chip_sending(title, kind == id, "searchKind", json!({ "kind": id })));
        }
        page.append(&kinds);
        if search.loading {
            page.append(&gtk::Spinner::builder().spinning(true).build());
        }
        if !search.artists.is_empty() {
            let cards = search
                .artists
                .iter()
                .map(|a| {
                    let (app, provider, name) = (self.clone(), a.provider.clone(), a.name.clone());
                    self.card(None, &a.name, "Artist", true, move || {
                        app.send("openArtist", json!({ "provider": provider, "name": name }));
                        *app.open.borrow_mut() = None;
                        app.go(Page::Playlist);
                    })
                })
                .collect();
            page.append(&self.shelf("Artists", None, cards));
        }
        if !search.tracks.is_empty() {
            page.append(&label("Songs", "title-2"));
            page.append(&self.songs(&search.tracks, "Search"));
        }
        if !search.playlists.is_empty() {
            let cards = search.playlists.iter().map(|p| self.playlist_card(p)).collect();
            page.append(&self.shelf("Playlists and albums", None, cards));
        }
        if search.query.is_empty() && !search.loading {
            page.append(&message("Find something to play\nEvery service at once — or paste a link from any of them."));
        }
        scrolled(&page).upcast()
    }

    pub fn link(self: &Rc<Self>) -> gtk::Widget {
        let said = self.state.borrow().raw.get("link").and_then(|l| l["message"].as_str().map(str::to_string));
        let page = page_box();
        page.append(&label("Paste a link", "title-1"));
        let about = label("A song, an album or a playlist from YouTube Music, YouTube, SoundCloud, Bandcamp, Spotify, Apple Music, Deezer or Tidal. It plays as soon as it is pasted.", "subtle");
        about.set_wrap(true);
        page.append(&about);
        page.append(&self.entry("https://music.youtube.com/watch?v=…", "", "openLink", "text"));
        if let Some(said) = said {
            page.append(&label(&said, "subtle"));
        }
        page.upcast()
    }

    pub fn library(self: &Rc<Self>) -> gtk::Widget {
        let library = self.state.borrow().library.clone();
        let page = page_box();
        let head = hbox(9);
        let words = vbox(2);
        words.set_hexpand(true);
        words.append(&label("Your library", "title-1"));
        words.append(&label("Playlists you made or imported here, and playlists from your accounts and the links you follow.", "subtle"));
        head.append(&words);
        let name = gtk::Entry::builder().placeholder_text("The playlist's name").build();
        let naming = gtk::Popover::builder().child(&name).build();
        let new = gtk::MenuButton::builder().label("New playlist").css_classes(["accented"]).popover(&naming).valign(gtk::Align::Center).build();
        let (app, over) = (self.clone(), naming.downgrade());
        name.connect_activate(move |name| {
            let title = name.text().trim().to_string();
            if !title.is_empty() {
                app.send("createPlaylist", json!({ "title": title }));
                name.set_text("");
                if let Some(over) = over.upgrade() {
                    over.popdown();
                }
            }
        });
        head.append(&new);
        let paste = text_button("Paste link", "");
        let app = self.clone();
        paste.connect_clicked(move |_| app.go(Page::Link));
        head.append(&paste);
        let reload = icon_button("view-refresh-symbolic", "Reload playlists");
        let app = self.clone();
        reload.connect_clicked(move |_| app.send("refreshLibrary", json!({ "force": true })));
        head.append(&reload);
        page.append(&head);
        if let Some(error) = &library.error {
            page.append(&label(error, "subtle"));
        }
        let pinned = |key: &str| library.pinned.iter().position(|k| k == key).unwrap_or(usize::MAX);
        let liked = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(12).row_spacing(12).max_children_per_line(3).build();
        for playlist in library.playlists.iter().filter(|p| p.liked) {
            let inside = hbox(16);
            inside.append(&gtk::Image::builder().icon_name("emblem-favorite-symbolic").pixel_size(30).build());
            let words = vbox(2);
            words.set_hexpand(true);
            words.append(&label(&playlist.title, "title-2"));
            let count = playlist.track_count.map(|n| format!("  ·  {}", plural(n as usize, "song"))).unwrap_or_default();
            words.append(&label(&format!("{}{count}", provider_name(&playlist.provider)), ""));
            inside.append(&words);
            inside.append(&gtk::Image::from_icon_name("media-playback-start-symbolic"));
            let card = gtk::Button::builder().child(&inside).build();
            card.add_css_class("liked");
            let (app, key) = (self.clone(), playlist.key.clone());
            card.connect_clicked(move |_| app.open_playlist(&key));
            liked.insert(&card, -1);
        }
        if liked.first_child().is_some() {
            page.append(&liked);
        }
        let mut local = library.local.clone();
        local.sort_by_key(|p| pinned(&format!("local:{}", p.id)));
        for playlist in &local {
            let key = format!("local:{}", playlist.id);
            let line = format!("{} • made in Noctorium", plural(playlist.tracks.len(), "track"));
            let art = playlist.artwork_url.clone().or_else(|| playlist.tracks.first().and_then(|t| t.artwork_url.clone()));
            let (app, id) = (self.clone(), playlist.id.clone());
            page.append(&self.library_row(art.as_deref(), &playlist.title, &line, &key, pinned(&key) != usize::MAX, move || app.open_local(&id)));
        }
        if !local.is_empty() {
            page.append(&label("From your accounts and links", "group"));
        }
        let mut lists: Vec<&Playlist> = library.playlists.iter().filter(|p| !p.liked).collect();
        lists.sort_by_key(|p| pinned(&p.key));
        for playlist in &lists {
            let line = [playlist.owner_name.clone(), playlist.track_count.map(|n| plural(n as usize, "track"))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" • ");
            let line = if line.is_empty() { provider_name(&playlist.provider).to_string() } else { line };
            let (app, key) = (self.clone(), playlist.key.clone());
            page.append(&self.library_row(playlist.artwork_url.as_deref(), &playlist.title, &line, &playlist.key, pinned(&playlist.key) != usize::MAX, move || app.open_playlist(&key)));
        }
        if library.loading && lists.is_empty() {
            page.append(&gtk::Spinner::builder().spinning(true).build());
        } else if lists.is_empty() && local.is_empty() && liked.first_child().is_none() {
            page.append(&message("No playlists yet\nPlaylists you own on a connected service appear here."));
        }
        scrolled(&page).upcast()
    }

    /// A playlist as the Library lists it: cover, title, its line, and the pin.
    fn library_row(self: &Rc<Self>, art: Option<&str>, title: &str, line: &str, pin_key: &str, pinned: bool, pick: impl Fn() + 'static) -> gtk::Widget {
        let inside = hbox(12);
        inside.append(&self.cover(art, 52, false));
        let words = vbox(0);
        words.set_hexpand(true);
        words.set_valign(gtk::Align::Center);
        words.append(&label(title, ""));
        words.append(&label(line, "subtle"));
        inside.append(&words);
        let open = gtk::Button::builder().child(&inside).hexpand(true).build();
        open.add_css_class("plain");
        open.add_css_class("card");
        open.connect_clicked(move |_| pick());
        let pin = icon_button("view-pin-symbolic", if pinned { "Unpin" } else { "Pin to the top" });
        lit(&pin, pinned);
        let (app, key) = (self.clone(), pin_key.to_string());
        pin.connect_clicked(move |_| app.send("togglePin", json!({ "key": key })));
        let row = hbox(6);
        row.add_css_class("row");
        row.append(&open);
        row.append(&pin);
        row.upcast()
    }

    pub fn playlist(self: &Rc<Self>) -> gtk::Widget {
        let library = self.state.borrow().library.clone();
        let open = self.open.borrow().clone();
        let page = page_box();
        let back = icon_button("go-previous-symbolic", "Back to library");
        let app = self.clone();
        let closing = open.clone();
        back.connect_clicked(move |_| {
            app.send(if matches!(closing, Some(Open::Local(_))) { "closeLocal" } else { "closePlaylist" }, json!({}));
            app.go(Page::Library);
        });
        back.set_halign(gtk::Align::Start);
        page.append(&back);
        // The local playlist, the service one, or an artist (opened from Search: no key of ours).
        let (title, art, line, tracks, round, play) = match &open {
            Some(Open::Local(id)) => match library.open_local.as_ref().filter(|p| &p.id == id).or_else(|| library.local.iter().find(|p| &p.id == id)) {
                Some(p) => (
                    p.title.clone(),
                    p.artwork_url.clone().or_else(|| p.tracks.first().and_then(|t| t.artwork_url.clone())),
                    format!("{} • made in Noctorium", plural(p.tracks.len(), "track")),
                    p.tracks.clone(),
                    false,
                    json!({ "kind": "playLocal", "id": id }),
                ),
                None => return self.loading_or(library.open_loading, "This playlist is not open."),
            },
            _ => match library.open.as_ref() {
                Some(p) => {
                    let tracks = p.tracks.clone().unwrap_or_default();
                    let artist = library.artist.as_ref().filter(|a| a.name == p.title);
                    let count = p.track_count.map_or(tracks.len(), |n| n as usize);
                    let line = [Some(provider_name(&p.provider).to_string()), p.owner_name.clone(), Some(plural(count, "track"))]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" • ");
                    let art = artist.and_then(|a| a.picture.clone()).or_else(|| p.artwork_url.clone()).or_else(|| tracks.first().and_then(|t| t.artwork_url.clone()));
                    (p.title.clone(), art, line, tracks, artist.is_some(), json!({ "kind": "playPlaylist", "key": p.key }))
                }
                None => return self.loading_or(library.open_loading, "This playlist is not open. It may have been deleted, or the library is still loading."),
            },
        };
        let hero = hbox(20);
        hero.append(&self.cover(art.as_deref(), 160, round));
        let words = vbox(6);
        words.set_valign(gtk::Align::Center);
        words.append(&label(&title, "title-1"));
        words.append(&label(&line, "subtle"));
        let buttons = hbox(9);
        for (text, shuffle) in [("Play all", false), ("Shuffle", true)] {
            let button = text_button(text, if shuffle { "" } else { "accent" });
            let (app, mut command) = (self.clone(), play.clone());
            let kind = command["kind"].as_str().unwrap_or("playPlaylist").to_string();
            if let Some(fields) = command.as_object_mut() {
                fields.remove("kind");
            }
            command["shuffle"] = json!(shuffle);
            button.connect_clicked(move |_| app.send(&kind, command.clone()));
            buttons.append(&button);
        }
        words.append(&buttons);
        hero.append(&words);
        page.append(&hero);
        if let Some(error) = &library.open_error {
            page.append(&label(error, "subtle"));
        }
        if let Some(artist) = library.artist.as_ref().filter(|a| a.name == title) {
            if let Some(about) = &artist.about {
                let about = label(about, "subtle");
                about.set_wrap(true);
                about.set_lines(4);
                page.append(&about);
            }
            for row in &artist.rows {
                let cards = row.playlists.iter().map(|p| self.playlist_card(p)).collect();
                page.append(&self.shelf(&row.title, None, cards));
            }
        }
        let list = vbox(6);
        let kind = play["kind"].as_str().unwrap_or("playPlaylist").to_string();
        for track in &tracks {
            let (app, mut command, kind, key) = (self.clone(), play.clone(), kind.clone(), track.key.clone());
            if let Some(fields) = command.as_object_mut() {
                fields.remove("kind");
            }
            command["startAt"] = json!(key);
            list.append(&self.song_row(track, false, move || app.send(&kind, command.clone())));
        }
        page.append(&list);
        if library.open_loading {
            page.append(&gtk::Spinner::builder().spinning(true).build());
        }
        scrolled(&page).upcast()
    }

    fn loading_or(&self, loading: bool, words: &str) -> gtk::Widget {
        if loading { gtk::Spinner::builder().spinning(true).valign(gtk::Align::Center).vexpand(true).build().upcast() } else { message(words) }
    }

    pub fn downloads(self: &Rc<Self>) -> gtk::Widget {
        let downloads = self.state.borrow().downloads.clone();
        let page = page_box();
        let head = hbox(9);
        let title = label("Downloads", "title-1");
        title.set_hexpand(true);
        head.append(&title);
        if !downloads.entries.is_empty() {
            let play = text_button("Play all", "accent");
            let app = self.clone();
            play.connect_clicked(move |_| app.send("playDownloads", json!({})));
            head.append(&play);
        }
        page.append(&head);
        if let Some(said) = &downloads.message {
            page.append(&label(said, "subtle"));
        }
        for job in &downloads.active {
            let row = vbox(4);
            row.add_css_class("row");
            row.append(&label(&job.track.title, ""));
            row.append(&label(&job.detail.clone().unwrap_or_else(|| job.stage.clone()), "subtle"));
            row.append(&gtk::ProgressBar::builder().fraction(f64::from(job.progress.clamp(0.0, 1.0))).build());
            page.append(&row);
        }
        for entry in &downloads.entries {
            let (app, key) = (self.clone(), entry.track.key.clone());
            page.append(&self.song_row(&entry.track, false, move || app.send("playDownloads", json!({ "startAt": key }))));
        }
        if downloads.entries.is_empty() && downloads.active.is_empty() {
            page.append(&message("Nothing downloaded yet\nDownload a song or a playlist in Noctorium to keep it on this computer."));
        }
        scrolled(&page).upcast()
    }

    pub fn now_playing(self: &Rc<Self>) -> gtk::Widget {
        let state = self.state.borrow();
        let Some(track) = state.current().cloned() else {
            return message("Nothing playing\nFind something on Home or in Search, and it plays here.");
        };
        let queue = state.queue.clone();
        let lyrics = state.lyrics.clone();
        let playing = state.playback.status == "playing";
        let liked = state.is_liked(&track);
        let error = state.playback.error.clone().filter(|_| state.playback.status == "error");
        drop(state);
        // Side by side, the app's default layout: the record on the left, the queue or the lyrics beside it.
        let page = hbox(28);
        page.add_css_class("page");
        let record = vbox(10);
        record.set_valign(gtk::Align::Center);
        record.set_size_request(380, -1);
        let cover = self.cover(track.artwork_url.as_deref(), 360, false);
        cover.set_halign(gtk::Align::Center);
        record.append(&cover);
        let title = label(&track.title, "title-1");
        title.set_xalign(0.5);
        title.set_justify(gtk::Justification::Center);
        title.set_wrap(true);
        title.set_lines(2);
        title.set_max_width_chars(20);
        record.append(&title);
        let artist = label(&track.artist_line, "subtle");
        artist.set_xalign(0.5);
        record.append(&artist);
        let controls = hbox(10);
        controls.set_halign(gtk::Align::Center);
        let like = icon_button("emblem-favorite-symbolic", "Like");
        lit(&like, liked);
        let (app, liking) = (self.clone(), track.clone());
        like.connect_clicked(move |_| app.send("like", json!({ "track": track_json(&liking) })));
        controls.append(&like);
        for (icon, tip, kind) in [
            ("media-skip-backward-symbolic", "Previous", "previous"),
            (if playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" }, if playing { "Pause" } else { "Play" }, "toggle"),
            ("media-skip-forward-symbolic", "Next", "next"),
        ] {
            let button = icon_button(icon, tip);
            if kind == "toggle" {
                button.add_css_class("big");
            }
            let app = self.clone();
            button.connect_clicked(move |_| app.send(kind, json!({})));
            controls.append(&button);
        }
        let follow = icon_button("contact-new-symbolic", "Follow the artist");
        let app = self.clone();
        follow.connect_clicked(move |_| app.send("follow", json!({})));
        controls.append(&follow);
        record.append(&controls);
        if let Some(error) = error {
            record.append(&label(&error, "subtle"));
        }
        page.append(&record);
        let panel = vbox(10);
        panel.set_hexpand(true);
        let tabs = chips();
        let lyrics_tab = self.lyrics_tab.get();
        for (text, on) in [("Up next", !lyrics_tab), ("Lyrics", lyrics_tab)] {
            let chip = chip(text, on);
            let (app, wants, asking) = (self.clone(), text == "Lyrics", track.clone());
            chip.connect_clicked(move |_| {
                app.lyrics_tab.set(wants);
                if wants {
                    app.send("lyrics", json!({ "track": track_json(&asking) }));
                }
                app.draw();
            });
            tabs.append(&chip);
        }
        panel.append(&tabs);
        let body = vbox(6);
        let mut sung = Vec::new();
        if lyrics_tab {
            let ours = lyrics.track_key.as_deref().is_some_and(|k| k.split('|').next() == Some(track.key.as_str()));
            let source = lyrics
                .sources
                .iter()
                .find(|s| Some(&s.provider) == lyrics.selected.as_ref() && !s.lines.is_empty())
                .or_else(|| lyrics.sources.iter().find(|s| !s.lines.is_empty()));
            match source.filter(|_| ours) {
                Some(source) => {
                    // Lit and followed by tick(), as the song plays.
                    for line in &source.lines {
                        let words = label(&line.text, "lyric");
                        words.set_ellipsize(gtk::pango::EllipsizeMode::None);
                        words.set_wrap(true);
                        body.append(&words);
                        sung.push((line.start_ms, words));
                    }
                    if let Some(by) = &source.attribution {
                        body.append(&label(by, "subtle"));
                    }
                }
                None if lyrics.loading || !ours => body.append(&gtk::Spinner::builder().spinning(true).build()),
                None => body.append(&message(lyrics.error.as_deref().unwrap_or("No lyrics for this song"))),
            }
            // Asked once per song, so a reply that is not for it cannot ask again and again.
            if !ours && !lyrics.loading && *self.asked_lyrics.borrow() != track.key {
                *self.asked_lyrics.borrow_mut() = track.key.clone();
                self.send("lyrics", json!({ "track": track_json(&track) }));
            }
        } else {
            let start = usize::try_from(queue.current_index + 1).unwrap_or(0);
            for (i, upcoming) in queue.tracks.iter().enumerate().skip(start) {
                let app = self.clone();
                body.append(&self.song_row(upcoming, false, move || app.send("jump", json!({ "index": i }))));
            }
            if !queue.suggestions.is_empty() {
                let from = queue.suggestions_from.as_deref().map(|f| format!("Autoplay · {f}")).unwrap_or_else(|| "Autoplay".into());
                body.append(&label(&from, "group"));
                for suggestion in &queue.suggestions {
                    body.append(&self.song_row(suggestion, false, || {}));
                }
            }
            if queue.tracks.len() <= start && queue.suggestions.is_empty() {
                body.append(&message("The queue is empty"));
            }
        }
        let scroll = scrolled(&body);
        panel.append(&scroll);
        if !sung.is_empty() {
            *self.sung.borrow_mut() = Some(crate::Sung { lines: sung, now: None, body, scroll });
        }
        page.append(&panel);
        page.upcast()
    }

    pub fn queue(self: &Rc<Self>) -> gtk::Widget {
        let queue = self.state.borrow().queue.clone();
        let page = page_box();
        let head = hbox(9);
        let title = label("Queue", "title-1");
        title.set_hexpand(true);
        head.append(&title);
        for (text, kind) in [("Shuffle what's next", "shuffleUpcoming"), ("Clear what's next", "clearUpcoming")] {
            let button = text_button(text, "");
            let app = self.clone();
            button.connect_clicked(move |_| app.send(kind, json!({})));
            head.append(&button);
        }
        page.append(&head);
        if let Some(origin) = &queue.origin {
            page.append(&label(&format!("Playing from {origin}"), "subtle"));
        }
        for (i, track) in queue.tracks.iter().enumerate() {
            let app = self.clone();
            let row = hbox(6);
            let song = self.song_row(track, i as i32 == queue.current_index, move || app.send("jump", json!({ "index": i })));
            song.set_hexpand(true);
            row.append(&song);
            let remove = icon_button("list-remove-symbolic", "Remove from the queue");
            let app = self.clone();
            remove.connect_clicked(move |_| app.send("removeQueue", json!({ "index": i })));
            row.append(&remove);
            page.append(&row);
        }
        if !queue.suggestions.is_empty() {
            page.append(&label(&queue.suggestions_from.as_deref().map(|f| format!("Autoplay · {f}")).unwrap_or_else(|| "Autoplay".into()), "group"));
            for suggestion in &queue.suggestions {
                page.append(&self.song_row(suggestion, false, || {}));
            }
        }
        if queue.tracks.is_empty() {
            page.append(&message("The queue is empty\nPlay something and what's next shows here."));
        }
        scrolled(&page).upcast()
    }

    pub fn connect(self: &Rc<Self>) -> gtk::Widget {
        let connect = self.state.borrow().connect.clone();
        let page = page_box();
        page.append(&label("Connect", "title-1"));
        if !connect.available {
            page.append(&message("Noctorium Connect isn't available here."));
            return page.upcast();
        }
        page.append(&label(&format!("This device: {}", connect.this_device), "subtle"));
        if let Some(target) = &connect.target {
            page.append(&label(&format!("Playing on {}", target.name), "title-2"));
            let back = text_button("Bring it back here", "accent");
            back.set_halign(gtk::Align::Start);
            let app = self.clone();
            back.connect_clicked(move |_| app.send("bringBack", json!({})));
            page.append(&back);
        }
        if let Some(by) = &connect.controlled_by {
            page.append(&label(&format!("Controlled by {by}"), "subtle"));
        }
        page.append(&label("Devices", "title-2"));
        for device in &connect.devices {
            let inside = hbox(12);
            inside.append(&gtk::Image::from_icon_name(if device.kind.eq_ignore_ascii_case("phone") { "phone-symbolic" } else { "computer-symbolic" }));
            inside.append(&label(&device.name, ""));
            let row = gtk::Button::builder().child(&inside).build();
            row.add_css_class("row");
            lit(&row, connect.target.as_ref().is_some_and(|t| t.id == device.id));
            let (app, id) = (self.clone(), device.id.clone());
            row.connect_clicked(move |_| app.send("playOn", json!({ "id": id })));
            page.append(&row);
        }
        if connect.devices.is_empty() {
            page.append(&message("No other devices found\nOpen Noctorium on another device on this network."));
        }
        scrolled(&page).upcast()
    }

    /// A room where everyone hears the same song at the same moment.
    pub fn together(self: &Rc<Self>) -> gtk::Widget {
        let (room, signed_in) = {
            let state = self.state.borrow();
            let part = |name: &str| state.raw.get(name).cloned().unwrap_or(Value::Null);
            (part("together"), part("account")["signedIn"] == true)
        };
        let page = page_box();
        page.append(&label("Listen together", "title-1"));
        let says = label(room["says"].as_str().unwrap_or_default(), "subtle");
        says.set_wrap(true);
        page.append(&says);
        if let Some(message) = room["message"].as_str() {
            page.append(&label(message, ""));
        }
        let sending = |text: &str, class: &str, kind: &'static str, fields: Value| {
            let button = text_button(text, class);
            button.set_halign(gtk::Align::Start);
            let app = self.clone();
            button.connect_clicked(move |_| app.send(kind, fields.clone()));
            button
        };
        let Some(code) = room["code"].as_str() else {
            if !signed_in {
                page.append(&label("Rooms are for people with a Noctorium account.", ""));
                page.append(&sending("Sign in in Noctorium", "accent", "showWindow", json!({ "page": "account" })));
                return scrolled(&page).upcast();
            }
            let free = room["busy"] != true;
            page.append(&label("Start a room", "title-2"));
            page.append(&label("What is playing now comes with you.", "subtle"));
            let start = sending("Start", "accent", "startRoom", json!({}));
            start.set_sensitive(free);
            page.append(&start);
            page.append(&label("Join a room", "title-2"));
            let join = self.entry("Its code or link, then Enter", "", "joinRoom", "code");
            join.set_sensitive(free);
            page.append(&join);
            return scrolled(&page).upcast();
        };
        page.append(&label(code, "title-2"));
        let copying = |text: &str, class: &str, link: &str| {
            let button = text_button(text, class);
            button.set_halign(gtk::Align::Start);
            let (app, link) = (self.clone(), link.to_string());
            button.connect_clicked(move |_| {
                app.window.clipboard().set_text(&link);
                app.say("Link copied");
            });
            button
        };
        let head = hbox(8);
        if let Some(link) = room["link"].as_str().filter(|l| !l.is_empty()) {
            head.append(&copying("Copy link", "accent", link));
        }
        head.append(&sending("Leave", "", "leaveRoom", json!({})));
        page.append(&head);
        if room["isHost"] == true {
            for (title, about, field, kind) in [
                ("Everyone has the controls", "Off: only you can play, pause and skip. Anyone can still add songs.", "everyone", "roomForEveryone"),
                ("Party", "Friends with a Noctorium account add songs from their phone's browser, no app needed.", "party", "roomParty"),
            ] {
                let row = hbox(12);
                row.add_css_class("row");
                let words = vbox(2);
                words.set_hexpand(true);
                words.append(&label(title, ""));
                words.append(&label(about, "subtle"));
                row.append(&words);
                let switch = gtk::Switch::builder().active(room[field] == true).valign(gtk::Align::Center).build();
                switch.update_property(&[gtk::accessible::Property::Label(title)]);
                let app = self.clone();
                switch.connect_state_set(move |_, on| {
                    app.send(kind, json!({ "on": on }));
                    glib::Propagation::Proceed
                });
                row.append(&switch);
                page.append(&row);
            }
        }
        if let Some(link) = room["partyLink"].as_str() {
            page.append(&copying("Copy the party's link", "", link));
        }
        page.append(&label("Listening", "title-2"));
        for member in room["members"].as_array().into_iter().flatten() {
            let row = hbox(12);
            row.add_css_class("row");
            row.append(&self.cover(member["avatar"].as_str(), 36, true));
            let name = label(member["name"].as_str().unwrap_or_default(), "");
            name.set_hexpand(true);
            row.append(&name);
            if member["host"] == true {
                row.append(&label("Host", "subtle"));
            }
            page.append(&row);
        }
        scrolled(&page).upcast()
    }

    pub fn settings(self: &Rc<Self>) -> gtk::Widget {
        let raw = self.state.borrow().raw.get("settings").cloned().unwrap_or(Value::Null);
        let page = page_box();
        page.append(&label("Settings", "title-1"));
        let head = hbox(10);
        head.append(&label("The same settings as Noctorium's. Sign-ins and the rest are in the app.", "subtle"));
        let open = text_button("Open in Noctorium", "");
        let app = self.clone();
        open.connect_clicked(move |_| app.send("showWindow", json!({ "page": "SETTINGS" })));
        head.append(&open);
        page.append(&head);
        page.append(&label("Theme", "title-2"));
        let themes = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(8).row_spacing(8).max_children_per_line(8).build();
        let current = raw["theme"].as_str().unwrap_or_default().to_string();
        for theme in raw["themes"].as_array().into_iter().flatten() {
            let (Some(name), Some(title)) = (theme["name"].as_str(), theme["title"].as_str()) else { continue };
            themes.insert(&self.chip_sending(title, name == current, "theme", json!({ "name": name })), -1);
        }
        page.append(&themes);
        page.append(&label("Playing", "title-2"));
        for (field, title) in SWITCHES {
            let Some(on) = raw[field].as_bool() else { continue };
            let row = hbox(12);
            row.add_css_class("row");
            let words = label(title, "");
            words.set_hexpand(true);
            row.append(&words);
            let switch = gtk::Switch::builder().active(on).valign(gtk::Align::Center).build();
            // Connected after it is set, so only a click sends.
            let app = self.clone();
            switch.connect_state_set(move |_, on| {
                app.send(field, json!({ "on": on }));
                glib::Propagation::Proceed
            });
            row.append(&switch);
            page.append(&row);
        }
        if let Some(version) = raw["version"].as_str() {
            page.append(&label(&format!("Noctorium {version} · Noctorium GTK {}", env!("CARGO_PKG_VERSION")), "subtle"));
        }
        scrolled(&page).upcast()
    }
}

/// A service as the app names it.
pub fn provider_name(provider: &str) -> &str {
    match provider {
        "YOUTUBE_MUSIC" => "YouTube Music",
        "YOUTUBE_VIDEO" => "YouTube",
        "SOUNDCLOUD" => "SoundCloud",
        "SPOTIFY" => "Spotify",
        "BANDCAMP" => "Bandcamp",
        "APPLE_MUSIC" => "Apple Music",
        "DEEZER" => "Deezer",
        "TIDAL" => "Tidal",
        "LOCAL" => "Noctorium",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_as_words() {
        assert_eq!(plural(1, "song"), "1 song");
        assert_eq!(plural(3, "track"), "3 tracks");
        assert_eq!(provider_name("YOUTUBE_MUSIC"), "YouTube Music");
    }
}
