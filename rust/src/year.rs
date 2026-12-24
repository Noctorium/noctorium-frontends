//! Your year: the account's stats looked back on, page by page. A port of Base's `account/YearInReview.kt`.

use crate::app::{Page, View};
use crate::look;
use crate::seekbar::gradient;
use crate::widgets::{empty, primary, secondary};
use eframe::egui::{self, vec2, RichText, Sense, Ui};
use noctorium_client::State;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// Fewer plays than this is not a year to look back on.
const MIN_STREAMS: u64 = 20;

/// Whether Home offers the year: through December, as it ends.
pub fn season() -> bool {
    use chrono::Datelike;
    chrono::Local::now().month() == 12
}

/// One page: what it says large, the line under it, and a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    big: String,
    about: String,
    list: Vec<String>,
}

/// Filled in by the thread that asks: none until it has the answer; then the pages, or none with too few plays.
type Found = Arc<Mutex<Option<Option<Vec<Leaf>>>>>;

#[derive(Default)]
pub struct Year {
    page: usize,
    /// None until asked for.
    found: Option<Found>,
}

fn hour_name(hour: u64) -> String {
    match hour {
        0 => "midnight".into(),
        12 => "noon".into(),
        _ => format!("{} {}", (hour + 11) % 12 + 1, if hour < 12 { "am" } else { "pm" }),
    }
}

fn service_name(code: &str) -> String {
    match code {
        "YOUTUBE_MUSIC" | "YOUTUBE_VIDEO" => "YouTube Music".into(),
        "LOCAL" => "Your files".into(),
        code => crate::marks::name(code).to_string(),
    }
}

/// The pages for `stats` over `span`, or none with too few plays.
pub fn leaves(stats: &Value, span: &str) -> Option<Vec<Leaf>> {
    let number = |v: &Value| v.as_f64().unwrap_or(0.0) as u64;
    let list = |name: &str| stats[name].as_array().cloned().unwrap_or_default();
    let streams = number(&stats["streams"]);
    if streams < MIN_STREAMS {
        return None;
    }
    let leaf = |big: String, about: String, list: Vec<String>| Leaf { big, about, list };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mut pages = vec![leaf(format!("{} hours", number(&stats["msPlayed"]) / 3_600_000), format!("{span}: {streams} plays of {} songs.", number(&stats["uniqueTracks"])), vec![])];
    let songs: Vec<String> = list("topTracks").iter().take(5).enumerate().map(|(i, t)| format!("{}. {} — {}", i + 1, text(&t["title"]), text(&t["artist"]))).collect();
    if !songs.is_empty() {
        pages.push(leaf("Your top songs".into(), "Played most".into(), songs));
    }
    let artists: Vec<String> = list("topArtists").iter().take(5).enumerate().map(|(i, a)| format!("{}. {} · {} plays", i + 1, text(&a["artist"]), number(&a["streams"]))).collect();
    if !artists.is_empty() {
        pages.push(leaf("Your top artists".into(), "Heard most".into(), artists));
    }
    let mut services: Vec<(String, u64)> = Vec::new();
    for p in list("byProvider") {
        let (name, plays) = (service_name(p["provider"].as_str().unwrap_or_default()), number(&p["streams"]));
        match services.iter_mut().find(|s| s.0 == name) {
            Some(s) => s.1 += plays,
            None => services.push((name, plays)),
        }
    }
    let total = services.iter().map(|s| s.1).sum::<u64>().max(1);
    if let Some((name, plays)) = services.into_iter().max_by_key(|s| s.1) {
        let about = format!("{}% of your plays were on {name}.", plays * 100 / total);
        pages.push(leaf(name, about, vec![]));
    }
    pages.push(leaf(format!("{} days", number(&stats["streak"]["longest"])), "Your longest streak: days in a row with something playing.".into(), vec![]));
    // The busiest by plays where the reply has them, by minutes otherwise.
    let most = |name: &str, key: &str| {
        let size = |v: &Value| number(if v["streams"].is_number() { &v["streams"] } else { &v["minutes"] });
        list(name).iter().filter(|v| size(v) > 0).max_by_key(|v| size(v)).map(|v| number(&v[key]))
    };
    if let Some(hour) = most("hourly", "hour") {
        const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let day = most("weekdays", "day").and_then(|d| DAYS.get((d as usize).wrapping_sub(1))).map_or(String::new(), |d| format!(", and {d} your busiest day"));
        pages.push(leaf(hour_name(hour), format!("Your busiest hour{day}."), vec![]));
    }
    Some(pages)
}

