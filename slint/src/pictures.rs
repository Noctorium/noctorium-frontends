//! The pictures the screens ask for: covers at exactly the size they are drawn, with their corners cut, fetched and made
//! off the drawing thread; the icons and the services' marks as SVG; and Noctorium's own mark.

use crate::look::{self, rgb};
use image::imageops::FilterType;
use image::RgbaImage;
use noctorium_client::desktop::covers::{palette, sized, square};
use noctorium_client::desktop::icon_paths::{self, COUNT};
use noctorium_client::desktop::marks;
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const WORKERS: usize = 6;
/// How much the covers in memory may take before the ones asked for longest ago go.
const COVERS_KEPT: usize = 96 * 1024 * 1024;
/// How long a cover that could not be had is left before it is asked for again.
const RETRY: Duration = Duration::from_secs(30);
/// A cover scrolled past before its turn came is not fetched at all.
const PATIENCE: Duration = Duration::from_millis(700);
/// Files kept as they came, so that one cover at three sizes is fetched once.
const FILES_KEPT: usize = 24 * 1024 * 1024;

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
/// The address, the size, and how round the corners are.
type Key = (String, u32, u32, u32);

enum Cover {
    Waiting,
    Ready(Pixels),
    Failed(Instant),
}

struct Entry {
    cover: Cover,
    seen: Instant,
}

#[derive(Default)]
struct Inner {
    covers: HashMap<Key, Entry>,
    /// The two colours a cover is known by, by its address.
    colours: HashMap<String, Option<(Color, Color)>>,
    jobs: Vec<Key>,
    files: Vec<(String, Arc<Vec<u8>>)>,
    /// The screens are about to be told.
    telling: bool,
}

#[derive(Default)]
struct Covers {
    inner: Mutex<Inner>,
    work: Condvar,
}

impl Covers {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Told on the drawing thread that covers have come, once for however many came together.
static ARRIVED: OnceLock<fn()> = OnceLock::new();

pub fn when_covers_come(tell: fn()) {
    let _ = ARRIVED.set(tell);
}

fn covers() -> &'static Covers {
    static COVERS: OnceLock<Covers> = OnceLock::new();
    static STARTED: OnceLock<()> = OnceLock::new();
    let covers = COVERS.get_or_init(Covers::default);
    STARTED.get_or_init(|| {
        for n in 0..WORKERS {
            let _ = std::thread::Builder::new().name(format!("cover-{n}")).spawn(move || work(covers));
        }
    });
    covers
}

fn work(covers: &'static Covers) {
    loop {
        let mut inner = covers.lock();
        // The newest first: what is on the screen now rather than what was scrolled past.
        let Some(key) = inner.jobs.pop() else {
            drop(covers.work.wait(inner));
            continue;
        };
        if inner.covers.get(&key).is_none_or(|e| e.seen.elapsed() > PATIENCE) {
            // Forgotten, and the screens told: one still showing it asks for it again.
            inner.covers.remove(&key);
        } else {
            drop(inner);
            let made = make(covers, &key);
            inner = covers.lock();
            let cover = match made {
                Some((pixels, colours)) => {
                    inner.colours.insert(key.0.clone(), colours);
                    Cover::Ready(pixels)
                }
                None => Cover::Failed(Instant::now()),
            };
            if let Some(entry) = inner.covers.get_mut(&key) {
                entry.cover = cover;
            }
            sweep(&mut inner);
        }
        if !std::mem::replace(&mut inner.telling, true) {
            drop(inner);
            let told = slint::invoke_from_event_loop(move || {
                slint::Timer::single_shot(Duration::from_millis(24), move || {
                    covers.lock().telling = false;
                    if let Some(tell) = ARRIVED.get() {
                        tell();
                    }
                });
            });
            if told.is_err() {
                covers.lock().telling = false;
            }
        }
    }
}

/// Lets go of the covers asked for longest ago once they take too much room.
fn sweep(inner: &mut Inner) {
    let size = |e: &Entry| if let Cover::Ready(p) = &e.cover { p.as_slice().len() * 4 } else { 0 };
    let mut held: usize = inner.covers.values().map(size).sum();
    if held <= COVERS_KEPT {
        return;
    }
    let mut oldest: Vec<_> = inner.covers.iter().map(|(k, e)| (e.seen, size(e), k.clone())).filter(|(_, size, _)| *size > 0).collect();
    oldest.sort_by_key(|(seen, ..)| *seen);
    for (_, size, key) in oldest {
        if held <= COVERS_KEPT * 3 / 4 {
            break;
        }
        inner.covers.remove(&key);
        held -= size;
    }
}

type Made = (Pixels, Option<(Color, Color)>);

