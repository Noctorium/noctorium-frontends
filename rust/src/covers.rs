//! Covers at exactly the size they are drawn: fetched off the drawing thread, cropped to the shape asked for, averaged
//! down to the very pixels and only then handed to the graphics card, which would skip pixels doing it. A cover nobody
//! has looked at for a while is let go.

use eframe::egui::{self, ColorImage, Color32, Context, Id, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const WORKERS: usize = 6;
/// How long a cover stays in memory after it was last drawn.
const KEPT: Duration = Duration::from_secs(20);
/// How long a cover that could not be had is left before it is asked for again.
const RETRY: Duration = Duration::from_secs(30);
/// A cover scrolled past before its turn came is not fetched at all.
const PATIENCE: Duration = Duration::from_millis(700);
/// Files kept as they came, so that one cover at three sizes is fetched once.
const FILES_KEPT: usize = 24 * 1024 * 1024;

type Key = (String, u32, u32);

enum Cover {
    Waiting,
    Ready(TextureHandle),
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
    colours: HashMap<String, Option<(Color32, Color32)>>,
    jobs: Vec<Key>,
    files: Vec<(String, Arc<Vec<u8>>)>,
    swept: Option<Instant>,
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

fn covers(ctx: &Context) -> Arc<Covers> {
    let id = Id::new("noctorium-covers");
    if let Some(covers) = ctx.data(|d| d.get_temp::<Arc<Covers>>(id)) {
        return covers;
    }
    let covers = Arc::new(Covers::default());
    ctx.data_mut(|d| d.insert_temp(id, covers.clone()));
    for n in 0..WORKERS {
        // Held weakly: the workers go when the window does.
        let (weak, ctx) = (Arc::downgrade(&covers), ctx.clone());
        let _ = std::thread::Builder::new().name(format!("cover-{n}")).spawn(move || {
            while let Some(covers) = weak.upgrade() {
                let job = {
                    let mut inner = covers.lock();
                    if inner.jobs.is_empty() {
                        inner = covers.work.wait_timeout(inner, Duration::from_secs(2)).unwrap_or_else(|e| e.into_inner()).0;
                    }
                    // The newest first: what is on the screen now rather than what was scrolled past.
                    let job = inner.jobs.pop();
                    match &job {
                        Some(key) if inner.covers.get(key).is_none_or(|e| e.seen.elapsed() > PATIENCE) => {
                            inner.covers.remove(key);
                            None
                        }
                        _ => job,
                    }
                };
                if let Some(key) = job {
                    make(&covers, &ctx, key);
                }
            }
        });
    }
    covers
}

fn make(covers: &Covers, ctx: &Context, key: Key) {
    let (url, width, height) = &key;
    let made = file(covers, &sized(url, (*width).max(*height))).or_else(|| file(covers, url)).and_then(|bytes| {
        let picture = image::load_from_memory(&bytes).ok()?;
        let cut = square(url, picture);
        let picture = cut.resize_to_fill(*width, *height, FilterType::CatmullRom).to_rgba8();
        let colours = palette(&image::imageops::thumbnail(&picture, 48, 48));
        let image = ColorImage::from_rgba_unmultiplied([*width as usize, *height as usize], picture.as_raw());
        Some((ctx.load_texture(format!("cover-{width}x{height}-{url}"), image, TextureOptions::LINEAR), colours))
    });
    let mut inner = covers.lock();
    let cover = match made {
        Some((texture, colours)) => {
            inner.colours.insert(url.clone(), colours);
            Cover::Ready(texture)
        }
        None => Cover::Failed(Instant::now()),
    };
    if let Some(entry) = inner.covers.get_mut(&key) {
        entry.cover = cover;
    }
    drop(inner);
    ctx.request_repaint();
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

/// The cover at `url`, `width` by `height` pixels: ready, or asked for and drawn from another size until it is.
pub fn texture(ctx: &Context, url: &str, width: u32, height: u32) -> Option<egui::TextureId> {
    let (width, height) = (width.clamp(1, 2048), height.clamp(1, 2048));
    let covers = covers(ctx);
    let mut inner = covers.lock();
    let now = Instant::now();
    if inner.swept.is_none_or(|t| now - t > Duration::from_secs(5)) {
        inner.swept = Some(now);
        inner.covers.retain(|_, e| now - e.seen < KEPT);
        if inner.colours.len() > 500 {
            inner.colours.clear();
        }
    }
    let key = (url.to_string(), width, height);
    if let Some(entry) = inner.covers.get_mut(&key) {
        entry.seen = now;
        match &entry.cover {
            Cover::Ready(texture) => return Some(texture.id()),
            Cover::Failed(at) if now - *at < RETRY => return None,
            Cover::Failed(_) => {
                entry.cover = Cover::Waiting;
                inner.jobs.push(key);
                covers.work.notify_one();
                return None;
            }
            Cover::Waiting => {}
        }
    } else {
        inner.covers.insert(key.clone(), Entry { cover: Cover::Waiting, seen: now });
        inner.jobs.push(key);
        covers.work.notify_one();
    }
    // The same shape at another size meanwhile, so a window being resized does not blink.
    let shape = width as f32 / height as f32;
    let alike = |k: &Key| k.0 == url && (k.1 as f32 / k.2 as f32 - shape).abs() < 0.05;
    let ready = inner.covers.iter().filter(|(k, _)| alike(k)).filter_map(|(k, e)| if let Cover::Ready(t) = &e.cover { Some((k.1, t.id())) } else { None });
    ready.max_by_key(|(width, _)| *width).map(|(_, id)| id)
}

/// One of this window's own square pictures at exactly `side` pixels.
pub fn embedded(ctx: &Context, file: &'static [u8], side: u32) -> egui::TextureId {
    let id = Id::new(("embedded", file.as_ptr() as usize, side));
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture.id();
    }
    let side = side.max(1);
    let picture = image::load_from_memory(file).map(|p| p.resize_to_fill(side, side, FilterType::Lanczos3).to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(side, side));
    let image = ColorImage::from_rgba_unmultiplied([side as usize; 2], picture.as_raw());
    let texture = ctx.load_texture(format!("embedded-{side}"), image, TextureOptions::LINEAR);
    let shown = texture.id();
    ctx.data_mut(|d| d.insert_temp(id, texture));
    shown
}

/// The colour a cover is known by and its runner-up, once it has been drawn; none for a cover with nothing vivid in it.
pub fn colours(ctx: &Context, url: &str) -> Option<(Color32, Color32)> {
    covers(ctx).lock().colours.get(url).copied().flatten()
}

/// The two most common vivid hues, counted as the Kotlin desktop's `artworkCompanion` counts them: in twelve hues, passing
/// over the nearly black, the nearly white and the washed out.
fn palette(picture: &image::RgbaImage) -> Option<(Color32, Color32)> {
    let mut hues = [[0f32; 4]; 12];
    for p in picture.pixels() {
        let [r, g, b] = [p[0], p[1], p[2]].map(|v| v as f32 / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        if max <= 0.15 || max >= 0.97 || (max - min) / max <= 0.22 {
            continue;
        }
        let delta = max - min;
        let hue = if max == r { ((g - b) / delta).rem_euclid(6.0) } else if max == g { (b - r) / delta + 2.0 } else { (r - g) / delta + 4.0 };
        let kept = &mut hues[((hue * 2.0) as usize).min(11)];
        for (sum, v) in kept.iter_mut().zip([r, g, b, 1.0]) {
            *sum += v;
        }
    }
    hues.sort_by(|a, b| b[3].total_cmp(&a[3]));
    let colour = |h: [f32; 4], dim: f32| Color32::from_rgb((h[0] / h[3] * 255.0 * dim) as u8, (h[1] / h[3] * 255.0 * dim) as u8, (h[2] / h[3] * 255.0 * dim) as u8);
    if hues[0][3] == 0.0 {
        return None;
    }
    Some((colour(hues[0], 1.0), if hues[1][3] > 0.0 { colour(hues[1], 1.0) } else { colour(hues[0], 0.45) }))
}

/// YouTube's stills are a square cover with bars beside it, and some with bars above it too: the square alone.
fn square(url: &str, picture: image::DynamicImage) -> image::DynamicImage {
    let url = url.to_lowercase();
    if !url.contains("ytimg.com/vi") && !url.contains("ytimg.com%2fvi") {
        return picture;
    }
    let (w, h) = (picture.width(), picture.height());
    // The 4:3 stills hold a 16:9 picture between black bars.
    let inside = if w * 3 == h * 4 { h * 3 / 4 } else { h };
    let side = inside.min(w);
    picture.crop_imm((w - side) / 2, (h - side) / 2, side, side)
}

/// The address of the same cover at about `px` pixels, from the services that make them to size: Base's `artworkAt`.
pub fn sized(url: &str, px: u32) -> String {
    // A few sizes rather than every one, so that covers a handful of pixels apart share one file.
    let px = [64, 128, 256, 512].into_iter().find(|s| px <= *s).unwrap_or(1024);
    let host = url.split("://").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("").to_lowercase();
    let made = if host.ends_with("googleusercontent.com") || host.ends_with("ggpht.com") {
        google(url, px)
    } else if host.ends_with("ytimg.com") {
        let small = if px > 320 { url.contains("/mqdefault.") || url.contains("/default.") } else { px > 120 && url.contains("/default.") };
        // The signature some stills carry belongs to the name it came with, and goes with it.
        small.then(|| url.split('?').next().unwrap_or(url).replace("/mqdefault.", "/hqdefault.").replace("/default.", "/hqdefault."))
    } else if host.ends_with("sndcdn.com") && px > 100 {
        let size = if px <= 300 { "-t300x300." } else { "-t500x500." };
        ["-large.", "-small.", "-badge.", "-tiny.", "-mini.", "-crop.", "-t300x300.", "-t500x500."].iter().find(|s| url.contains(**s)).map(|s| url.replace(s, size))
    } else {
        None
    };
    made.unwrap_or_else(|| url.to_string())
}

/// Google's pictures carry their size after the last `=`: `=w120-h120-l90-rj`, `=s176-c-k`. Only the size is changed.
fn google(url: &str, px: u32) -> Option<String> {
    if url.contains('?') {
        return None;
    }
    let Some((address, orders)) = url.rsplit_once('=') else { return Some(format!("{url}=w{px}-h{px}-l90-rj")) };
    if orders.is_empty() || !orders.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return None;
    }
    let sized = |order: &str| {
        let (kind, number) = order.split_at(1);
        if ["w", "h", "s"].contains(&kind) && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) { format!("{kind}{px}") } else { order.to_string() }
    };
    let orders: Vec<String> = orders.split('-').map(|o| if o.is_empty() { String::new() } else { sized(o) }).collect();
    Some(format!("{address}={}", orders.join("-")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_is_asked_for_at_the_size_it_is_drawn() {
        assert_eq!(sized("https://lh3.googleusercontent.com/abc=w120-h120-l90-rj", 170), "https://lh3.googleusercontent.com/abc=w256-h256-l90-rj");
        assert_eq!(sized("https://yt3.ggpht.com/abc=s176-c-k-c0x00ffffff-no-rj", 40), "https://yt3.ggpht.com/abc=s64-c-k-c0x00ffffff-no-rj");
        assert_eq!(sized("https://i.ytimg.com/vi/x/default.jpg?sqp=1", 300), "https://i.ytimg.com/vi/x/hqdefault.jpg");
        assert_eq!(sized("https://i.ytimg.com/vi/x/hqdefault.jpg?sqp=1", 900), "https://i.ytimg.com/vi/x/hqdefault.jpg?sqp=1");
        assert_eq!(sized("https://i1.sndcdn.com/artworks-1-large.jpg", 400), "https://i1.sndcdn.com/artworks-1-t500x500.jpg");
        assert_eq!(sized("https://example.com/a.jpg?w=1", 400), "https://example.com/a.jpg?w=1");
    }

    #[test]
    fn a_still_loses_its_bars() {
        let cut = |w, h| {
            let cut = square("https://i.ytimg.com/vi/x/a.jpg", image::DynamicImage::new_rgb8(w, h));
            (cut.width(), cut.height())
        };
        assert_eq!(cut(480, 360), (270, 270));
        assert_eq!(cut(1280, 720), (720, 720));
    }

    #[test]
    fn a_cover_is_known_by_its_commonest_vivid_colour() {
        let picture = image::RgbaImage::from_fn(48, 48, |x, _| image::Rgba(if x < 30 { [200, 40, 40, 255] } else if x < 40 { [40, 60, 200, 255] } else { [255, 255, 255, 255] }));
        let (first, second) = palette(&picture).unwrap();
        assert!(first.r() > 150 && first.b() < 80 && second.b() > 150 && second.r() < 80);
        assert!(palette(&image::RgbaImage::from_pixel(48, 48, image::Rgba([90, 90, 90, 255]))).is_none());
    }
}
