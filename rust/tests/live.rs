//! The window against a running Noctorium, drawn without a screen: off unless asked for. Every screen is visited and
//! drawn to a PNG, and play, seek, queue reorder, search, a playlist, liked songs, lyrics and an artist's page are
//! checked through what Noctorium says back. It mutes Noctorium first.
//!
//! ```text
//! NOCTORIUM_ADDRESS=http://127.0.0.1:7320/?key=… NOCTORIUM_SHOTS=<folder> cargo test --test live -- --ignored --nocapture
//! ```

use eframe::egui::{self, vec2, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use noctorium::app::{App, Page};
use noctorium_client::State;
use std::time::{Duration, Instant};

fn wait(harness: &mut Harness<'_, App>, what: &str, done: impl Fn(&State) -> bool) {
    let start = Instant::now();
    while !done(&harness.state().state()) {
        assert!(start.elapsed() < Duration::from_secs(45), "waited too long for {what}");
        harness.step();
        std::thread::sleep(Duration::from_millis(100));
    }
    harness.run_steps(4);
}

fn shot(harness: &mut Harness<'_, App>, name: &str) {
    let Ok(folder) = std::env::var("NOCTORIUM_SHOTS") else { return };
    // Covers come over HTTP: a moment for them to arrive.
    for _ in 0..15 {
        harness.step();
        std::thread::sleep(Duration::from_millis(100));
    }
    let image = harness.render().expect("drawn");
    image.save(format!("{folder}/{name}.png")).expect("saved");
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    // The leftmost of that name: the rail's page rather than a setting called the same.
    harness.get_all_by_label(label).min_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).expect(label).click();
    harness.run_steps(3);
}

/// The widest thing named `title`: a song's row rather than its name in the player bar.
fn row<'h>(harness: &'h Harness<'_, App>, title: &'h str) -> egui_kittest::Node<'h> {
    harness.get_all_by_label(title).max_by(|a, b| a.rect().width().total_cmp(&b.rect().width())).expect("the song's row")
}

fn drag(harness: &mut Harness<'_, App>, from: Pos2, to: Pos2) {
    let modifiers = egui::Modifiers::NONE;
    let events = [
        egui::Event::PointerMoved(from),
        egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers },
        egui::Event::PointerMoved(from + vec2(0.0, 6.0)),
        egui::Event::PointerMoved(Pos2::new(to.x, (from.y + to.y) / 2.0)),
        egui::Event::PointerMoved(to),
        egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers },
    ];
    for event in events {
        harness.input_mut().events.push(event);
        harness.run_steps(2);
    }
}

