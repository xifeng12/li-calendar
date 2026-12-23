//! Never infer user intent from a failed read. Keep the last disk image for
//! conflict detection and exact rollback if Windows rejects a settings change.
use super::{merge_legacy, Config, LegacyLiConfig};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct Preferences {
    path: PathBuf,
    bytes: Option<Vec<u8>>,
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn decode<T: serde::de::DeserializeOwned>(raw: &[u8], path: &Path) -> Result<T, String> {
    let bytes = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw);
    let error = || format!("配置内容损坏。请先备份并修复以下文件，再重新启动。\n{}", path.display());
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err(error());
    }
    serde_json::from_slice(bytes).map_err(|_| error())
}

impl Preferences {
    #[cfg(test)]
    pub(super) fn for_calendar_test() -> Self {
        Self { path: PathBuf::new(), bytes: None }
    }

    pub fn load() -> Result<(Self, Config), String> {
        let base = std::env::var_os("APPDATA").filter(|p| !p.is_empty())
            .ok_or("无法定位用户配置目录。请检查 APPDATA 后重新启动。")?;
        Self::open(&PathBuf::from(base))
    }

    fn open(base: &Path) -> Result<(Self, Config), String> {
        let path = base.join("li-calendar-native/config.json");
        let legacy = base.join("pro.softsoft.li-calendar/liConfig.json");
        let load = |file: &Path| read(file).map_err(|e|
            format!("暂时无法读取配置。请关闭占用文件的程序或检查权限，再重新启动。\n{}\n{e}", file.display()));
        let bytes = load(&path)?;
        let mut store = Self { path, bytes };
        let config = if let Some(bytes) = &store.bytes {
            decode(bytes, &store.path)?
        } else if let Some(bytes) = load(&legacy)? {
            let config = merge_legacy(Config::default(), &decode::<LegacyLiConfig>(&bytes, &legacy)?);
            store.save(&config).map_err(|e| format!("无法迁移配置。请检查文件夹权限后重新启动。\n{e}"))?;
            config
        } else {
            Config::default()
        };
        Ok((store, config))
    }

    pub fn save(&mut self, cfg: &Config) -> io::Result<Option<Vec<u8>>> {
        self.replace(Some(serde_json::to_vec_pretty(cfg)?))
    }

    pub fn replace(&mut self, next: Option<Vec<u8>>) -> io::Result<Option<Vec<u8>>> {
        if read(&self.path)? != self.bytes {
            return Err(io::Error::other("配置已被其他程序更改，请重新启动后再编辑。"));
        }
        if let Some(bytes) = &next {
            fs::create_dir_all(self.path.parent().unwrap())?;
            // Same directory and volume. Never truncate or unlink the live file.
            let temp = self.path.with_extension(format!("{}.tmp", std::process::id()));
            let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)?;
            let result = file.write_all(bytes).and_then(|_| file.sync_all());
            drop(file);
            if let Err(error) = result.and_then(|_| fs::rename(&temp, &self.path)) {
                let _ = fs::remove_file(temp);
                return Err(error);
            }
        } else {
            fs::remove_file(&self.path)?;
        }
        Ok(std::mem::replace(&mut self.bytes, next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn missing_locked_corrupt_retry_and_external_edits() {
        let root = std::env::temp_dir().join(format!("calendar-prefs-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let (mut store, mut cfg) = Preferences::open(&root).unwrap();
        assert!(!store.path.exists());
        cfg.theme = "dark".into();
        store.save(&cfg).unwrap();
        let original = fs::read(&store.path).unwrap();
        let lock = OpenOptions::new().read(true).share_mode(0).open(&store.path).unwrap();
        assert!(Preferences::open(&root).is_err());
        drop(lock);
        let lock = OpenOptions::new().read(true).share_mode(1).open(&store.path).unwrap();
        cfg.theme = "light".into();
        assert!(store.save(&cfg).is_err());
        drop(lock);
        assert_eq!(fs::read(&store.path).unwrap(), original);
        let previous = store.save(&cfg).unwrap();
        assert_eq!(Preferences::open(&root).unwrap().1.theme, "light");
        store.replace(previous).unwrap();
        assert_eq!(fs::read(&store.path).unwrap(), original);
        for invalid in [b"{".as_slice(), b"[]", b"{\"theme\":\"\xff\"}"] {
            fs::write(&store.path, invalid).unwrap();
            assert!(Preferences::open(&root).is_err());
            assert!(store.save(&cfg).is_err());
            assert_eq!(fs::read(&store.path).unwrap(), invalid);
        }
        fs::remove_file(&store.path).unwrap();
        fs::remove_dir(store.path.parent().unwrap()).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
