extern crate gpui_kit as gpui;

pub mod fonts;
pub mod palette;

pub use fonts::{SystemFonts, discover_system_fonts};
pub use palette::{VeyraPalette, apply_theme, detect_system_dark_mode};
