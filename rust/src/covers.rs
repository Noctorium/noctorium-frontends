//! Covers at exactly the size they are drawn: fetched off the drawing thread, cropped to the shape asked for, averaged
//! down to the very pixels and only then handed to the graphics card, which would skip pixels doing it. A cover nobody
//! has looked at for a while is let go.

use eframe::egui::{self, ColorImage, Color32, Context, Id, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use noctorium_client::desktop::covers::{palette, sized, square};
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
        let (x, y, w, h) = square(url, picture.width(), picture.height());
        let cut = picture.crop_imm(x, y, w, h);
        let picture = cut.resize_to_fill(*width, *height, FilterType::CatmullRom).to_rgba8();
        let colour = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        let colours = palette(image::imageops::thumbnail(&picture, 48, 48).pixels().map(|p| [p[0], p[1], p[2]])).map(|(a, b)| (colour(a), colour(b)));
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
