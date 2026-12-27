//! What a cover needs worked out: the address to ask for it at, the square in a still, and the colours it is known by.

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

/// YouTube's stills are a square cover with bars beside it, and some with bars above it too: where the square alone is
/// in one of `w` by `h`, as its left, top, width and height. The whole of any other picture.
pub fn square(url: &str, w: u32, h: u32) -> (u32, u32, u32, u32) {
    let url = url.to_lowercase();
    if !url.contains("ytimg.com/vi") && !url.contains("ytimg.com%2fvi") {
        return (0, 0, w, h);
    }
    // The 4:3 stills hold a 16:9 picture between black bars.
    let inside = if w * 3 == h * 4 { h * 3 / 4 } else { h };
    let side = inside.min(w);
    ((w - side) / 2, (h - side) / 2, side, side)
}

/// The two most common vivid hues, counted as the Kotlin desktop's `artworkCompanion` counts them: in twelve hues, passing
/// over the nearly black, the nearly white and the washed out.
pub fn palette(pixels: impl Iterator<Item = [u8; 3]>) -> Option<([u8; 3], [u8; 3])> {
    let mut hues = [[0f32; 4]; 12];
    for p in pixels {
        let [r, g, b] = p.map(|v| v as f32 / 255.0);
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
    let colour = |h: [f32; 4], dim: f32| [0, 1, 2].map(|i| (h[i] / h[3] * 255.0 * dim) as u8);
    if hues[0][3] == 0.0 {
        return None;
    }
    Some((colour(hues[0], 1.0), if hues[1][3] > 0.0 { colour(hues[1], 1.0) } else { colour(hues[0], 0.45) }))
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
        let still = "https://i.ytimg.com/vi/x/a.jpg";
        assert_eq!(square(still, 480, 360), (105, 45, 270, 270));
        assert_eq!(square(still, 1280, 720), (280, 0, 720, 720));
        assert_eq!(square("https://example.com/a.jpg", 480, 360), (0, 0, 480, 360));
    }

    #[test]
    fn a_cover_is_known_by_its_commonest_vivid_colour() {
        let picture = (0..48).flat_map(|_| 0..48).map(|x| if x < 30 { [200, 40, 40] } else if x < 40 { [40, 60, 200] } else { [255, 255, 255] });
        let (first, second) = palette(picture).unwrap();
        assert!(first[0] > 150 && first[2] < 80 && second[2] > 150 && second[0] < 80);
        assert!(palette(std::iter::repeat_n([90, 90, 90], 2000)).is_none());
    }
}
