//! What each press sends, on a made-up library, with nobody there to send it to.

mod stage;

use noctorium_client::desktop::settings::{change, options, Kind, Own, GROUPS, SETTINGS};
use noctorium_client::desktop::Page;
use noctorium_client::News;
use noctorium_slint::app::with;
use noctorium_slint::Stage as Drawn;
use noctorium_slint::{Bridge, Go, Kept, Lib, Over, Player, Set, Setting, Smart, Volume};
use serde_json::{json, Value};
use slint::platform::{Key, PointerEventButton};
use slint::{ComponentHandle, Model};
use stage::Stage;

/// What was sent since the last time this was asked.
fn sent() -> Vec<Value> {
    with(|app| std::mem::take(&mut app.sent)).unwrap()
}

fn only(what: &str) -> Value {
    let all = sent();
    assert_eq!(all.len(), 1, "{what}: {all:?}");
    all.into_iter().next().unwrap()
}

fn menu(stage: &Stage) -> Vec<String> {
    let over = stage.win.global::<Over>();
    assert!(over.get_menu_open(), "no menu is open");
    over.get_menu().iter().map(|l| l.text.to_string()).collect()
}

fn pick(stage: &Stage, text: &str) {
    let at = menu(stage).iter().position(|l| l == text).unwrap_or_else(|| panic!("{text} is not in {:?}", menu(stage)));
    stage.win.global::<Over>().invoke_pick(at as i32);
    stage.settle(30);
}

fn go(stage: &Stage, page: Page) {
    with(|app| app.go(page as i32));
    stage.settle(150);
    sent();
}

#[test]
fn every_press_sends_what_it_should() {
    let Some(stage) = Stage::open(7392, 0) else { return };
    with(|app| app.unplug());
    stage.settle(100);
    sent();
    playing(&stage);
    lists(&stage);
    menus_and_dialogs(&stage);
    keys(&stage);
    settings(&stage);
    lyrics_and_sound(&stage);
    notices(&stage);
}

fn playing(stage: &Stage) {
    go(stage, Page::Home);
    stage.press("Pause", PointerEventButton::Left);
    assert_eq!(only("the play button")["type"], "toggle");
    stage.press("Next track", PointerEventButton::Left);
    assert_eq!(only("next")["type"], "next");
    stage.win.global::<Player>().invoke_seek_to(0.5);
    assert_eq!(only("seeking"), json!({ "type": "seek", "positionMs": 93_500 }));
    stage.win.global::<Volume>().invoke_set(0.25);
    assert_eq!(only("the volume"), json!({ "type": "volume", "value": 0.25 }));
    stage.win.global::<Bridge>().invoke_send_number("speed".into(), "value".into(), 1.25);
    assert_eq!(only("the speed"), json!({ "type": "speed", "value": 1.25 }));
}

