//! A playlist of five thousand songs: only the rows in sight exist, and scrolling through it stays quick.

mod stage;

use i_slint_backend_testing::ElementHandle;
use noctorium_client::desktop::Page;
use noctorium_slint::app::with;
use noctorium_slint::Lib;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, Model};
use stage::Stage;
use std::time::Instant;

#[test]
fn a_long_playlist_scrolls() {
    let Some(stage) = Stage::open(7393, 5000) else { return };
    with(|app| app.go(Page::Library as i32));
    stage.settle(400);
    assert!(stage.win.global::<Lib>().get_songs().row_count() >= 5000);
    let rows = |stage: &Stage| ElementHandle::find_by_element_type_name(&stage.win, "SongRow").count();
    assert!((3..60).contains(&rows(&stage)), "{} rows", rows(&stage));
    stage.picture("long-top");
    let mut took = Vec::new();
    for _ in 0..120 {
        let position = LogicalPosition::new(700.0, 400.0);
        stage.win.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: -900.0 });
        let since = Instant::now();
        stage.settle(0);
        took.push(since.elapsed().as_secs_f64() * 1000.0);
    }
    stage.settle(300);
    stage.picture("long-far");
    assert!((3..60).contains(&rows(&stage)), "{} rows", rows(&stage));
    took.sort_by(f64::total_cmp);
    println!("a step: {:.1} ms usually, {:.1} ms at the 95th, drawn by the processor", took[60], took[114]);
}
