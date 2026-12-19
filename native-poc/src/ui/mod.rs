//! Direct2D / DirectWrite calendar surfaces (popup + desktop).

mod d2d;
mod desktop;
pub mod dpi;
mod effect;
mod paint;
mod popup;
mod settings;

pub use desktop::DesktopWindow;
pub use popup::PopupWindow;
pub use settings::SettingsWindow;