fn lists(stage: &Stage) {
    // A card on Home plays with its shelf after it.
    stage.press("Glass Weather", PointerEventButton::Left);
    let play = only("a card");
    assert_eq!((&play["type"], &play["track"]["title"], &play["origin"]), (&json!("play"), &json!("Glass Weather"), &json!("home")));
    assert_eq!(play["list"].as_array().unwrap().len(), 12);
    let bridge = stage.win.global::<Bridge>();
    go(stage, Page::Search);
    bridge.invoke_play("found:YOUTUBE_MUSIC".into(), 3);
    let play = only("a song found");
    assert_eq!((&play["origin"], play["list"].as_array().unwrap().len()), (&json!("search"), 8));
    bridge.invoke_play("queue".into(), 4);
    assert_eq!(only("the queue"), json!({ "type": "jump", "index": 4 }));
    bridge.invoke_move("queue".into(), 4, 2);
    assert_eq!(only("the queue's order"), json!({ "type": "moveQueue", "from": 4, "to": 2 }));
    bridge.invoke_move("queue".into(), 0, -1);
    assert!(sent().is_empty(), "nothing goes above the first");
    bridge.invoke_open_list("local:mine".into());
    assert_eq!(only("one of Noctorium's playlists"), json!({ "type": "openLocal", "id": "mine" }));
    assert_eq!(stage.win.global::<Go>().get_page(), Page::Library as i32);

    // One of its own, open: played from a song, put in another order, and a song taken out.
    let mine = with(|app| {
        let mut library = app.state.raw["library"].clone();
        library["openLocal"] = library["local"][0].clone();
        library["open"] = Value::Null;
        app.hear(News::Part("library".into(), library.clone()));
        library
    });
    stage.settle(60);
    let lib = stage.win.global::<Lib>();
    assert_eq!((lib.get_open().as_str(), lib.get_title().as_str(), lib.get_songs().row_count(), lib.get_editable()), ("local", "Mine", 5, true));
    bridge.invoke_play("open".into(), 1);
    assert_eq!(only("a song in it"), json!({ "type": "playLocal", "id": "mine", "startAt": "YOUTUBE_MUSIC:s1" }));
    bridge.invoke_play_open(true);
    assert_eq!(only("shuffle"), json!({ "type": "playLocal", "id": "mine", "shuffle": true }));
    bridge.invoke_move("open".into(), 0, 3);
    assert_eq!(only("its order"), json!({ "type": "movePlaylistTrack", "localId": "mine", "from": 0, "to": 3 }));
    bridge.invoke_song_menu("open".into(), 2, 300.0, 300.0);
    pick(stage, "Take out of this playlist");
    let out = only("taking out");
    assert_eq!((&out["type"], &out["localId"], &out["track"]["title"]), (&json!("removeFromPlaylist"), &json!("mine"), &json!("Glass Weather")));
    stage.win.global::<Go>().invoke_back();
    assert_eq!(only("back out of it")["type"], "closeLocal");
    // A smart one's songs are its own to choose.
    with(|app| {
        let mut library = mine.unwrap();
        library["openLocal"] = library["local"][1].clone();
        app.hear(News::Part("library".into(), library.clone()));
        assert!(app.within().is_none());
        library["openLocal"] = Value::Null;
        app.hear(News::Part("library".into(), library));
    });
    stage.settle(60);
    assert_eq!(lib.get_open(), "");
}

fn menus_and_dialogs(stage: &Stage) {
    let (bridge, over) = (stage.win.global::<Bridge>(), stage.win.global::<Over>());
    go(stage, Page::Home);
    stage.press("Glass Weather", PointerEventButton::Right);
    let lines = menu(stage);
    for wanted in ["Play next", "Add to queue", "Start radio", "Add to playlist", "Go to North Window", "Like", "Pin to Home", "Download", "Copy link", "Open on YouTube Music"] {
        assert!(lines.iter().any(|l| l == wanted), "{wanted} is not in {lines:?}");
    }
    stage.picture("menu-song");
    pick(stage, "Add to playlist");
    assert_eq!(menu(stage), ["New playlist…", "Mine", "Liked songs", "Evening walk", "Loud ones", "For the train"]);
    pick(stage, "New playlist…");
    assert_eq!(over.get_dialog(), "name");
    stage.picture("dialog-name");
    over.invoke_answer(true);
    assert!(sent().is_empty() && over.get_dialog() == "name", "it waits for a name");
    for letter in ["N", "e", "w"] {
        stage.key(letter);
    }
    assert_eq!(over.get_text(), "New", "the caret is in the box");
    stage.key(Key::Return);
    let made = only("a new playlist");
    assert_eq!((&made["type"], &made["title"], &made["track"]["title"]), (&json!("createPlaylist"), &json!("New"), &json!("Glass Weather")));
    assert_eq!(over.get_dialog(), "");

    bridge.invoke_list_menu("local:mine".into(), 200.0, 200.0);
    assert_eq!(menu(stage), ["Play", "Shuffle", "Open", "Pin to the top", "", "Rename…", "Delete…"]);
    pick(stage, "Rename…");
    assert_eq!(over.get_text(), "Mine");
    over.set_text("Ours".into());
    over.invoke_answer(true);
    assert_eq!(only("renaming"), json!({ "type": "renamePlaylist", "localId": "mine", "title": "Ours" }));
    bridge.invoke_list_menu("YOUTUBE_MUSIC:p1".into(), 200.0, 200.0);
    pick(stage, "Delete…");
    assert_eq!(over.get_heading(), "Delete “Evening walk”?");
    stage.key(Key::Escape);
    assert!(sent().is_empty() && over.get_dialog() == "", "Esc deletes nothing");
    bridge.invoke_list_menu("YOUTUBE_MUSIC:p1".into(), 200.0, 200.0);
    pick(stage, "Delete…");
    over.invoke_answer(true);
    assert_eq!(only("deleting"), json!({ "type": "deletePlaylist", "key": "YOUTUBE_MUSIC:p1" }));

    // A smart playlist, from nothing.
    bridge.invoke_dialog("smart".into());
    stage.settle(60);
    let smart = stage.win.global::<Smart>();
    smart.invoke_start_from(0);
    let before = smart.get_rules().row_count();
    smart.invoke_add(100.0, 100.0);
    pick(stage, "By the artist");
    assert_eq!(smart.get_rules().row_count(), before + 1);
    smart.invoke_written(before as i32, "Kestrel".into());
    smart.invoke_match_all(false);
    smart.invoke_limit(3);
    smart.invoke_order(3);
    over.set_text("Kestrel's".into());
    stage.settle(60);
    stage.picture("dialog-smart");
    over.invoke_answer(true);
    let made = only("a smart playlist");
    let rules = &made["rules"];
    assert_eq!((&made["type"], &made["title"]), (&json!("createSmart"), &json!("Kestrel's")));
    assert_eq!((&rules["matchAll"], &rules["limit"], &rules["order"]), (&json!(false), &json!(200), &json!("RANDOM")));
    assert_eq!(rules["rules"].as_array().unwrap().last().unwrap(), &json!({ "kind": "ARTIST", "text": "Kestrel" }));

    bridge.invoke_menu("queue".into(), 10.0, 10.0);
    pick(stage, "Save as a playlist…");
    over.set_text("Tonight".into());
    over.invoke_answer(true);
    assert_eq!(only("saving the queue"), json!({ "type": "saveQueue", "title": "Tonight" }));
    bridge.invoke_menu("sleep".into(), 10.0, 10.0);
    pick(stage, "In 30 minutes");
    assert_eq!(only("the sleep timer"), json!({ "type": "sleep", "minutes": 30 }));
    bridge.invoke_menu("home".into(), 10.0, 10.0);
    pick(stage, "Listen together");
    assert_eq!(stage.win.global::<Go>().get_page(), Page::Together as i32);
    bridge.invoke_delete_all();
    assert!(sent().is_empty() && stage.win.global::<Kept>().get_sure(), "it asks first");
    bridge.invoke_delete_all();
    assert_eq!(only("deleting the downloads")["type"], "deleteAllDownloads");
}

