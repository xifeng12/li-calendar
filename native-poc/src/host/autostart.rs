//! HKCU Run key helper for login autostart.

use std::path::PathBuf;
use windows::core::*;
use windows::Win32::System::Registry::*;

const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("LiCalendarNative");

pub fn set_autostart(enabled: bool) -> Result<()> {
    let exe = exe_path()?;
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, Some(0), KEY_SET_VALUE, &mut key).is_err() {
            return Err(Error::from_thread());
        }
        if enabled {
            let path = exe.to_string_lossy();
            let wide = HSTRING::from(format!("\"{path}\""));
            let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2 + 2);
            if RegSetValueExW(key, VALUE_NAME, Some(0), REG_SZ, Some(bytes)).is_err() {
                let _ = RegCloseKey(key);
                return Err(Error::from_thread());
            }
        } else {
            let _ = RegDeleteValueW(key, VALUE_NAME);
        }
        let _ = RegCloseKey(key);
        Ok(())
    }
}

pub fn sync_autostart(enabled: bool) {
    let _ = set_autostart(enabled);
}

fn exe_path() -> Result<PathBuf> {
    std::env::current_exe().map_err(|_| Error::from_thread())
}