//! Covers through Noctorium's `/api/cover` on this computer, fetched off the main thread and kept as textures, so the
//! window itself reaches nothing but Noctorium.

use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Came = (String, Option<Vec<u8>>);

pub struct Covers {
    address: String,
    /// Asked for: the texture once it came, None while it is on its way.
    // shortcut: never forgets a cover; fine for a session's worth of covers, bound it if memory ever shows.
    known: RefCell<HashMap<String, Option<gdk::Texture>>>,
    waiting: RefCell<HashMap<String, Vec<glib::WeakRef<gtk::Picture>>>>,
    ask: Sender<String>,
    came: Receiver<Came>,
}

impl Covers {
    pub fn new(address: &str) -> Covers {
        let (ask, asked) = channel::<String>();
        let (tell, came) = channel::<Came>();
        let asked = Arc::new(Mutex::new(asked));
        for _ in 0..4 {
            let asked = Arc::clone(&asked);
            let tell = tell.clone();
            std::thread::spawn(move || loop {
                let next = asked.lock().ok().and_then(|r| r.recv().ok());
                let Some(url) = next else { return };
                let bytes = fetch(&url);
                if tell.send((url, bytes)).is_err() {
                    return;
                }
            });
        }
        Covers { address: address.into(), known: RefCell::default(), waiting: RefCell::default(), ask, came }
    }

    /// Shows `artwork` in `picture` once it has come.
    pub fn show(&self, picture: &gtk::Picture, artwork: Option<&str>) {
        let Some(artwork) = artwork.filter(|a| !a.is_empty()) else { return };
        let Some(url) = noctorium_client::cover_address(&self.address, artwork) else { return };
        let known = self.known.borrow().get(&url).cloned();
        match known {
            Some(Some(texture)) => picture.set_paintable(Some(&texture)),
            Some(None) => self.waiting.borrow_mut().entry(url).or_default().push(picture.downgrade()),
            None => {
                self.known.borrow_mut().insert(url.clone(), None);
                self.waiting.borrow_mut().entry(url.clone()).or_default().push(picture.downgrade());
                let _ = self.ask.send(url);
            }
        }
    }

    /// Puts what has come into the pictures waiting for it. Called from the main loop.
    pub fn take_in(&self) {
        while let Ok((url, bytes)) = self.came.try_recv() {
            let texture = bytes.and_then(|b| gdk::Texture::from_bytes(&glib::Bytes::from_owned(b)).ok());
            let waiting = self.waiting.borrow_mut().remove(&url).unwrap_or_default();
            match texture {
                Some(texture) => {
                    for picture in waiting.iter().filter_map(|w| w.upgrade()) {
                        picture.set_paintable(Some(&texture));
                    }
                    self.known.borrow_mut().insert(url, Some(texture));
                }
                // Asked again the next time it is shown.
                None => {
                    self.known.borrow_mut().remove(&url);
                }
            }
        }
    }
}

/// One GET to Noctorium on this computer: plain HTTP, no TLS, nothing else reached.
fn fetch(address: &str) -> Option<Vec<u8>> {
    let url = url::Url::parse(address).ok()?;
    let host = url.host_str()?.trim_start_matches('[').trim_end_matches(']').to_string();
    let port = url.port_or_known_default()?;
    let mut target = url.path().to_string();
    if let Some(query) = url.query() {
        target.push('?');
        target.push_str(query);
    }
    let mut stream = TcpStream::connect((host.as_str(), port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    write!(stream, "GET {target} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n").ok()?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok()?;
    body(&response)
}

/// The body of an HTTP response, when it said 200.
fn body(response: &[u8]) -> Option<Vec<u8>> {
    let end = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&response[..end]).ok()?.to_ascii_lowercase();
    if head.lines().next()?.split(' ').nth(1) != Some("200") {
        return None;
    }
    let rest = &response[end + 4..];
    if head.contains("transfer-encoding: chunked") { unchunk(rest) } else { Some(rest.to_vec()) }
}

fn unchunk(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = rest.windows(2).position(|w| w == b"\r\n")?;
        let size = std::str::from_utf8(&rest[..line_end]).ok()?.split(';').next()?.trim().to_string();
        let size = usize::from_str_radix(&size, 16).ok()?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size + 2..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_body_is_read_after_the_head() {
        assert_eq!(body(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc").unwrap(), b"abc");
        assert!(body(b"HTTP/1.1 404 Not Found\r\n\r\nNo cover").is_none());
        assert!(body(b"garbage").is_none());
    }

    #[test]
    fn a_chunked_body_is_put_back_together() {
        let response = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=1\r\nde\r\n0\r\n\r\n";
        assert_eq!(body(response).unwrap(), b"abcde");
        assert!(unchunk(b"5\r\nab").is_none());
    }
}