#[test]
#[ignore]
fn every_screen_against_noctorium() {
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let mut harness = Harness::builder().with_size(vec2(1280.0, 1040.0)).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "Noctorium", |s| s.connected && !s.settings.colours.background.is_empty());
    if !harness.state().state().playback.muted {
        harness.state().command("mute", serde_json::json!({}));
        wait(&mut harness, "muted", |s| s.playback.muted);
    }
    shot(&mut harness, "01-home");

    // Search, and play what it finds.
    click(&mut harness, "Search");
    let field = harness.get_by_role(egui::accesskit::Role::TextInput);
    field.click();
    field.focus();
    harness.run_steps(2);
    // Noctorium keeps the last search, which the box shows: replaced, not added to.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(2);
    harness.get_by_role(egui::accesskit::Role::TextInput).type_text("daft punk get lucky");
    harness.run_steps(3);
    wait(&mut harness, "songs found", |s| !s.search.loading && !s.search.tracks.is_empty());
    shot(&mut harness, "02-search");
    let first = harness.state().state().search.tracks[0].clone();
    row(&harness, &first.title).click();
    wait(&mut harness, "it playing", |s| s.playback.status == "playing" && s.playback.track.as_ref().is_some_and(|t| t.key == first.key));
    // A search's song plays alone, autoplay after it: two more added from their rows' menus.
    // The rows in the window, above the player bar (the songs are grouped by service, so not in the wire's order), once the list has settled.
    let mut more = Vec::new();
    for _ in 0..100 {
        let found = harness.state().state().search.tracks.clone();
        more = found.iter().filter(|t| t.key != first.key && harness.query_all_by_label(&t.title).any(|n| n.rect().bottom() < 940.0)).take(2).cloned().collect();
        if more.len() == 2 {
            break;
        }
        harness.step();
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(more.len(), 2, "two more songs on screen");
    for track in &more {
        let place = row(&harness, &track.title).rect().center();
        harness.input_mut().events.push(egui::Event::PointerMoved(place));
        harness.run_steps(2);
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton { pos: place, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
            harness.run_steps(2);
        }
        harness.run_steps(3);
        click(&mut harness, "Add to queue");
    }
    let wanted = 1 + more.len();
    wait(&mut harness, "the songs queued", |s| s.queue.tracks.len() >= wanted);

    // Seek: the middle of the bar is the middle of the song.
    let duration = harness.state().state().playback.duration_ms;
    click(&mut harness, "Seek");
    wait(&mut harness, "the seek", |s| s.position_ms() > duration / 3);

    // Now playing, its lyrics, and the artist's page from their name.
    click(&mut harness, "Now playing");
    shot(&mut harness, "03-now-playing");
    click(&mut harness, "Lyrics");
    wait(&mut harness, "the lyrics", |s| noctorium::lyrics_are_for(s.lyrics.track_key.as_deref(), &first) && !s.lyrics.loading);
    shot(&mut harness, "04-lyrics");
    let artist = first.artists[0].name.clone();
    harness.get_all_by_label(&artist).last().expect("the artist's name").click();
    wait(&mut harness, "the artist's page", |s| s.library.artist.is_some() && !s.library.open_loading);
    assert_eq!(harness.state().page(), Page::Library);
    shot(&mut harness, "05-artist");
    click(&mut harness, "Back");
    wait(&mut harness, "the artist's page closed", |s| s.library.artist.is_none());

    // The queue: the third song dragged by its handle to the top.
    click(&mut harness, "Queue");
    let queue = harness.state().state().queue.tracks.clone();
    let rows: Vec<egui::Rect> = queue.iter().take(3).map(|t| row(&harness, &t.title).rect()).collect();
    drag(&mut harness, Pos2::new(rows[2].left() + 18.0, rows[2].center().y), Pos2::new(rows[0].left() + 18.0, rows[0].top() + 10.0));
    wait(&mut harness, "the queue reordered", |s| s.queue.tracks.first().is_some_and(|t| t.key == queue[2].key));
    shot(&mut harness, "06-queue");

    // The Library, liked songs where a service has them, and a Noctorium playlist made here with the song in it.
    click(&mut harness, "Library");
    wait(&mut harness, "the library", |s| !s.library.loading);
    shot(&mut harness, "07-library");
    let state = harness.state().state();
    if let Some(liked) = state.library.playlists.iter().find(|p| p.liked).cloned() {
        harness.get_all_by_label(&liked.title).last().unwrap().click();
        wait(&mut harness, "liked songs", |s| s.library.open.as_ref().is_some_and(|o| o.key == liked.key && o.tracks.is_some()));
        shot(&mut harness, "08-liked");
        click(&mut harness, "Back");
    } else {
        println!("no service's liked songs in this Noctorium: not checked");
    }
    let name = "Noctorium Rust check";
    if !state.library.local.iter().any(|l| l.title == name) {
        click(&mut harness, "New playlist");
        let field = harness.get_by_role(egui::accesskit::Role::TextInput);
        field.click();
        field.type_text(name);
        harness.run_steps(2);
        click(&mut harness, "Make it");
        wait(&mut harness, "the new playlist", |s| s.library.local.iter().any(|l| l.title == name));
    }
    let playing = harness.state().state().current().cloned().unwrap();
    let local = harness.state().state().library.local.iter().find(|l| l.title == name).cloned().unwrap();
    if !local.tracks.iter().any(|t| t.key == playing.key) {
        // The bar's button, then the playlist in its menu.
        harness.get_all_by_label("Add to playlist").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
        harness.run_steps(3);
        harness.get_all_by_label(name).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
        harness.run_steps(3);
    }
    wait(&mut harness, "the song in the playlist", |s| s.library.local.iter().any(|l| l.title == name && l.tracks.iter().any(|t| t.key == playing.key)));
    harness.get_all_by_label(name).max_by(|a, b| a.rect().width().total_cmp(&b.rect().width())).unwrap().click();
    wait(&mut harness, "the playlist open", |s| s.library.open_local.as_ref().is_some_and(|o| o.id == local.id));
    shot(&mut harness, "09-playlist");
    click(&mut harness, "Back");

    for (page, name) in [("Paste link", "10-link"), ("Downloads", "11-downloads"), ("Connect", "12-connect"), ("Home", "14-home-after"), ("Settings", "13-settings")] {
        click(&mut harness, page);
        shot(&mut harness, name);
    }
    click(&mut harness, "Pause");
    wait(&mut harness, "paused", |s| s.playback.status == "paused");
}