fn make(covers: &Covers, (url, width, height, round): &Key) -> Option<Made> {
    let bytes = file(covers, &sized(url, (*width).max(*height))).or_else(|| file(covers, url))?;
    let picture = image::load_from_memory(&bytes).ok()?;
    let (x, y, w, h) = square(url, picture.width(), picture.height());
    let picture = picture.crop_imm(x, y, w, h).resize_to_fill(*width, *height, FilterType::CatmullRom).to_rgba8();
    let colour = |[r, g, b]: [u8; 3]| Color::from_rgb_u8(r, g, b);
    let colours = palette(image::imageops::thumbnail(&picture, 48, 48).pixels().map(|p| [p[0], p[1], p[2]])).map(|(a, b)| (colour(a), colour(b)));
    Some((rounded(picture, *round), colours))
}

/// The picture with its corners cut to `round` pixels, their edges smooth.
fn rounded(mut picture: RgbaImage, round: u32) -> Pixels {
    let (w, h) = picture.dimensions();
    let r = (round as f32).min(w.min(h) as f32 / 2.0);
    if r >= 0.5 {
        let reach = r.ceil() as u32;
        let columns = |x: u32| x < reach || x + reach >= w;
        for y in (0..h).filter(|y| *y < reach || *y + reach >= h) {
            for x in (0..w).filter(|x| columns(*x)) {
                // How far this pixel's middle lies past the middle of its corner.
                let past = |at: u32, size: u32| {
                    let at = at as f32 + 0.5;
                    (r - at).max(at - (size as f32 - r)).max(0.0)
                };
                let shown = (r + 0.5 - past(x, w).hypot(past(y, h))).clamp(0.0, 1.0);
                if shown < 1.0 {
                    let pixel = picture.get_pixel_mut(x, y);
                    pixel[3] = (pixel[3] as f32 * shown).round() as u8;
                }
            }
        }
    }
    Pixels::clone_from_slice(picture.as_raw(), w, h)
}

/// A cover's file, from memory if it was fetched a moment ago.
fn file(covers: &Covers, url: &str) -> Option<Arc<Vec<u8>>> {
    if let Some((_, bytes)) = covers.lock().files.iter().find(|(u, _)| u == url) {
        return Some(bytes.clone());
    }
    let answer = ehttp::fetch_blocking(&ehttp::Request::get(url)).ok().filter(|a| a.ok)?;
    let bytes = Arc::new(answer.bytes);
    let mut inner = covers.lock();
    inner.files.push((url.to_string(), bytes.clone()));
    let mut held: usize = inner.files.iter().map(|(_, b)| b.len()).sum();
    while held > FILES_KEPT && inner.files.len() > 1 {
        held -= inner.files.remove(0).1.len();
    }
    Some(bytes)
}

/// The cover at `url`, `width` by `height` pixels with its corners cut: ready, or asked for and drawn from another size
/// until it is.
pub fn cover(url: &str, width: i32, height: i32, round: i32) -> Image {
    if url.is_empty() || width <= 0 || height <= 0 {
        return Image::default();
    }
    pixels(url, (width as u32).min(2048), (height as u32).min(2048), round.max(0) as u32).map(Image::from_rgba8).unwrap_or_default()
}

fn pixels(url: &str, width: u32, height: u32, round: u32) -> Option<Pixels> {
    let covers = covers();
    let mut inner = covers.lock();
    let now = Instant::now();
    let key = (url.to_string(), width, height, round);
    let ask = match inner.covers.get_mut(&key) {
        Some(entry) => {
            entry.seen = now;
            match &entry.cover {
                Cover::Ready(pixels) => return Some(pixels.clone()),
                Cover::Failed(at) if now - *at < RETRY => return None,
                Cover::Failed(_) => {
                    entry.cover = Cover::Waiting;
                    true
                }
                Cover::Waiting => false,
            }
        }
        None => {
            inner.covers.insert(key.clone(), Entry { cover: Cover::Waiting, seen: now });
            true
        }
    };
    if ask {
        inner.jobs.push(key);
        covers.work.notify_one();
    }
    // The same shape at another size meanwhile, so a window being resized does not blink.
    let shape = width as f32 / height as f32;
    let alike = |k: &Key| k.0 == url && (k.1 as f32 / k.2 as f32 - shape).abs() < 0.05 && (k.3 == 0) == (round == 0);
    let ready = inner.covers.iter().filter(|(k, _)| alike(k)).filter_map(|(k, e)| if let Cover::Ready(p) = &e.cover { Some((k.1, p.clone())) } else { None });
    ready.max_by_key(|(width, _)| *width).map(|(_, p)| p)
}

/// The colour a cover is known by and its runner-up, once it has been drawn; none for a cover with nothing vivid in it.
pub fn colours(url: &str) -> Option<(Color, Color)> {
    covers().lock().colours.get(url).copied().flatten()
}

