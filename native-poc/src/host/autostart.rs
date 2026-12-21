//! Per-user Windows Startup shortcut. Retire the previous Run entry after saving it.
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, E_FAIL};
use windows::Win32::Globalization::{CompareStringOrdinal, CSTR_EQUAL};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

fn windows_eq(left: &[u16], right: &[u16]) -> bool {
    !left.is_empty() && unsafe { CompareStringOrdinal(left, right, true) == CSTR_EQUAL }
}

fn nul_terminated(buffer: &[u16]) -> &[u16] {
    buffer.split(|&unit| unit == 0).next().unwrap_or_default()
}

fn remove_old_entry(exe: &[u16]) -> Result<()> {
    unsafe {
        let value = w!("LiCalendarNative");
        let mut key = HKEY::default();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0), KEY_QUERY_VALUE | KEY_SET_VALUE, &mut key);
        if status == ERROR_FILE_NOT_FOUND { return Ok(()); }
        status.ok()?;
        let mut data = vec![0u16; 32768];
        let mut bytes = (data.len() * 2) as u32;
        let mut kind = REG_VALUE_TYPE::default();
        let status = RegQueryValueExW(key, value, None, Some(&mut kind), Some(data.as_mut_ptr().cast()), Some(&mut bytes));
        let status = if status.is_ok() && kind == REG_SZ {
            let command = nul_terminated(&data[..bytes as usize / 2]);
            let quote = b'"' as u16;
            let target = command.strip_prefix(&[quote]).and_then(|s| s.strip_suffix(&[quote])).unwrap_or(command);
            if windows_eq(target, exe) { RegDeleteValueW(key, value) } else { status }
        } else {
            status
        };
        let _ = RegCloseKey(key);
        if status == ERROR_FILE_NOT_FOUND { Ok(()) } else { status.ok() }
    }
}

unsafe fn write_link(link: &IShellLinkW, path: &Path, exe: &Path) -> Result<()> {
    link.SetPath(&HSTRING::from(exe))?;
    link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap()))?;
    link.SetArguments(w!("--autostart"))?;
    link.cast::<IPersistFile>()?.Save(&HSTRING::from(path), true)
}

fn update_link(enabled: bool) -> Result<()> {
    unsafe {
        let exe = std::env::current_exe()?;
        let exe_wide: Vec<_> = exe.as_os_str().encode_wide().collect();
        let raw = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DONT_VERIFY, None)?;
        let folder = PathBuf::from(std::ffi::OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        let path = folder.join("LiCalendarNative.lnk");
        let exists = path.try_exists()?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let mut needs_update = enabled;
        if exists {
            link.cast::<IPersistFile>()?.Load(&HSTRING::from(path.as_path()), STGM_READ)?;
            let mut target = vec![0u16; 32768];
            link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            if !windows_eq(nul_terminated(&target), &exe_wide) {
                return if enabled {
                    Err(Error::new(E_FAIL, "启动文件夹已存在指向另一份程序的同名快捷方式"))
                } else {
                    remove_old_entry(&exe_wide)
                };
            }
            if enabled {
                let mut args = [0u16; 32];
                link.GetArguments(&mut args)?;
                needs_update = nul_terminated(&args) != w!("--autostart").as_wide();
            }
        }
        if enabled {
            if needs_update {
                std::fs::create_dir_all(folder)?;
                write_link(&link, &path, &exe)?;
            }
            if let Err(error) = remove_old_entry(&exe_wide) {
                if !exists {
                    std::fs::remove_file(&path)?;
                }
                return Err(error);
            }
        } else {
            remove_old_entry(&exe_wide)?;
            if exists {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

fn set_autostart(enabled: bool) -> Result<()> {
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
