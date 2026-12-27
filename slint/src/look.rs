//! The theme's colours as the wire's `settings` part gives them, for what is drawn in Rust and for the screens' `Look`.

use noctorium_client::parts::{Colours, Settings};
use slint::Color;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub page: Color,
    pub panel: Color,
    pub card: Color,
    pub raised: Color,
    pub line: Color,
    pub text: Color,
    pub subtext: Color,
    pub faint: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub error: Color,
    pub light: bool,
}

pub const fn rgb(v: u32) -> Color {
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// `#rrggbb` as a colour, or `fallback` for anything else.
pub fn hex(text: &str, fallback: Color) -> Color {
    let digits = text.trim().trim_start_matches('#');
    match (digits.len(), u32::from_str_radix(digits, 16)) {
        (6, Ok(v)) => rgb(v),
        _ => fallback,
    }
}

/// A colour as `#rrggbb`.
pub fn written(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
}

/// `a` moved `share` of the way to `b`.
pub fn mix(a: Color, b: Color, share: f32) -> Color {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * share).round() as u8;
    Color::from_rgb_u8(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()))
}

/// `c` let through by `share` of what it was.
pub fn faded(c: Color, share: f32) -> Color {
    Color::from_argb_u8((c.alpha() as f32 * share.clamp(0.0, 1.0)).round() as u8, c.red(), c.green(), c.blue())
}

impl Look {
    pub fn of(c: &Colours) -> Look {
        let page = hex(&c.background, rgb(0));
        let card = hex(&c.card, rgb(0x15101c));
        let text = hex(&c.text, rgb(0xf8f4ff));
        let subtext = hex(&c.subtext, rgb(0xcfc5da));
        Look {
            page,
            panel: hex(&c.panel, rgb(0x07050a)),
            card,
            raised: mix(card, text, 0.07),
            line: mix(card, text, 0.12),
            text,
            subtext,
            faint: mix(subtext, page, 0.45),
            accent: hex(&c.accent, rgb(0xb47cff)),
            on_accent: c.on_accent.as_deref().map_or(rgb(0xffffff), |o| hex(o, rgb(0xffffff))),
            error: rgb(0xff6b6b),
            light: c.light,
        }
    }

    /// The accent washed over the page, as Material's primary container.
    pub fn wash(&self, alpha: f32) -> Color {
        mix(self.page, self.accent, alpha)
    }

    /// The writing's colour let through by `alpha`, over whatever is under it.
    pub fn ink(&self, alpha: f32) -> Color {
        faded(self.text, alpha)
    }

    /// The pop-out's own look in a volume style's colours: what it lies on, what is written on it and what is lit.
    pub fn volume(&self, style: &str) -> Look {
        let set = |face, edge, text, quiet, lit: Option<u32>, track| Look {
            page: rgb(face),
            card: rgb(track),
            panel: rgb(face),
            line: rgb(edge),
            text: rgb(text),
            subtext: rgb(quiet),
            accent: lit.map_or(self.accent, rgb),
            raised: rgb(track),
            ..*self
        };
        match style {
            "NEON" => set(0x050507, 0x1c1a24, 0xf6f4ff, 0xa9a4b8, None, 0x1c1a24),
            "RETRO" => set(0xc0c0c0, 0x808080, 0x000000, 0x3a3a3a, Some(0x000080), 0xffffff),
            "STUDIO" => set(0x2a2d31, 0x4a4f55, 0xf1f3f5, 0xb5bbc2, Some(0x4ade80), 0x15171a),
            "PAPER" => set(0xf7f3ea, 0xd8cfbc, 0x2b2620, 0x6b6156, Some(0x8a4b2a), 0xe3dac7),
            "TERMINAL" => set(0x020602, 0x1b5e20, 0xb9f6ca, 0x69c77d, Some(0x00e676), 0x0b2a12),
            // Glass and the cover's colours lie on the card itself: the theme's accent already follows the cover.
            _ => Look { page: self.card, ..*self },
        }
    }
}

/// What a level is lit in: a studio fader goes from green to amber to red.
pub fn lit(volume: &Look, style: &str, level: f32) -> Color {
    match style {
        "STUDIO" if level > 0.9 => rgb(0xff5252),
        "STUDIO" if level > 0.7 => rgb(0xffc53d),
        _ => volume.accent,
    }
}

/// The text size and the roundness chosen in Noctorium, as shares of the ordinary ones.
pub fn scales(settings: &Settings) -> (f32, f32) {
    let desktop = &settings.desktop;
    let text = desktop.text_scale.unwrap_or(1.0) * desktop.font_scale.unwrap_or(1.0);
    (text.clamp(0.5, 2.0), desktop.corner_scale.unwrap_or(1.0).clamp(0.0, 3.0))
}

thread_local! {
    static NOW: Cell<Option<Look>> = const { Cell::new(None) };
}

/// The colours in force, for what the screens ask to be drawn.
pub fn now() -> Look {
    NOW.get().unwrap_or_else(|| Look::of(&Colours::default()))
}

pub fn set(look: Look) {
    NOW.set(Some(look));
}
