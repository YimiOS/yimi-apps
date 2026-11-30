//! 应用配置：`~/.config/yimi/<app>/config.toml`。
//!
//! 文件结构固定为：
//!
//! ```toml
//! schema_version = 1
//!
//! [config]
//! counter = 3
//! ```
//!
//! - 打开时文件不存在 → 使用 `Default`，不会立刻写盘。
//! - schema 版本由应用显式传入；不匹配时报 [`Error::SchemaMismatch`]，
//!   应用可以选择 [`Config::open_with_migration`] 或重置。
//! - 保存走 [`yimi_platform::write_toml_atomic`]：0600、同目录临时文件、rename。
//!
//! 许可证：MIT。

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use toml::Value;

use crate::error::{Error, Result};
use yimi_platform::XdgDirs;

/// 一个带 schema 版本的 TOML 配置。
#[derive(Debug)]
pub struct Config<T> {
    path: PathBuf,
    schema_version: u32,
    value: T,
    existed: bool,
}

#[derive(Serialize)]
struct StoredRef<'a, T> {
    schema_version: u32,
    config: &'a T,
}

#[derive(Deserialize)]
struct RawStored {
    schema_version: u32,
    config: Value,
}

impl<T> Config<T>
where
    T: Serialize + DeserializeOwned + Default,
{
    /// 用标准路径 `~/.config/yimi/<app>/config.toml` 打开。
    pub fn open(app: &str, schema_version: u32) -> Result<Self> {
        Self::open_at(XdgDirs::from_env().app_config_file(app), schema_version)
    }

    /// 用显式路径打开（测试/便携应用）。
    pub fn open_at(path: impl Into<PathBuf>, schema_version: u32) -> Result<Self> {
        let path = path.into();
        match read_raw(&path)? {
            None => Ok(Self {
                path,
                schema_version,
                value: T::default(),
                existed: false,
            }),
            Some(raw) if raw.schema_version == schema_version => {
                let value = decode(raw.config, &path)?;
                Ok(Self {
                    path,
                    schema_version,
                    value,
                    existed: true,
                })
            }
            Some(raw) => Err(Error::SchemaMismatch {
                path,
                found: raw.schema_version,
                expected: schema_version,
            }),
        }
    }

    /// 打开并把旧 schema 交给调用方迁移。
    ///
    /// `migrate(found_version, old_config)` 返回新结构；只有文件版本更旧时才
    /// 调用。迁移后的值不会自动写盘，应用应在确认后调用 [`Config::save`]。
    pub fn open_with_migration<F>(app: &str, schema_version: u32, migrate: F) -> Result<Self>
    where
        F: FnOnce(u32, Value) -> Result<T>,
    {
        Self::open_with_migration_at(
            XdgDirs::from_env().app_config_file(app),
            schema_version,
            migrate,
        )
    }

    /// [`Config::open_with_migration`] 的显式路径版本。
    pub fn open_with_migration_at<F>(
        path: impl Into<PathBuf>,
        schema_version: u32,
        migrate: F,
    ) -> Result<Self>
    where
        F: FnOnce(u32, Value) -> Result<T>,
    {
        let path = path.into();
        match read_raw(&path)? {
            None => Ok(Self {
                path,
                schema_version,
                value: T::default(),
                existed: false,
            }),
            Some(raw) if raw.schema_version == schema_version => {
                let value = decode(raw.config, &path)?;
                Ok(Self {
                    path,
                    schema_version,
                    value,
                    existed: true,
                })
            }
            Some(raw) if raw.schema_version < schema_version => {
                let value = migrate(raw.schema_version, raw.config)?;
                Ok(Self {
                    path,
                    schema_version,
                    value,
                    existed: true,
                })
            }
            Some(raw) => Err(Error::SchemaMismatch {
                path,
                found: raw.schema_version,
                expected: schema_version,
            }),
        }
    }

    /// 不读盘，直接用默认值（配置损坏/版本不匹配时的兜底）。
    pub fn with_defaults(app: &str, schema_version: u32) -> Self {
        Self {
            path: XdgDirs::from_env().app_config_file(app),
            schema_version,
            value: T::default(),
            existed: false,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// 文件是否已存在（打开时判断）；首次运行可用它决定是否保存默认值。
    pub fn existed(&self) -> bool {
        self.existed
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn value_mut(&mut self) -> &mut T {
        &mut self.value
    }

    /// 原子写回当前值。
    pub fn save(&self) -> Result<()> {
        let stored = StoredRef {
            schema_version: self.schema_version,
            config: &self.value,
        };
        yimi_platform::write_toml_atomic(&self.path, &stored)?;
        Ok(())
    }
}

fn read_raw(path: &Path) -> Result<Option<RawStored>> {
    yimi_platform::read_toml(path).map_err(Error::from)
}

fn decode<T: DeserializeOwned>(value: Value, path: &Path) -> Result<T> {
    value.try_into().map_err(|error| {
        Error::Config(format!(
            "配置内容不符合当前 schema（{}）：{error}",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Demo {
        counter: u32,
        name: String,
    }

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Migrated {
        count: u32,
        name: String,
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "yimi-appkit-config-{tag}-{}-{stamp}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_file_uses_defaults_without_writing() {
        let dir = TempDir::new("missing");
        let path = dir.0.join("config.toml");
        let config = Config::<Demo>::open_at(&path, 1).unwrap();
        assert!(!config.existed());
        assert_eq!(config.value(), &Demo::default());
        assert!(!path.exists());
    }

    #[test]
    fn save_then_reopen_round_trips() {
        let dir = TempDir::new("roundtrip");
        let path = dir.0.join("config.toml");
        let mut config = Config::<Demo>::open_at(&path, 1).unwrap();
        config.value_mut().counter = 3;
        config.value_mut().name = "yimi".into();
        config.save().unwrap();

        let reopened = Config::<Demo>::open_at(&path, 1).unwrap();
        assert!(reopened.existed());
        assert_eq!(reopened.value().counter, 3);
        assert_eq!(reopened.value().name, "yimi");
    }

    #[test]
    fn schema_mismatch_is_reported() {
        let dir = TempDir::new("schema");
        let path = dir.0.join("config.toml");
        std::fs::write(
            &path,
            "schema_version = 2\n\n[config]\ncounter = 1\nname = \"x\"\n",
        )
        .unwrap();
        let error = Config::<Demo>::open_at(&path, 1).unwrap_err();
        assert!(matches!(
            error,
            Error::SchemaMismatch {
                found: 2,
                expected: 1,
                ..
            }
        ));
    }

    #[test]
    fn migration_receives_the_old_value() {
        let dir = TempDir::new("migrate");
        let path = dir.0.join("config.toml");
        std::fs::write(
            &path,
            "schema_version = 1\n\n[config]\nlegacy_counter = 9\nname = \"old\"\n",
        )
        .unwrap();

        #[derive(Deserialize)]
        struct Old {
            legacy_counter: u32,
            name: String,
        }

        let config = Config::<Migrated>::open_with_migration_at(&path, 2, |version, value| {
            assert_eq!(version, 1);
            let old: Old = value
                .try_into()
                .map_err(|error| Error::Config(format!("旧 schema 解析失败：{error}")))?;
            Ok(Migrated {
                count: old.legacy_counter,
                name: old.name,
            })
        })
        .unwrap();

        assert_eq!(
            config.value(),
            &Migrated {
                count: 9,
                name: "old".into()
            }
        );
        assert!(config.existed());
    }
}
