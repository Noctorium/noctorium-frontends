//! The controls' icons, in the set the wire's settings name (`iconSet`): the same Material shapes the Kotlin desktop
//! draws, or thin lines for Line. Drawn from their outlines at the very size they are shown at, so they are sharp.

pub use noctorium_client::desktop::icon_paths::Icon;
use eframe::egui::{self, load::Bytes, load::SizeHint, load::TexturePoll, pos2, Color32, Rect, TextureOptions, Vec2};
use noctorium_client::desktop::icon_paths::{self as paths, COUNT};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// The sets, by the wire's names. Standard is Material's filled icons, as Compose's default ones are.
const SETS: [(&str, &[&str; COUNT]); 7] = [
    ("STANDARD", &paths::FILLED),
    ("ROUNDED", &paths::ROUNDED),
    ("OUTLINED", &paths::OUTLINED),
    ("SHARP", &paths::SHARP),
    ("FILLED", &paths::FILLED),
    ("TWO_TONE", &paths::TWO_TONE),
    ("LINE", &paths::LINE),
];

static SET: AtomicU8 = AtomicU8::new(0);

/// The set in force, by the wire's name for it; set each frame from the settings.
pub fn set_icon_set(name: &str) {
    let index = SETS.iter().position(|(n, _)| *n == name).unwrap_or(0) as u8;
    SET.store(index, Ordering::Relaxed);
}

/// An SVG file and the name egui keeps it by.
pub type File = (String, Vec<u8>);

/// An icon as an SVG file, white so that it can be tinted.
fn file(set: usize, icon: Icon) -> &'static File {
    static FILES: [[OnceLock<File>; COUNT]; SETS.len()] = [const { [const { OnceLock::new() }; COUNT] }; SETS.len()];
    FILES[set][icon as usize].get_or_init(|| {
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="#fff">{}</svg>"##, SETS[set].1[icon as usize]);
        (format!("bytes://icon-{set}-{}.svg", icon as usize), svg.into_bytes())
    })
}

/// An icon filling `rect`, in `colour`, in the set in force.
pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, colour: Color32) {
    paint_svg(painter, rect, file(SET.load(Ordering::Relaxed) as usize % SETS.len(), icon), colour);
}

/// An SVG drawn at exactly the pixels it covers, tinted.
pub fn paint_svg(painter: &egui::Painter, rect: Rect, file: &'static File, tint: Color32) {
    let ctx = painter.ctx();
    let scale = ctx.pixels_per_point();
    let side = (rect.height() * scale).round().max(1.0);
    let hint = SizeHint::Size { width: side as u32, height: side as u32, maintain_aspect_ratio: true };
    let load = || ctx.try_load_texture(&file.0, TextureOptions::LINEAR, hint);
    let loaded = load().or_else(|_| {
        ctx.include_bytes(file.0.as_str(), Bytes::Static(&file.1));
        load()
    });
    if let Ok(TexturePoll::Ready { texture }) = loaded {
        // On whole pixels, or a sharp picture would be drawn between them.
        let at = |v: f32| (v * scale).round() / scale;
        let corner = pos2(at(rect.center().x - side / scale / 2.0), at(rect.center().y - side / scale / 2.0));
        painter.image(texture.id, Rect::from_min_size(corner, Vec2::splat(side / scale)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    }
}
