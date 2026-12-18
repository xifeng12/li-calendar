//! Direct2D / DirectWrite calendar surfaces (popup + desktop).

mod d2d;
mod desktop;
mod paint;
mod popup;

pub use desktop::DesktopWindow;
pub use popup::PopupWindow;
