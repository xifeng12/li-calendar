//! Per-user Windows Startup shortcut. Retire the previous Run entry after saving it.
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

fn remove_old_entry() -> Result<()> {
    unsafe {
        let mut key = HKEY::default();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0), KEY_SET_VALUE, &mut key);
        if status == ERROR_FILE_NOT_FOUND { return Ok(()); }
        status.ok()?;
        let deleted = RegDeleteValueW(key, w!("LiCalendarNative"));
        let _ = RegCloseKey(key);
        if deleted == ERROR_FILE_NOT_FOUND { Ok(()) } else { deleted.ok() }
    }
}

fn update_link(enabled: bool) -> Result<()> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None)?;
        let folder = PathBuf::from(std::ffi::OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        let path = folder.join("LiCalendarNative.lnk");
        if enabled {
            let exe = std::env::current_exe()?;
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(exe.as_path()))?;
            link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap()))?;
            link.SetArguments(w!("--autostart"))?;
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(path.as_path()), true)?;
        } else if path.try_exists()? {
            std::fs::remove_file(path)?;
        }
        remove_old_entry()
    }
}

fn set_autostart(enabled: bool) -> Result<()> {
    use windows::Win32::Foundation::E_FAIL;
    std::thread::Builder::new().spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = update_link(enabled);
        CoUninitialize();
        result
    })?.join().map_err(|_| Error::new(E_FAIL, "Startup shortcut worker failed"))?
}

pub fn sync_autostart(enabled: bool) {
    if std::env::var_os("LI_CALENDAR_TEST_MODE").is_some() {
        return;
    }
    if let Err(error) = set_autostart(enabled) {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let message = HSTRING::from(format!("无法同步开机自启动设置。请检查权限。\n{error}"));
        unsafe { let _ = MessageBoxW(None, &message, w!("松鼠日历"), MB_OK | MB_ICONWARNING); }
    }
}