/// Every player bar, Now playing layout and seek bar, drawn to PNGs with the song that is loaded, then what was chosen put back.
#[test]
#[ignore]
fn every_bar_and_layout_against_noctorium() {
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let size = std::env::var("NOCTORIUM_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some(vec2(w.parse().ok()?, h.parse().ok()?)))).unwrap_or(vec2(1240.0, 800.0));
    let mut harness = Harness::builder().with_size(size).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "Noctorium", |s| s.connected && !s.settings.colours.background.is_empty() && s.current().is_some());
    let was = harness.state().state().settings;
    for bar in ["INLINE", "STACKED", "CENTERED", "SLIM", "SLIM_LEFT", "SPOTLIGHT", "FLOATING", "ISLAND", "DISPLAY", "TASKBAR", "TOOLBAR", "TOOLBAR_2"] {
        harness.state().command("playerBar", serde_json::json!({ "name": bar }));
        wait(&mut harness, bar, |s| s.settings.player_bar_style == bar);
        shot(&mut harness, &format!("bar-{bar}"));
    }
    harness.state().command("playerBar", serde_json::json!({ "name": was.player_bar_style }));
    click(&mut harness, "Now playing");
    for layout in ["SIDE_BY_SIDE", "PANEL_LEFT", "STAGE", "FOCUS", "BANNER", "SING_ALONG", "IMMERSIVE", "SPLIT", "COVER_FLOW", "TURNTABLE", "POSTER", "PLAYLIST"] {
        harness.state().command("nowPlayingLayout", serde_json::json!({ "name": layout }));
        wait(&mut harness, layout, |s| s.settings.desktop.now_playing_layout == layout);
        shot(&mut harness, &format!("now-{layout}"));
    }
    harness.state().command("nowPlayingLayout", serde_json::json!({ "name": was.desktop.now_playing_layout }));
}
/// What only shows when asked for: the panel beside a page, the year, a floating bar over a page's foot, and a light theme.
#[test]
#[ignore]
fn what_opens_against_noctorium() {
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let mut harness = Harness::builder().with_size(vec2(1240.0, 800.0)).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "Noctorium", |s| s.connected && !s.settings.colours.background.is_empty() && s.current().is_some());
    let was = harness.state().state().settings;
    click(&mut harness, "Home");
    click(&mut harness, "Up next");
    shot(&mut harness, "open-panel");
    // The bar's button, under the panel's tab of the same name, puts it away.
    harness.get_all_by_label("Up next").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    harness.run_steps(3);
    assert_eq!(harness.get_all_by_label("Up next").count(), 1);
    click(&mut harness, "Your account");
    click(&mut harness, "Year in review");
    assert_eq!(harness.state().page(), Page::Year);
    shot(&mut harness, "open-year");
    let theme = harness.state().state().raw["settings"]["theme"].as_str().unwrap_or("NIGHT").to_string();
    let themes = harness.state().state().raw["settings"]["themes"].as_array().cloned().unwrap_or_default();
    for (name, page) in [("Day", "Home"), ("Paper", "Now playing")] {
        let theme = themes.iter().find(|t| t["title"] == name).expect("the theme");
        harness.state().command("theme", serde_json::json!({ "name": theme["name"] }));
        click(&mut harness, page);
        wait(&mut harness, name, |s| s.settings.colours.light);
        shot(&mut harness, &format!("light-{name}"));
    }
    harness.state().command("theme", serde_json::json!({ "name": theme }));
    harness.state().command("barPosition", serde_json::json!({ "name": "TOP" }));
    harness.state().command("playerBar", serde_json::json!({ "name": "FLOATING" }));
    click(&mut harness, "Home");
    wait(&mut harness, "the bar on top", |s| s.settings.desktop.bar_position == "TOP" && s.settings.player_bar_style == "FLOATING");
    shot(&mut harness, "open-top");
    harness.state().command("barPosition", serde_json::json!({ "name": was.desktop.bar_position }));
    harness.state().command("playerBar", serde_json::json!({ "name": was.player_bar_style }));
    wait(&mut harness, "all put back", |s| s.settings.player_bar_style == was.player_bar_style && s.settings.desktop.bar_position == was.desktop.bar_position);
}