fn keys(stage: &Stage) {
    go(stage, Page::Home);
    let (go_, over) = (stage.win.global::<Go>(), stage.win.global::<Over>());
    stage.key(" ");
    assert_eq!(only("Space")["type"], "toggle");
    stage.key("7");
    assert_eq!(go_.get_page(), Page::Queue as i32);
    stage.key("/");
    assert_eq!(go_.get_page(), Page::Search as i32);
    sent();
    // In the box now: letters are letters.
    stage.key("n");
    let typed = only("a letter in the search box");
    assert_eq!((&typed["type"], typed["query"].as_str().unwrap().contains('n')), (&json!("search"), true));
    // Taken elsewhere in the middle of a word, the keys are the window's again.
    with(|app| app.go(Page::Library as i32));
    stage.settle(60);
    stage.key(" ");
    assert_eq!(only("Space after a box went")["type"], "toggle");
    go_.invoke_back();
    stage.key("/");
    // Out of it, and back where it was.
    stage.key(Key::Escape);
    stage.key(Key::Escape);
    assert_eq!(go_.get_page(), Page::Queue as i32, "{:?}", sent());
    stage.key("?");
    assert_eq!(over.get_dialog(), "keys");
    stage.picture("dialog-keys");
    stage.key(" ");
    assert!(sent().is_empty(), "a dialog's keys are its own");
    stage.key(Key::Escape);
    assert_eq!(over.get_dialog(), "");
    let bridge = stage.win.global::<Bridge>();
    bridge.invoke_pasted("https://music.youtube.com/watch?v=s1".into());
    assert_eq!(only("Ctrl+V"), json!({ "type": "openLink", "text": "https://music.youtube.com/watch?v=s1", "action": "PLAY" }));
    bridge.invoke_pasted("just words".into());
    assert!(sent().is_empty());
}

