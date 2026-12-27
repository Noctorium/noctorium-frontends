//! A picture of every page, bar and layout, on a made-up library: for looking at, and to see that none fails to draw.
//!
//!     NOCTORIUM_FIXTURES=<Noctorium-Base>/web/fixtures NOCTORIUM_PICTURES=<folder> cargo test --test pictures

mod stage;

use noctorium_client::desktop::{bars, Page, LAYOUTS};
use noctorium_client::News;
use noctorium_slint::app::with;
use noctorium_slint::Go;
use serde_json::json;
use slint::ComponentHandle;
use stage::Stage;

/// Changes a setting as Noctorium would tell of it.
fn set(at: &str, value: serde_json::Value) {
    with(|app| {
        let mut settings = app.state.raw["settings"].clone();
        *settings.pointer_mut(at).unwrap_or_else(|| panic!("no {at}")) = value;
        app.hear(News::Part("settings".into(), settings));
    });
}

#[test]
fn everything_draws() {
    let Some(stage) = Stage::open(7391, 0) else { return };
    let only = std::env::var("NOCTORIUM_ONLY").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| name.starts_with(o));
    for page in Page::ALL {
        let name = format!("page-{}", page.label().to_lowercase().replace(' ', "-"));
        if wanted(&name) {
            with(|app| app.go(page as i32));
            stage.settle(500);
            stage.picture(&name);
        }
    }
    with(|app| app.go(Page::Home as i32));
    for (style, _) in bars::STYLES {
        let name = format!("bar-{}", style.to_lowercase());
        if wanted(&name) {
            set("/playerBarStyle", json!(style));
            stage.settle(120);
            stage.picture(&name);
        }
    }
    set("/playerBarStyle", json!("INLINE"));
    with(|app| app.go(Page::NowPlaying as i32));
    for (layout, _) in LAYOUTS {
        let name = format!("now-{}", layout.to_lowercase().replace('_', "-"));
        if wanted(&name) {
            set("/desktop/nowPlayingLayout", json!(layout));
            stage.settle(700);
            stage.picture(&name);
        }
    }
    if wanted("small") {
        stage.size(860, 560);
        for page in [Page::Home, Page::Library, Page::NowPlaying, Page::Settings] {
            with(|app| app.go(page as i32));
            stage.settle(300);
            stage.picture(&format!("small-{}", page.label().to_lowercase().replace(' ', "-")));
        }
        stage.size(1240, 800);
    }
    if wanted("mini") {
        stage.win.global::<Go>().invoke_want_mini(true);
        stage.size_of(1, 400, 140);
        stage.settle(400);
        stage.picture_of(1, "mini");
    }
}
