//! Noctorium Tauri is a front-end. Noctorium -- the desktop app, which is the engine: every service, sign-in, the
//! queue, the player -- opens it from Settings › Front end and hands it the address of the player's page it serves on
//! this computer, with its key, in NOCTORIUM_ADDRESS.
//!
//! Opened on its own, it is a remote control: it asks for the address Noctorium shows under Settings › Control from a
//! browser, on this same computer. It never reaches another computer: Noctorium serves on 127.0.0.1 only.

use tauri::Url;

/// What the window says when NOCTORIUM_ADDRESS is not an address on this computer.
pub const NOT_FROM_NOCTORIUM: &str = "Open this front end from Noctorium: Settings › Front end.";

/// What the remote's entry screen says when what was typed is not such an address.
pub const NOT_AN_ADDRESS: &str =
    "That is not Noctorium's address. Copy it from Settings › Control from a browser: it starts with http://localhost: and ends with its key.";

/// Where Noctorium's page is: [given] (NOCTORIUM_ADDRESS), and only one on this computer, the only kind it hands out.
pub fn address(given: Option<String>) -> Result<String, String> {
    let given = given.unwrap_or_default().trim().to_string();
    let local = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"].iter().any(|start| {
        // The port, and nothing else, up to the path: "http://127.0.0.1:80@elsewhere/" is not this computer.
        given.strip_prefix(start).is_some_and(|rest| {
            let port = rest.split(['/', '?']).next().unwrap_or("");
            !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
        })
    });
    if local { Ok(given) } else { Err(NOT_FROM_NOCTORIUM.to_string()) }
}

/// Noctorium's page from the address its Control from a browser shows: one on this computer, as [address] takes,
/// carrying its key.
pub fn remote(entered: &str) -> Result<Url, String> {
    let given = address(Some(entered.to_string())).map_err(|_| NOT_AN_ADDRESS.to_string())?;
    let url = Url::parse(&given).map_err(|_| NOT_AN_ADDRESS.to_string())?;
    if url.query_pairs().any(|(name, value)| name == "key" && !value.is_empty()) { Ok(url) } else { Err(NOT_AN_ADDRESS.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_the_one_noctorium_hands_over() {
        assert_eq!(address(Some("http://127.0.0.1:7320/?key=abc".into())).unwrap(), "http://127.0.0.1:7320/?key=abc");
    }

    #[test]
    fn opened_any_other_way_it_says_where_to_open_it_from() {
        for given in [None, Some(""), Some("nonsense"), Some("http://192.168.1.4:7320/?key=abc"), Some("https://example.com/"), Some("http://127.0.0.1:80@example.com/")] {
            assert_eq!(address(given.map(Into::into)).unwrap_err(), NOT_FROM_NOCTORIUM);
        }
    }

    #[test]
    fn a_remote_is_the_address_noctorium_shows_on_this_computer() {
        assert_eq!(remote("  http://localhost:7320/?key=abc ").unwrap().as_str(), "http://localhost:7320/?key=abc");
        assert_eq!(remote("http://127.0.0.1:7320/?key=abc").unwrap().as_str(), "http://127.0.0.1:7320/?key=abc");
    }

    #[test]
    fn a_remote_elsewhere_or_without_its_key_is_refused() {
        for entered in ["", "localhost:7320", "http://localhost:7320/", "http://localhost:7320/?key=", "http://192.168.1.4:7320/?key=abc", "https://example.com/?key=abc", "http://localhost:80@example.com/?key=abc", "file:///c:/x?key=abc"] {
            assert_eq!(remote(entered).unwrap_err(), NOT_AN_ADDRESS, "{entered}");
        }
    }
}