/// Every setting there is, turned one way or another as its row does, against what the client crate says it sends.
fn settings(stage: &Stage) {
    go(stage, Page::Settings);
    let set = stage.win.global::<Set>();
    let raw = with(|app| app.state.raw["settings"].clone()).unwrap();
    let mut seen = 0;
    for (g, group) in GROUPS.iter().enumerate() {
        set.invoke_group(g as i32);
        stage.settle(120);
        stage.picture(&format!("settings-{}", group.to_lowercase().replace(' ', "-")));
        let rows: Vec<Setting> = set.get_settings().iter().collect();
        let there = SETTINGS.iter().filter(|s| s.group == *group && (s.at.is_empty() || raw.pointer(s.at).is_some()));
        assert_eq!(rows.iter().map(|r| r.title.to_string()).collect::<Vec<_>>(), there.map(|s| s.title.to_string()).collect::<Vec<_>>());
        for row in rows {
            let setting = SETTINGS.iter().find(|s| row.title == s.title).unwrap();
            seen += 1;
            let wanted = match setting.kind {
                Kind::Own(_) => continue,
                Kind::Switch => {
                    set.invoke_switch(row.title.clone(), !row.on);
                    json!(!row.on)
                }
                Kind::Slider(_, _, most, step, _) => {
                    set.invoke_slide(row.title.clone(), most as f32);
                    if step >= 1.0 { json!(most as i64) } else { json!(most) }
                }
                Kind::Clock => {
                    set.invoke_clock(row.title.clone(), "07:30".into());
                    json!(450)
                }
                _ => {
                    let Some(other) = row.choices.iter().position(|c| !c.on) else { continue };
                    set.invoke_choose(row.title.clone(), other as i32);
                    options(setting, &raw)[other].0.clone()
                }
            };
            let mut wanted = change(setting, &raw, wanted);
            wanted["type"] = json!(setting.command);
            assert_eq!(only(setting.title), wanted, "{}", setting.title);
        }
    }
    assert!(seen > 50, "{seen} settings");
    // Those with a shape of their own.
    assert!(SETTINGS.iter().any(|s| matches!(s.kind, Kind::Own(Own::Colours))));
    set.invoke_colour("accent".into(), "#ff0000".into());
    let made = only("a colour");
    assert_eq!((&made["type"], &made["accent"], made.as_object().unwrap().len()), (&json!("customTheme"), &json!("#ff0000"), 7));
    let button = set.get_buttons().row_data(0).unwrap();
    set.invoke_button(0);
    assert_eq!(only("a button of the bar"), json!({ "type": "playerButton", "name": button.name.as_str(), "on": !button.on }));
    set.set_words("lyrics".into());
    set.invoke_searched("lyrics".into());
    stage.settle(60);
    assert!(set.get_settings().row_count() > 1);
    set.set_words("".into());
}

fn lyrics_and_sound(stage: &Stage) {
    go(stage, Page::Home);
    stage.win.global::<Go>().invoke_toggle_panel(1);
    stage.settle(200);
    assert!(sent().is_empty(), "this song's lyrics are here already");
    stage.picture("beside-lyrics");
    // Another song: asked for once.
    with(|app| {
        let mut playback = app.state.raw["playback"].clone();
        playback["track"] = app.state.raw["queue"]["tracks"][5].clone();
        app.hear(News::Part("playback".into(), playback));
    });
    stage.settle(200);
    let asked = only("lyrics");
    assert_eq!((&asked["type"], &asked["track"]["title"]), (&json!("lyrics"), &json!("Copper Sky")));
    stage.win.global::<Go>().invoke_toggle_panel(1);
    go(stage, Page::NowPlaying);
    stage.win.global::<Drawn>().set_sound_shown(true);
    stage.settle(60);
    assert_eq!(only("the visualiser"), json!({ "type": "analysis", "kind": "SPECTRUM" }));
    with(|app| app.hear(News::Sound { bands: (0..10).map(|i| (i as f32 / 3.0).sin().abs()).collect(), peaks: vec![0.8, 0.7], rms: vec![0.5, 0.4] }));
    stage.settle(250);
    stage.picture("visualiser");
    go(stage, Page::Home);
    stage.settle(60);
    with(|app| app.go(Page::NowPlaying as i32));
    stage.win.global::<Drawn>().set_sound_shown(false);
    stage.settle(60);
    assert!(sent().iter().all(|c| c["type"] == "analysis"));
}

fn notices(stage: &Stage) {
    with(|app| app.hear(News::Notice("That did not work".into(), true)));
    with(|app| app.hear(News::Notice("Saved".into(), false)));
    stage.settle(60);
    stage.picture("notices");
    assert_eq!(stage.win.global::<Over>().get_toasts().row_count(), 2);
}
