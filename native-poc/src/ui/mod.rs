//! Direct2D / DirectWrite calendar surfaces (popup + desktop).

mod d2d;
pub(crate) mod date_jump;
mod desktop;
pub mod dpi;
mod effect;
mod paint;
mod surface;
mod popup;
mod settings;

pub use desktop::DesktopWindow;
pub use popup::PopupWindow;
pub use settings::SettingsWindow;

pub fn app_icon() -> windows::core::Result<windows::Win32::UI::WindowsAndMessaging::HICON> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::LoadIconW;
    unsafe { LoadIconW(Some(GetModuleHandleW(None)?.into()), windows::core::PCWSTR(101 as *const u16)) }
}