/// Every setting the page has is changed as the page changes it, read back from Noctorium, and put back.
#[test]
#[ignore]
fn every_setting_against_noctorium() {
    use noctorium_client::desktop::settings::{change, Kind, SETTINGS};
    use serde_json::{json, Value};
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let mut harness = Harness::builder().with_size(vec2(1280.0, 1040.0)).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "Noctorium", |s| s.connected && !s.settings.colours.background.is_empty());
    click(&mut harness, "Home");
    click(&mut harness, "Settings");
    for group in ["Player", "Lyrics", "Playback", "Volume", "Home and search", "Songs kept", "Accounts", "About", "Look"] {
        // The group's chip: the topmost of that name right of the sidebar.
        harness.get_all_by_label(group).filter(|n| n.rect().left() > 200.0).min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect(group).click();
        harness.run_steps(3);
        shot(&mut harness, &format!("settings-{group}"));
    }
    // One by hand: found by its words, and its switch pressed twice.
    harness.get_by_role(egui::accesskit::Role::TextInput).focus();
    harness.run_steps(2);
    harness.get_by_role(egui::accesskit::Role::TextInput).type_text("queue still there");
    harness.run_steps(3);
    for _ in 0..2 {
        let was = harness.state().state().raw["settings"]["keepQueue"].clone();
        harness.get_by_role(egui::accesskit::Role::CheckBox).click();
        wait(&mut harness, "the switch", |s| s.raw["settings"]["keepQueue"] != was);
    }
    shot(&mut harness, "settings-found");

    let mut changed = 0;
    let mut wrong = Vec::new();
    // Discord and Connect reach outside this computer's test copy; the Noctorium player is another program to start.
    for setting in SETTINGS.iter().filter(|s| !matches!(s.command, "discord" | "connect" | "noctoriumPlayer")) {
        let raw = harness.state().state().raw["settings"].clone();
        let Some(now) = raw.pointer(setting.at).cloned() else { continue };
        let other = |list: Vec<Value>| list.into_iter().find(|v| *v != now);
        let to = match &setting.kind {
            Kind::Switch | Kind::Either(..) => Some(json!(!now.as_bool().unwrap())),
            Kind::From(list) => other(raw.pointer(list).and_then(Value::as_array).expect(setting.title).iter().map(|i| if i.is_string() { i.clone() } else { i["name"].clone() }).collect()),
            Kind::Names(names) => other(names.iter().map(|n| json!(n.0)).collect()),
            Kind::Numbers(_, numbers) => other(numbers.iter().map(|n| json!(n.0)).collect()),
            Kind::Slider(_, _, most, ..) => Some(json!(*most as i64)),
            Kind::Clock => Some(json!(600)),
            Kind::Own(_) => None,
        };
        let Some(to) = to else { continue };
        let same = |a: &Value, b: &Value| a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| (a - b).abs() < 0.001);
        for wanted in [to, now] {
            let raw = harness.state().state().raw["settings"].clone();
            harness.state().command(setting.command, change(setting, &raw, wanted.clone()));
            let start = Instant::now();
            loop {
                harness.step();
                let heard = harness.state().state().raw["settings"].pointer(setting.at).cloned().unwrap_or_default();
                if same(&heard, &wanted) {
                    break;
                }
                if start.elapsed() > Duration::from_secs(4) {
                    wrong.push(format!("{} ({}) to {wanted}: still {heard}", setting.title, setting.command));
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        changed += 1;
    }
    println!("{changed} settings changed and put back");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Presses a key as a keyboard does, with nothing being typed in.
fn press(harness: &mut Harness<'_, App>, modifiers: egui::Modifiers, key: egui::Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(3);
}

/// Playlists made, named, filled, put in order, chosen by rules and thrown away; and the keyboard. Needs songs in the queue.
#[test]
#[ignore]
fn playlists_and_keys_against_noctorium() {
    use egui::{Key, Modifiers};
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let mut harness = Harness::builder().with_size(vec2(1280.0, 1040.0)).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "Noctorium with a queue", |s| s.connected && s.queue.tracks.len() > 2);
    let titled = |s: &State, title: &str| s.library.local.iter().find(|l| l.title == title).cloned();
    // Left by a run that stopped half-way.
    for old in harness.state().state().library.local.iter().filter(|l| l.title.starts_with("Rust check")) {
        harness.state().command("deletePlaylist", serde_json::json!({ "localId": old.id }));
    }
    wait(&mut harness, "none left over", |s| !s.library.local.iter().any(|l| l.title.starts_with("Rust check")));

    // The queue kept as a playlist, by its dialog.
    press(&mut harness, Modifiers::NONE, Key::Num7);
    assert_eq!(harness.state().page(), Page::Queue);
    harness.get_all_by_label("More").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    harness.run_steps(3);
    harness.get_by_label("Save as a playlist…").click();
    harness.run_steps(4);
    harness.get_by_role(egui::accesskit::Role::TextInput).type_text("Rust check");
    harness.run_steps(3);
    shot(&mut harness, "do-save-queue");
    harness.get_by_label("Save").click();
    wait(&mut harness, "the queue kept", |s| titled(s, "Rust check").is_some_and(|l| l.tracks.len() > 2));
    let kept = titled(&harness.state().state(), "Rust check").unwrap();

    // Opened, its first song dragged to third, and the one now first taken out by its menu.
    press(&mut harness, Modifiers::NONE, Key::Num4);
    harness.state().command("openLocal", serde_json::json!({ "id": kept.id }));
    wait(&mut harness, "it open", |s| s.library.open_local.as_ref().is_some_and(|l| l.id == kept.id));
    shot(&mut harness, "do-playlist");
    let grips: Vec<Pos2> = harness.get_all_by_label("Move this song").map(|g| g.rect().center()).collect();
    drag(&mut harness, grips[0], grips[2]);
    wait(&mut harness, "the first song third", |s| titled(s, "Rust check").is_some_and(|l| l.tracks[2].key == kept.tracks[0].key));
    let first = kept.tracks[1].clone();
    row(&harness, &first.title).click_secondary();
    harness.run_steps(4);
    shot(&mut harness, "do-song-menu");
    harness.get_by_label("Take out of this playlist").click();
    wait(&mut harness, "a song taken out", |s| titled(s, "Rust check").is_some_and(|l| !l.tracks.iter().any(|t| t.key == first.key)));

    // Renamed from its page.
    harness.get_all_by_label("More").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    harness.run_steps(3);
    harness.get_by_label("Rename…").click();
    harness.run_steps(4);
    harness.get_by_role(egui::accesskit::Role::TextInput).type_text(" two");
    harness.run_steps(2);
    harness.get_all_by_label("Rename").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    wait(&mut harness, "the new name", |s| s.library.local.iter().any(|l| l.id == kept.id && l.title != "Rust check"));

    // Escape closes it, and Alt+Left goes back to the queue.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    wait(&mut harness, "it closed", |s| s.library.open_local.is_none());
    press(&mut harness, Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(harness.state().page(), Page::Queue);

    // A smart one.
    press(&mut harness, Modifiers::NONE, Key::Num4);
    click(&mut harness, "Smart playlist");
    click(&mut harness, "Short songs");
    harness.run_steps(3);
    shot(&mut harness, "do-smart");
    click(&mut harness, "Make it");
    wait(&mut harness, "the smart playlist", |s| titled(s, "Short songs").is_some_and(|l| l.smart.is_some()));
    let made = titled(&harness.state().state(), "Short songs").unwrap();
    for id in [&made.id, &kept.id] {
        harness.state().command("deletePlaylist", serde_json::json!({ "localId": id }));
    }
    wait(&mut harness, "both thrown away", |s| !s.library.local.iter().any(|l| l.id == made.id || l.id == kept.id));

    // The keys that play.
    let before = harness.state().state();
    press(&mut harness, Modifiers::NONE, Key::M);
    wait(&mut harness, "M", |s| s.playback.muted != before.playback.muted);
    press(&mut harness, Modifiers::NONE, Key::M);
    wait(&mut harness, "M again", |s| s.playback.muted == before.playback.muted);
    press(&mut harness, Modifiers::NONE, Key::S);
    wait(&mut harness, "S", |s| s.queue.shuffle != before.queue.shuffle);
    press(&mut harness, Modifiers::NONE, Key::S);
    wait(&mut harness, "S again", |s| s.queue.shuffle == before.queue.shuffle);
    press(&mut harness, Modifiers::NONE, Key::ArrowDown);
    wait(&mut harness, "the arrow down", |s| s.playback.volume < before.playback.volume - 0.02);
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    wait(&mut harness, "the arrow up", |s| (s.playback.volume - before.playback.volume).abs() < 0.011);
    // Ctrl+F puts the caret in Search's box, where letters are letters.
    press(&mut harness, Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    assert_eq!(harness.state().page(), Page::Search);
    let muted = harness.state().state().playback.muted;
    press(&mut harness, Modifiers::NONE, Key::M);
    std::thread::sleep(Duration::from_millis(400));
    harness.run_steps(3);
    assert_eq!(harness.state().state().playback.muted, muted, "M typed in a box");
}

/// Pictures of the pages that need an account, against `client/tests/noctorium.py`, whose people are made up.
#[test]
#[ignore]
fn pages_of_an_account_drawn() {
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let mut harness = Harness::builder().with_size(vec2(1280.0, 900.0)).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "the stand-in", |s| s.connected && s.raw.get("account").is_some_and(|a| a["signedIn"] == true));
    for (page, name) in [("Your account", "account"), ("Listen together", "together"), ("Keyboard shortcuts", "keys")] {
        press(&mut harness, egui::Modifiers::NONE, egui::Key::Num1);
        harness.get_by_label("Your account").click();
        harness.run_steps(4);
        harness.get_all_by_label(page).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
        harness.run_steps(4);
        shot(&mut harness, &format!("page-{name}"));
    }
}

/// How long a frame takes while a playlist of thousands is scrolled, at 150%: `NOCTORIUM_LONG=5000` for the stand-in.
/// Only what this program does is counted, not the graphics card's part.
#[test]
#[ignore]
fn a_long_playlist_scrolled() {
    let address = noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS");
    let mut harness = Harness::builder().with_size(vec2(1280.0, 800.0)).with_pixels_per_point(1.5).wgpu().with_max_steps(200).build_eframe(|cc| {
        noctorium::app::prepare(&cc.egui_ctx);
        App::new(cc.egui_ctx.clone(), address)
    });
    wait(&mut harness, "the stand-in", |s| s.library.open_local.as_ref().is_some_and(|l| l.tracks.len() > 1000));
    press(&mut harness, egui::Modifiers::NONE, egui::Key::Num4);
    shot(&mut harness, "long-top");
    let mut took = Vec::new();
    for _ in 0..200 {
        harness.input_mut().events.push(egui::Event::PointerMoved(Pos2::new(700.0, 400.0)));
        harness.input_mut().events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -900.0), modifiers: egui::Modifiers::NONE });
        let start = Instant::now();
        harness.step();
        took.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    shot(&mut harness, "long-far");
    took.sort_by(f64::total_cmp);
    println!("a frame: {:.1} ms usually, {:.1} ms at the 95th", took[100], took[190]);
}
