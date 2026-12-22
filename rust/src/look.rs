//! How the window looks: the theme's colours, the typeface, the text size and the corners as the wire's `settings` part
//! gives them, and egui's own widgets dressed to match.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use noctorium_client::parts::{Colours, Settings};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub page: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub subtext: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub error: Color32,
    pub light: bool,
}

/// `#rrggbb` as a colour, or `fallback` for anything else.
pub fn hex(text: &str, fallback: Color32) -> Color32 {
    let digits = text.trim().trim_start_matches('#');
    match (digits.len(), u32::from_str_radix(digits, 16)) {
        (6, Ok(v)) => Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8),
        _ => fallback,
    }
}

/// `a` moved `share` of the way to `b`.
pub fn mix(a: Color32, b: Color32, share: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * share).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Look {
    /// Noctorium's Night, the default theme, for before the settings come.
    pub fn night() -> Look {
        Look::of(&Colours::default())
    }

    pub fn of(c: &Colours) -> Look {
        let page = hex(&c.background, Color32::from_rgb(0, 0, 0));
        let panel = hex(&c.panel, Color32::from_rgb(0x07, 0x05, 0x0a));
        let card = hex(&c.card, Color32::from_rgb(0x15, 0x10, 0x1c));
        let text = hex(&c.text, Color32::from_rgb(0xf8, 0xf4, 0xff));
        let subtext = hex(&c.subtext, Color32::from_rgb(0xcf, 0xc5, 0xda));
        let accent = hex(&c.accent, Color32::from_rgb(0xb4, 0x7c, 0xff));
        Look {
            page,
            panel,
            card,
            raised: mix(card, text, 0.07),
            line: mix(card, text, 0.12),
            text,
            subtext,
            faint: mix(subtext, page, 0.45),
            accent,
            on_accent: c.on_accent.as_deref().map_or(Color32::WHITE, |o| hex(o, Color32::WHITE)),
            error: Color32::from_rgb(0xff, 0x6b, 0x6b),
            light: c.light,
        }
    }

    /// The accent washed over the page, as Material's primary container.
    pub fn wash(&self, alpha: f32) -> Color32 {
        mix(self.page, self.accent, alpha)
    }

    /// The writing's colour let through by `alpha`, over whatever is under it, as the Kotlin app's `ink`.
    pub fn ink(&self, alpha: f32) -> Color32 {
        self.text.gamma_multiply(alpha)
    }

    /// egui's own widgets in these colours; `moving` is Noctorium's animations switch.
    pub fn apply(&self, ctx: &egui::Context, moving: bool) {
        let mut visuals = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
        visuals.panel_fill = self.page;
        visuals.window_fill = self.card;
        visuals.extreme_bg_color = self.card;
        visuals.faint_bg_color = self.panel;
        visuals.override_text_color = Some(self.text);
        visuals.hyperlink_color = self.accent;
        visuals.selection.bg_fill = self.wash(0.45);
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        visuals.window_stroke = Stroke::new(1.0_f32, self.line);
        visuals.window_corner_radius = radius(12.0);
        visuals.menu_corner_radius = radius(10.0);
        visuals.slider_trailing_fill = true;
        for (w, fill) in [
            (&mut visuals.widgets.noninteractive, self.page),
            (&mut visuals.widgets.inactive, self.line),
            (&mut visuals.widgets.hovered, self.raised),
            (&mut visuals.widgets.active, self.line),
            (&mut visuals.widgets.open, self.raised),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.corner_radius = radius(10.0);
            w.fg_stroke.color = self.text;
        }
        visuals.widgets.inactive.weak_bg_fill = self.card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.line);
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        ctx.set_visuals(visuals);
        ctx.style_mut(|style| {
            style.spacing.button_padding = egui::vec2(14.0, 6.0);
            style.animation_time = if moving { 0.14 } else { 0.0 };
            style.scroll_animation = if moving { egui::style::ScrollAnimation::default() } else { egui::style::ScrollAnimation::none() };
            for (kind, font) in &mut style.text_styles {
                let size = match kind {
                    egui::TextStyle::Small => 11.0,
                    egui::TextStyle::Heading => 21.0,
                    _ => 14.0,
                };
                font.size = size * scale(&TEXT);
            }
        });
    }
}

/// The text size and the roundness chosen in Noctorium, as shares of the ordinary ones.
static TEXT: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static CORNERS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

fn scale(of: &AtomicU32) -> f32 {
    f32::from_bits(of.load(Ordering::Relaxed))
}

pub fn set_scales(settings: &Settings) {
    let desktop = &settings.desktop;
    let text = desktop.text_scale.unwrap_or(1.0) * desktop.font_scale.unwrap_or(1.0);
    TEXT.store(text.clamp(0.5, 2.0).to_bits(), Ordering::Relaxed);
    CORNERS.store(desktop.corner_scale.unwrap_or(1.0).clamp(0.0, 3.0).to_bits(), Ordering::Relaxed);
}

/// A corner of `r` as Noctorium's corner setting has it.
pub fn corner(r: f32) -> f32 {
    r * scale(&CORNERS)
}

pub fn radius(r: f32) -> CornerRadius {
    CornerRadius::same(corner(r).min(255.0) as u8)
}

