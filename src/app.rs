//! Presentation state shared by the Rune views and Navidrome controller.

pub use odea_core::app::{App, TOAST_LIFETIME, eq_settings, percent_to_volume, volume_to_percent};

pub mod navidrome {
    pub use odea_core::app::navidrome::*;
    pub mod desktop;
}