/// Asks Noctorium for the year, and for the month where the year has too little in it.
fn ask(ctx: &egui::Context, address: String) -> Arc<Mutex<Option<Option<Vec<Leaf>>>>> {
    let found = Arc::new(Mutex::new(None));
    let (put, ctx) = (found.clone(), ctx.clone());
    let zone = chrono::Local::now().offset().local_minus_utc() / 60;
    let _ = std::thread::Builder::new().name("year".into()).spawn(move || {
        let fetch = |range: &str, span: &str| {
            let url = noctorium_client::stats_address(&address, range, zone)?;
            let reply = ehttp::fetch_blocking(&ehttp::Request::get(url)).ok().filter(|r| r.ok)?;
            leaves(&serde_json::from_slice(&reply.bytes).ok()?, span)
        };
        let pages = fetch("365d", "Your year").or_else(|| fetch("30d", "Your month"));
        *put.lock().unwrap_or_else(|e| e.into_inner()) = Some(pages);
        ctx.request_repaint();
    });
    found
}

pub fn show(ui: &mut Ui, view: &mut View, state: &State) {
    let look = view.look;
    crate::widgets::title(ui, &look, "Your year");
    if !state.raw.get("account").is_some_and(|a| a["signedIn"].as_bool().unwrap_or(false)) {
        ui.label(RichText::new("Your year is made from your Noctorium account's stats: every song played on any device signed in to it.").color(look.subtext));
        ui.add_space(14.0);
        if primary(ui, &look, "Sign in in Noctorium").clicked() {
            view.send("showWindow", json!({ "page": "account" }));
        }
        return;
    }
    let address = view.address.clone();
    let found = view.year.found.get_or_insert_with(|| ask(ui.ctx(), address)).lock().unwrap_or_else(|e| e.into_inner()).clone();
    let pages = match found {
        None => {
            ui.spinner();
            ui.label(RichText::new("Looking back…").color(look.subtext));
            return;
        }
        Some(None) => {
            empty(ui, &look, "Not enough plays yet", "Or your stats could not be reached. Play some more and look again.");
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                if secondary(ui, &look, "Look again").clicked() {
                    view.year = Year::default();
                }
            });
            return;
        }
        Some(Some(pages)) => pages,
    };
    let at = view.year.page.min(pages.len() - 1);
    let leaf = &pages[at];
    let width = ui.available_width().min(720.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 380.0), Sense::hover());
    ui.painter().rect_filled(rect, look::corner(22.0), look.wash(0.55));
    gradient(ui.painter(), rect.shrink(look::corner(8.0)), look.wash(0.55), look.wash(0.12), false);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}. {} {}", leaf.big, leaf.about, leaf.list.join(", "))));
    let mut card = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(36.0)));
    card.add_space(if leaf.list.is_empty() { 90.0 } else { 10.0 });
    card.add(egui::Label::new(RichText::new(&leaf.big).font(look::bold(48.0)).color(look.text)).truncate());
    card.label(RichText::new(&leaf.about).font(look::regular(17.0)).color(look.ink(0.8)));
    card.add_space(16.0);
    for item in &leaf.list {
        card.add(egui::Label::new(RichText::new(item).font(look::semibold(15.0)).color(look.text)).truncate());
        card.add_space(4.0);
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        for i in 0..pages.len() {
            let (dot, _) = ui.allocate_exact_size(vec2(if i == at { 20.0 } else { 8.0 }, 8.0), Sense::hover());
            ui.painter().rect_filled(dot, 4.0, if i == at { look.accent } else { look.ink(0.2) });
        }
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if at > 0 && secondary(ui, &look, "Previous").clicked() {
            view.year.page = at - 1;
        }
        if at + 1 < pages.len() {
            if primary(ui, &look, "Next").clicked() {
                view.year.page = at + 1;
            }
        } else {
            // The card to save or share is drawn by Noctorium itself.
            if primary(ui, &look, "Share it from Noctorium").clicked() {
                view.send("showWindow", json!({ "page": "account" }));
            }
            if secondary(ui, &look, "Done").clicked() {
                view.year = Year::default();
                view.page = Page::Home;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_year_is_told_from_the_stats() {
        let stats = json!({
            "streams": 40, "uniqueTracks": 12, "msPlayed": 7_300_000, "streak": { "longest": 4 },
            "topTracks": [{ "title": "Awake", "artist": "Tycho", "streams": 9 }],
            "byProvider": [{ "provider": "YOUTUBE_MUSIC", "streams": 20 }, { "provider": "SOUNDCLOUD", "streams": 15 }, { "provider": "YOUTUBE_VIDEO", "streams": 5 }],
            "hourly": [{ "hour": 9, "minutes": 5 }, { "hour": 21, "minutes": 50 }], "weekdays": [{ "day": 7, "minutes": 3 }],
        });
        let pages = leaves(&stats, "Your year").unwrap();
        assert_eq!(pages[0].big, "2 hours");
        assert_eq!(pages[1].list, ["1. Awake — Tycho"]);
        assert!(pages.iter().any(|p| p.about == "62% of your plays were on YouTube Music."));
        assert_eq!(pages.last().unwrap().about, "Your busiest hour, and Sunday your busiest day.");
        assert_eq!(pages.last().unwrap().big, "9 pm");
        assert_eq!(leaves(&json!({ "streams": 3 }), "Your year"), None);
    }
}
