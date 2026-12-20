//! How the window looks: the theme's colours as the wire's `settings` part gives them (`colours`, the cover's accent
//! included), Inter for the writing, and egui's own widgets dressed to match.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use noctorium_client::parts::Colours;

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

    /// egui's own widgets in these colours.
    pub fn apply(&self, ctx: &egui::Context) {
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
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.menu_corner_radius = CornerRadius::same(10);
        for (w, fill) in [
            (&mut visuals.widgets.noninteractive, self.page),
            (&mut visuals.widgets.inactive, self.card),
            (&mut visuals.widgets.hovered, self.raised),
            (&mut visuals.widgets.active, self.line),
            (&mut visuals.widgets.open, self.raised),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.corner_radius = CornerRadius::same(10);
            w.fg_stroke.color = self.text;
        }
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.line);
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        ctx.set_visuals(visuals);
        ctx.style_mut(|style| style.spacing.button_padding = egui::vec2(14.0, 6.0));
    }
}

/// Inter, as the Kotlin desktop's default text, with egui's own fonts after it for the symbols.
pub fn fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), FontData::from_static(include_bytes!("../assets/fonts/inter_regular.ttf")).into());
    fonts.font_data.insert("inter-bold".into(), FontData::from_static(include_bytes!("../assets/fonts/inter_bold.ttf")).into());
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "inter".into());
    }
    let mut bold = vec!["inter-bold".to_string()];
    bold.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default().into_iter().skip(1));
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);
}

pub fn regular(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}
