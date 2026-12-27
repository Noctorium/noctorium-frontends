//! The window against a running Noctorium, drawn without a screen: off unless asked for. What a listener does, checked
//! through what Noctorium says back. It mutes Noctorium first, and takes away what it makes.
//!
//!     NOCTORIUM_ADDRESS=http://127.0.0.1:7320/?key=… NOCTORIUM_PICTURES=<folder> cargo test --test live -- --ignored --nocapture

mod stage;

use noctorium_client::desktop::Page;
use noctorium_client::State;
use noctorium_slint::app::with;
use noctorium_slint::{Bridge, Go, Kept, Over, Player};
use slint::platform::{Key, PointerEventButton};
use slint::{ComponentHandle, Model};
use stage::Stage;
use std::time::{Duration, Instant};

fn state<T>(read: impl FnOnce(&State) -> T) -> T {
    with(|app| read(&app.state)).unwrap()
}

fn wait(stage: &Stage, what: &str, done: impl Fn(&State) -> bool) {
    let since = Instant::now();
    while !state(&done) {
        assert!(since.elapsed() < Duration::from_secs(45), "waited too long for {what}");
        stage.settle(80);
    }
    stage.settle(150);
}

fn pick(stage: &Stage, text: &str) {
    let over = stage.win.global::<Over>();
    let at = over.get_menu().iter().position(|l| l.text == text).unwrap_or_else(|| panic!("{text} is not in the menu"));
    over.invoke_pick(at as i32);
    stage.settle(60);
}

const NAME: &str = "Noctorium Slint check";

#[test]
#[ignore]
fn an_evening_with_noctorium() {
    let stage = Stage::on(noctorium_client::address(std::env::var("NOCTORIUM_ADDRESS").ok()).expect("NOCTORIUM_ADDRESS"), None);
    let left = PointerEventButton::Left;
    let (go, over, bridge) = (stage.win.global::<Go>(), stage.win.global::<Over>(), stage.win.global::<Bridge>());
    wait(&stage, "Noctorium", |s| s.connected && !s.settings.colours.background.is_empty());
    if !state(|s| s.playback.muted) {
        stage.key("m");
        wait(&stage, "muted", |s| s.playback.muted);
    }

    // Searched for as it is typed, and the first song found played.
    stage.key("/");
    for letter in "daft punk get lucky".chars() {
        stage.key(slint::SharedString::from(letter));
    }
    wait(&stage, "songs found", |s| !s.search.loading && !s.search.tracks.is_empty());
    stage.settle(1500);
    stage.picture("live-search");
    let list = format!("found:{}", state(|s| s.search.tracks[0].provider.clone()));
    let first = state(|s| s.search.tracks[0].clone());
    bridge.invoke_play(list.as_str().into(), 0);
    wait(&stage, "it playing", |s| s.playback.status == "playing" && s.playback.track.as_ref().is_some_and(|t| t.key == first.key));
    for row in [1, 2] {
        bridge.invoke_song_menu(list.as_str().into(), row, 300.0, 300.0);
        pick(&stage, "Add to queue");
    }
    wait(&stage, "the songs queued", |s| s.queue.tracks.len() >= 3);
    let long = state(|s| s.playback.duration_ms);
    stage.win.global::<Player>().invoke_seek_to(0.5);
    wait(&stage, "the seek", |s| s.position_ms() > long / 3 && s.playback.status == "playing");

    // Its lyrics, from the button for them.
    with(|app| app.go(Page::NowPlaying as i32));
    go.set_panel(1);
    stage.settle(200);
    wait(&stage, "the lyrics", |s| noctorium_client::desktop::lyrics_are_for(s.lyrics.track_key.as_deref(), &first) && !s.lyrics.loading);
    stage.settle(1000);
    stage.picture("live-lyrics");

    // The queue in another order, then kept as a playlist, played, renamed and thrown away.
    let third = state(|s| s.queue.tracks[2].key.clone());
    bridge.invoke_move("queue".into(), 2, 0);
    wait(&stage, "the queue reordered", |s| s.queue.tracks[0].key == third);
    bridge.invoke_menu("queue".into(), 10.0, 10.0);
    pick(&stage, "Save as a playlist…");
    over.set_text(NAME.into());
    over.invoke_answer(true);
    wait(&stage, "the queue kept", |s| s.library.local.iter().any(|l| l.title == NAME && l.tracks.len() >= 3));
    let id = state(|s| s.library.local.iter().find(|l| l.title == NAME).unwrap().id.clone());
    bridge.invoke_open_list(format!("local:{id}").as_str().into());
    wait(&stage, "it open", |s| s.library.open_local.as_ref().is_some_and(|l| l.id == id));
    stage.settle(800);
    stage.picture("live-playlist");
    let top = state(|s| s.library.open_local.as_ref().unwrap().tracks[0].key.clone());
    bridge.invoke_move("open".into(), 0, 2);
    wait(&stage, "its order", |s| s.library.open_local.as_ref().is_some_and(|l| l.tracks[2].key == top));
    stage.key(Key::Escape);
    wait(&stage, "it closed", |s| s.library.open_local.is_none());
    bridge.invoke_list_menu(format!("local:{id}").as_str().into(), 10.0, 10.0);
    pick(&stage, "Delete…");
    over.invoke_answer(true);
    wait(&stage, "it gone", |s| !s.library.local.iter().any(|l| l.id == id));

    // An artist's page, a link, and the pages that ask Noctorium for something.
    let artist = first.artists[0].name.clone();
    bridge.invoke_play(list.as_str().into(), 0);
    bridge.invoke_song_menu(list.as_str().into(), 0, 300.0, 300.0);
    pick(&stage, &format!("Go to {artist}"));
    wait(&stage, "the artist's page", |s| s.library.artist.is_some() && !s.library.open_loading);
    stage.settle(1500);
    stage.picture("live-artist");
    go.invoke_back();
    stage.settle(300);
    with(|app| app.go(Page::Link as i32));
    stage.win.global::<Kept>().set_link("https://music.youtube.com/watch?v=dQw4w9WgXcQ".into());
    bridge.invoke_link("https://music.youtube.com/watch?v=dQw4w9WgXcQ".into(), "PLAY".into());
    wait(&stage, "the link playing", |s| s.playback.status == "playing" && s.playback.track.as_ref().is_some_and(|t| t.key.ends_with("dQw4w9WgXcQ")));
    for page in Page::ALL {
        with(|app| app.go(page as i32));
        stage.settle(1200);
        stage.picture(&format!("live-page-{}", page.label().to_lowercase().replace(' ', "-")));
    }
    with(|app| app.go(Page::Home as i32));
    stage.settle(200);
    stage.press("Pause", left);
    wait(&stage, "paused", |s| s.playback.status == "paused");
}