// -------------------------------------------------------------------------------------------------- icons and marks

thread_local! {
    static SET: RefCell<String> = const { RefCell::new(String::new()) };
    static ICONS: RefCell<HashMap<i32, Image>> = RefCell::default();
    static MARKS: RefCell<HashMap<String, Image>> = RefCell::default();
    static LOGOS: RefCell<HashMap<(u32, u32), Image>> = RefCell::default();
}

/// Noctorium's icon set. True when it is another one than before.
pub fn set_icon_set(name: &str) -> bool {
    let changed = SET.with_borrow_mut(|set| std::mem::replace(set, name.to_string()) != name);
    if changed {
        ICONS.take();
    }
    changed
}

/// The set by the wire's name. Standard is Material's filled icons, as Compose's default ones are.
fn set_named(name: &str) -> &'static [&'static str; COUNT] {
    match name {
        "ROUNDED" => &icon_paths::ROUNDED,
        "OUTLINED" => &icon_paths::OUTLINED,
        "SHARP" => &icon_paths::SHARP,
        "TWO_TONE" => &icon_paths::TWO_TONE,
        "LINE" => &icon_paths::LINE,
        _ => &icon_paths::FILLED,
    }
}

fn svg(inside: &str) -> Image {
    let whole = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="#fff">{inside}</svg>"##);
    Image::load_from_svg_data(whole.as_bytes()).unwrap_or_default()
}

pub fn icon(which: i32) -> Image {
    if let Some(image) = ICONS.with_borrow(|icons| icons.get(&which).cloned()) {
        return image;
    }
    let image = SET.with_borrow(|set| svg(set_named(set)[(which.max(0) as usize).min(COUNT - 1)]));
    ICONS.with_borrow_mut(|icons| icons.insert(which, image.clone()));
    image
}

