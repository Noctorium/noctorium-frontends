//! Noctorium Slint: a front-end of Noctorium. Noctorium (the Kotlin desktop app) plays, keeps the library and the
//! sign-ins; this window shows and steers it over the localhost wire (Noctorium-Base's `web/WIRE.md`), through the
//! `noctorium-client` crate. The screens are in `ui/`; the files here fill them from Noctorium's state and turn what is
//! pressed in them into its commands.

pub mod app;
mod fill;
mod look;
mod menus;
mod paint;
mod pictures;

slint::include_modules!();

/// This build's version: the release tag's, which the release build passes in as NOCTORIUM_VERSION, or
/// Cargo's for a build of one's own.
pub fn version() -> &'static str {
    const FROM_TAG: Option<&str> = option_env!("NOCTORIUM_VERSION");
    match FROM_TAG.map(|v| v.trim().trim_start_matches('v')).filter(|v| !v.is_empty()) {
        Some(version) => version,
        None => env!("CARGO_PKG_VERSION"),
    }
}