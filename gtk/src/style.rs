//! The window's look from Noctorium's theme (the `settings` part's `colours`), so it follows the app's theme.

use noctorium_client::parts::Colours;

/// A colour from the wire, or `fallback` when it is not a plain `#rrggbb` (GTK's CSS would refuse anything else).
fn colour<'a>(given: &'a str, fallback: &'a str) -> &'a str {
    let plain = given.len() == 7 && given.starts_with('#') && given[1..].chars().all(|c| c.is_ascii_hexdigit());
    if plain { given } else { fallback }
}

/// The stylesheet for `colours`: Noctorium Night's until the settings part has come.
pub fn css(colours: &Colours) -> String {
    let bg = colour(&colours.background, "#000000");
    let panel = colour(&colours.panel, "#07050a");
    let card = colour(&colours.card, "#15101c");
    let text = colour(&colours.text, "#f8f4ff");
    let sub = colour(&colours.subtext, "#cfc5da");
    let accent = colour(&colours.accent, "#b47cff");
    let on_accent = colour(colours.on_accent.as_deref().unwrap_or(""), "#ffffff");
    format!(
        r#"
window, .app {{ background: {bg}; color: {text}; }}
label {{ color: inherit; }}
.sidebar {{ background: {panel}; padding: 16px 10px; }}
.brand {{ font-size: 18px; font-weight: 800; margin: 0 8px 14px 8px; }}
.nav, .round, .chip, .card, .row, .liked, .plain {{ background-image: none; box-shadow: none; border: none; }}
.nav {{ border-radius: 10px; padding: 7px 12px; background: transparent; color: {sub}; }}
.nav:hover {{ background: alpha({text}, 0.06); }}
.nav.on {{ background: alpha({accent}, 0.18); color: {text}; }}
.group {{ color: {sub}; font-size: 11px; font-weight: 700; margin: 16px 12px 4px 12px; }}
.page {{ padding: 26px 30px; }}
.title-1 {{ font-size: 32px; font-weight: 800; }}
.title-2 {{ font-size: 20px; font-weight: 700; margin-top: 18px; }}
.subtle {{ color: {sub}; font-size: 12px; }}
.card {{ background: transparent; border-radius: 14px; padding: 8px; color: {text}; }}
.card:hover, .row:hover {{ background: alpha({text}, 0.06); }}
.row {{ background: alpha({card}, 0.7); border-radius: 13px; padding: 8px 10px; color: {text}; }}
.row.on {{ background: alpha({accent}, 0.18); }}
.cover {{ border-radius: 9px; background: {card}; }}
.cover.round-cover {{ border-radius: 999px; }}
.chip {{ border-radius: 999px; padding: 5px 14px; background: {card}; color: {text}; }}
.chip.on, .accent {{ background: {accent}; color: {on_accent}; }}
.liked {{ background-image: linear-gradient(120deg, {accent}, mix({accent}, {card}, 0.55)); color: {on_accent}; border-radius: 18px; padding: 16px 20px; }}
.liked label {{ color: {on_accent}; }}
.bar {{ background: {bg}; border-top: 1px solid alpha({accent}, 0.25); padding: 8px 14px; }}
.round {{ border-radius: 999px; min-width: 34px; min-height: 34px; padding: 0; background: transparent; color: {text}; }}
.round:hover {{ background: alpha({text}, 0.08); }}
.round.on {{ color: {accent}; }}
.round.big {{ background: {accent}; color: {on_accent}; min-width: 40px; min-height: 40px; }}
.button {{ background-image: none; background: {card}; color: {text}; border: none; box-shadow: none; border-radius: 10px; padding: 6px 14px; }}
.button.accent {{ background: {accent}; color: {on_accent}; }}
.accented > button {{ background-image: none; background: {accent}; color: {on_accent}; border: none; box-shadow: none; border-radius: 10px; padding: 6px 14px; }}
entry {{ background: {card}; color: {text}; border-radius: 16px; padding: 8px 14px; border: 1px solid alpha({text}, 0.08); box-shadow: none; }}
scale trough {{ background: alpha({text}, 0.15); min-height: 4px; }}
scale highlight {{ background: {accent}; border-color: {accent}; }}
switch {{ background: alpha({text}, 0.15); border: none; }}
switch:checked {{ background: {accent}; }}
switch slider {{ background: {text}; }}
scale slider {{ background: {text}; min-width: 12px; min-height: 12px; box-shadow: none; border: none; }}
.lyric {{ font-size: 20px; font-weight: 700; color: alpha({text}, 0.45); }}
.lyric.now {{ color: {text}; }}
.notice {{ background: {card}; border-radius: 11px; padding: 8px 12px; }}
scrolledwindow, viewport {{ background: transparent; }}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_colours_are_used_and_odd_ones_fall_back() {
        let colours = Colours { background: "#102030".into(), accent: "red; }".into(), ..Colours::default() };
        let css = css(&colours);
        assert!(css.contains("background: #102030"));
        assert!(css.contains("#b47cff"), "a colour that is not #rrggbb falls back");
        assert!(!css.contains("red; }"));
    }
}