/// A service's mark, for the badge to colour.
pub fn mark(provider: &str) -> Image {
    MARKS.with_borrow_mut(|all| all.entry(provider.to_string()).or_insert_with(|| svg(&format!(r#"<path d="{}"/>"#, marks::path(provider)))).clone())
}

pub fn mark_colour(provider: &str) -> Color {
    // Tidal's mark is black or white, whichever can be read.
    if provider == "TIDAL" {
        return look::now().text;
    }
    look::hex(marks::colour(provider), look::now().text)
}

/// Noctorium's mark at exactly `side` pixels.
pub fn logo(side: i32, round: i32) -> Image {
    let (side, round) = (side.clamp(1, 512) as u32, round.max(0) as u32);
    LOGOS.with_borrow_mut(|all| {
        let made = || {
            let mark = image::load_from_memory(include_bytes!("../assets/noctorium-mark.png")).map(|p| p.to_rgb32f()).unwrap_or_default();
            // Made small as light adds up, not as numbers do: its thin lines on black would nearly go out otherwise.
            let mut light = mark;
            light.pixels_mut().for_each(|p| p.0 = p.0.map(|c| c.powf(2.2)));
            let small = image::imageops::resize(&light, side, side, FilterType::Triangle);
            let small = RgbaImage::from_fn(side, side, |x, y| {
                let [r, g, b] = small.get_pixel(x, y).0.map(|c| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8);
                image::Rgba([r, g, b, 255])
            });
            Image::from_rgba8(rounded(small, round))
        };
        all.entry((side, round)).or_insert_with(made).clone()
    })
}

/// A party's page as a QR code, a pixel to a square.
pub fn qr(text: &str) -> Image {
    let Ok(code) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else {
        return Image::default();
    };
    let side = code.size();
    let mut pixels = Pixels::new(side as u32, side as u32);
    for (i, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let dark = code.get_module(i as i32 % side, i as i32 / side);
        let c = if dark { rgb(0) } else { rgb(0xffffff) };
        *pixel = Rgba8Pixel::new(c.red(), c.green(), c.blue(), 255);
    }
    Image::from_rgba8(pixels)
}

// ------------------------------------------------------------------------------------------------------- cover flow

/// A cover turned about its upright middle, with its reflection under it: `off` twentieths of a place from the middle.
pub fn leaning(url: &str, side: i32, off: i32) -> Image {
    let side = side.clamp(16, 940) as u32;
    let Some(cover) = pixels(url, side, side, 0) else {
        return Image::default();
    };
    Image::from_rgba8(lean(&cover, side, off as f32 / 20.0))
}

fn lean(cover: &Pixels, side: u32, off: f32) -> Pixels {
    let away = off.abs();
    let turned = off.clamp(-1.0, 1.0);
    let beyond = (away - 1.0).max(0.0);
    let scale = 1.0 - 0.14 * turned.abs() - 0.05 * beyond;
    let shade = 1.0 - (0.2 * turned.abs() + 0.13 * beyond).min(0.75);
    // A place to the right leans its left edge away, and the other way about.
    let (sin, cos) = (62.0 * turned).to_radians().sin_cos();
    let (s, tall) = (side as f32, (side as f32 * 1.34).round() as u32);
    let half = s / 2.0 * scale;
    let across = cos.max(0.2);
    let source = cover.as_slice();
    let (cw, ch) = (cover.width(), cover.height());
    let sample = |u: f32, v: f32| {
        // Between the four pixels round it, or a turned cover crawls with steps.
        let (x, y) = ((u * cw as f32 - 0.5).clamp(0.0, cw as f32 - 1.0), (v * ch as f32 - 0.5).clamp(0.0, ch as f32 - 1.0));
        let (x0, y0) = (x as u32, y as u32);
        let (x1, y1) = ((x0 + 1).min(cw - 1), (y0 + 1).min(ch - 1));
        let (fx, fy) = (x.fract(), y.fract());
        let at = |x: u32, y: u32| source[(y * cw + x) as usize];
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        let blend = |a: u8, b: u8, c: u8, d: u8| (a as f32 * (1.0 - fx) + b as f32 * fx) * (1.0 - fy) + (c as f32 * (1.0 - fx) + d as f32 * fx) * fy;
        [blend(a.r, b.r, c.r, d.r) * shade, blend(a.g, b.g, c.g, d.g) * shade, blend(a.b, b.b, c.b, d.b) * shade]
    };
    let mut out = Pixels::new(side, tall);
    let pixels = out.make_mut_slice();
    let middle = s / 2.0;
    for x in 0..side {
        // Where on the cover this column looks, through a pinhole: nearer edges are wider and taller.
        let screen = (x as f32 + 0.5 - middle) / (half * across);
        if screen.abs() > 1.0 {
            continue;
        }
        let depth = 0.16 * sin;
        let high = half * (1.0 + depth * screen);
        let edge = ((1.0 - screen.abs()) * half * across).min(1.0);
        let u = (screen + 1.0) / 2.0;
        let foot = middle + high;
        let gap = 0.015 * s;
        for y in 0..tall {
            let at = y as f32 + 0.5;
            let (v, alpha) = if at < foot {
                let v = (at - (middle - high)) / (2.0 * high);
                (v, if v < 0.0 { 0.0 } else { ((at - (middle - high)).min(foot - at) + 0.5).clamp(0.0, 1.0) })
            } else {
                // Its reflection, fading as it goes down.
                let down = (at - foot - gap) / (0.6 * high);
                (1.0 - 0.3 * down, if (0.0..1.0).contains(&down) { 0.36 * (1.0 - down) } else { 0.0 })
            };
            if alpha > 0.0 {
                let [r, g, b] = sample(u, v);
                pixels[(y * side + x) as usize] = Rgba8Pixel::new(r as u8, g as u8, b as u8, (alpha * edge * 255.0) as u8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_cut_and_the_rest_is_left() {
        let made = rounded(RgbaImage::from_pixel(40, 40, image::Rgba([9, 8, 7, 255])), 10);
        let at = |x: usize, y: usize| made.as_slice()[y * 40 + x].a;
        assert_eq!((at(0, 0), at(39, 39), at(20, 0), at(20, 20)), (0, 0, 255, 255));
        assert!(rounded(RgbaImage::from_pixel(8, 8, image::Rgba([1, 1, 1, 255])), 0).as_slice().iter().all(|p| p.a == 255));
    }

    #[test]
    fn a_leaning_cover_is_narrower_and_the_middle_one_is_whole() {
        let cover = Pixels::clone_from_slice(&[200u8; 64 * 64 * 4], 64, 64);
        let wide = |off: f32| lean(&cover, 64, off).as_slice()[32 * 64..33 * 64].iter().filter(|p| p.a > 0).count();
        assert_eq!(wide(0.0), 64);
        assert!(wide(1.0) < 40 && wide(-1.0) == wide(1.0));
    }

    #[test]
    fn the_screens_know_every_icon_by_its_place() {
        let listed = include_str!("../../client/src/desktop/icon_paths.rs").split("pub enum Icon {").nth(1).unwrap().split('}').next().unwrap();
        let wanted: Vec<String> = listed.split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| n.to_lowercase()).collect();
        let here: Vec<(String, usize)> = include_str!("../ui/icons.slint")
            .lines()
            .filter_map(|l| l.trim().strip_prefix("out property <int> ")?.trim_end_matches(';').split_once(": "))
            .map(|(name, at)| (name.replace('-', ""), at.parse().unwrap()))
            .collect();
        assert_eq!(here, wanted.into_iter().enumerate().map(|(at, name)| (name, at)).collect::<Vec<_>>());
    }
}