/// Writing no Latin typeface can draw, each with the system's typeface for it. Loaded only once it is on the screen:
/// they are tens of megabytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scripts {
    pub japanese: bool,
    pub chinese: bool,
    pub korean: bool,
}

impl Scripts {
    pub fn or(self, other: Scripts) -> Scripts {
        Scripts { japanese: self.japanese || other.japanese, chinese: self.chinese || other.chinese, korean: self.korean || other.korean }
    }

    /// The scripts written anywhere in `value`.
    pub fn of(value: &serde_json::Value) -> Scripts {
        match value {
            serde_json::Value::String(text) => Scripts::in_text(text),
            serde_json::Value::Array(list) => list.iter().map(Scripts::of).fold(Scripts::default(), Scripts::or),
            serde_json::Value::Object(map) => map.values().map(Scripts::of).fold(Scripts::default(), Scripts::or),
            _ => Scripts::default(),
        }
    }

    fn in_text(text: &str) -> Scripts {
        let mut found = Scripts::default();
        if !text.is_ascii() {
            for c in text.chars() {
                match c as u32 {
                    0x3040..=0x30ff => found.japanese = true,
                    0x3400..=0x9fff | 0xf900..=0xfaff => found.chinese = true,
                    0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7af => found.korean = true,
                    _ => {}
                }
            }
        }
        found
    }
}

/// The first of `names` this computer has, among its system typefaces.
fn system_font(names: &[&str]) -> Option<FontData> {
    let windows = std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts"));
    let folders = [windows, Some("/System/Library/Fonts".into()), Some("/usr/share/fonts".into())];
    folders.iter().flatten().flat_map(|f| names.iter().map(move |n| f.join(n))).find_map(|path| std::fs::read(path).ok()).map(FontData::from_owned)
}

/// A typeface of Noctorium's, as it sent it: the ordinary weight and the bold.
pub type Typeface = (Vec<u8>, Option<Vec<u8>>);

/// The typeface chosen in Noctorium, or for its Default the system's own as the Kotlin desktop has it (Segoe UI on
/// Windows, Inter elsewhere); after it egui's own for symbols, and the scripts on the screen.
pub fn fonts(ctx: &egui::Context, chosen: Option<&Typeface>, scripts: Scripts) {
    let mut fonts = FontDefinitions::default();
    let inter = |bold: bool| {
        FontData::from_static(if bold { include_bytes!("../assets/fonts/inter_bold.ttf") } else { include_bytes!("../assets/fonts/inter_regular.ttf") })
    };
    let (regular, semibold, bold) = match chosen {
        Some((regular, bold)) => {
            let bold = FontData::from_owned(bold.clone().unwrap_or_else(|| regular.clone()));
            (FontData::from_owned(regular.clone()), bold.clone(), bold)
        }
        None => match (system_font(&["segoeui.ttf"]), system_font(&["seguisb.ttf"]), system_font(&["segoeuib.ttf"])) {
            (Some(regular), Some(semibold), Some(bold)) => (regular, semibold, bold),
            _ => (inter(false), inter(true), inter(true)),
        },
    };
    let mut after = vec!["inter".to_string()];
    fonts.font_data.insert("inter".into(), inter(false).into());
    for (wanted, name, files) in [
        (scripts.japanese, "japanese", &["YuGothM.ttc", "YuGothR.ttc", "msgothic.ttc", "ヒラギノ角ゴシック W3.ttc", "opentype/noto/NotoSansCJK-Regular.ttc", "noto-cjk/NotoSansCJK-Regular.ttc"][..]),
        (scripts.chinese, "chinese", &["msyh.ttc", "simsun.ttc", "PingFang.ttc", "Hiragino Sans GB.ttc", "opentype/noto/NotoSansCJK-Regular.ttc", "noto-cjk/NotoSansCJK-Regular.ttc"][..]),
        (scripts.korean, "korean", &["malgun.ttf", "AppleSDGothicNeo.ttc", "opentype/noto/NotoSansCJK-Regular.ttc", "noto-cjk/NotoSansCJK-Regular.ttc"][..]),
    ] {
        if let Some(data) = wanted.then(|| system_font(files)).flatten() {
            fonts.font_data.insert(name.into(), data.into());
            after.push(name.to_string());
        }
    }
    after.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    for (family, name, data) in [
        (FontFamily::Proportional, "regular", regular),
        (FontFamily::Name("semibold".into()), "semibold", semibold),
        (FontFamily::Name("bold".into()), "bold", bold),
    ] {
        fonts.font_data.insert(name.into(), data.into());
        fonts.families.insert(family, std::iter::once(name.to_string()).chain(after.iter().cloned()).collect());
    }
    ctx.set_fonts(fonts);
}

pub fn regular(size: f32) -> egui::FontId {
    egui::FontId::proportional(size * scale(&TEXT))
}

pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size * scale(&TEXT), FontFamily::Name("semibold".into()))
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size * scale(&TEXT), FontFamily::Name("bold".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_found_wherever_it_is_written() {
        let part = serde_json::json!({ "tracks": [{ "title": "Night" }, { "title": "夜に駆ける" }], "name": "사랑" });
        assert_eq!(Scripts::of(&part), Scripts { japanese: true, chinese: true, korean: true });
        assert_eq!(Scripts::of(&serde_json::json!(["Björk", "Кино"])), Scripts::default());
    }
}
