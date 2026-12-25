//! Drawing for boards with a 320 × 172 screen, strip by strip, so a card
//! never needs a full frame of RAM. Platform-free: the desktop draws exactly
//! what the panel shows. From Game Matcher and Merit Ledger.
//!
//! The app's `build.rs` makes the glyph atlases
//! (`miniframework_build::fonts`); the app includes them where it `use`s
//! [`text::Face`] and [`text::Glyph`].
pub mod canvas;
pub mod text;
