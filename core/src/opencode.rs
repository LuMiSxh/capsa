// SPDX-License-Identifier: MPL-2.0
//! Resolves the paths of the opencode coding agent: its global config and data directories, the
//! SQLite database that holds its sessions, and the env prefix it sets in child processes.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The directory name opencode uses under each XDG root.
pub const NAME: &str = "opencode";
/// Overrides the global config directory.
pub const CONFIG_DIR_VAR: &str = "OPENCODE_CONFIG_DIR";
/// Overrides the database file; a relative path resolves under the data directory.
pub const DB_VAR: &str = "OPENCODE_DB";
/// The prefix of the variables opencode sets in the processes it starts, such as
/// `OPENCODE_TERMINAL`.
pub const ENV_PREFIX: &str = "OPENCODE_";

const CONFIG_DIR: &str = ".config";
const DATA_DIR: &str = ".local/share";
const STORAGE_DIR: &str = "storage";
const DATABASE_FILE: &str = "opencode.db";

/// Returns the global config directory: `OPENCODE_CONFIG_DIR`, else `$XDG_CONFIG_HOME/opencode`,
/// else `~/.config/opencode`. Nothing is created.
pub fn config_dir() -> PathBuf {
    config_dir_with(std::env::home_dir(), &|key| std::env::var_os(key))
}

/// Returns the conventional global config directory under `home`, ignoring the environment.
///
/// Skill installs use this path, like the Claude Code and Codex targets use their own homes. The
/// doctor reports the effective [`config_dir`] instead.
pub fn config_dir_in(home: &Path) -> PathBuf {
    home.join(CONFIG_DIR).join(NAME)
}

/// Returns the data directory: `$XDG_DATA_HOME/opencode`, else `~/.local/share/opencode`.
///
/// It holds the session database; its `storage/` subdirectory is the legacy JSON layout.
pub fn data_dir() -> PathBuf {
    data_dir_with(std::env::home_dir(), &|key| std::env::var_os(key))
}

/// Returns the legacy JSON storage directory below the data directory.
pub fn storage_dir() -> PathBuf {
    data_dir().join(STORAGE_DIR)
}

/// Returns the session database: `OPENCODE_DB`, else `opencode.db` in the data directory.
///
/// A relative `OPENCODE_DB` resolves under the data directory; `:memory:` is kept as written.
pub fn db_path() -> PathBuf {
    db_path_with(
        std::env::var_os(DB_VAR).filter(|value| !value.is_empty()),
        &data_dir(),
    )
}

/// Reports whether opencode has a config or data directory on this machine.
pub fn installed() -> bool {
    config_dir().is_dir() || data_dir().is_dir()
}

fn config_dir_with(home: Option<PathBuf>, env: &dyn Fn(&str) -> Option<OsString>) -> PathBuf {
    if let Some(dir) = env(CONFIG_DIR_VAR).filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    xdg_root_with(CONFIG_DIR, home, env("XDG_CONFIG_HOME"))
}

fn data_dir_with(home: Option<PathBuf>, env: &dyn Fn(&str) -> Option<OsString>) -> PathBuf {
    xdg_root_with(DATA_DIR, home, env("XDG_DATA_HOME"))
}

fn xdg_root_with(fallback: &str, home: Option<PathBuf>, value: Option<OsString>) -> PathBuf {
    value
        .filter(|value| !value.is_empty())
        .map_or_else(|| home.unwrap_or_default().join(fallback), PathBuf::from)
        .join(NAME)
}

fn db_path_with(value: Option<OsString>, data: &Path) -> PathBuf {
    let Some(value) = value else {
        return data.join(DATABASE_FILE);
    };
    let path = PathBuf::from(value);
    if path == Path::new(":memory:") || path.is_absolute() {
        path
    } else {
        data.join(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        let pairs: Vec<(String, OsString)> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), OsString::from(*value)))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn the_global_config_dir_follows_the_override_xdg_then_the_home() {
        let home = Some(PathBuf::from("/home/user"));
        assert_eq!(
            config_dir_with(home.clone(), &env(&[])),
            Path::new("/home/user/.config/opencode")
        );
        assert_eq!(
            config_dir_with(home.clone(), &env(&[("XDG_CONFIG_HOME", "/x/config")])),
            Path::new("/x/config/opencode")
        );
        assert_eq!(
            config_dir_with(
                home,
                &env(&[
                    ("XDG_CONFIG_HOME", "/x/config"),
                    ("OPENCODE_CONFIG_DIR", "/y/opencode"),
                ])
            ),
            Path::new("/y/opencode")
        );
    }

    #[test]
    fn the_data_dir_follows_xdg_then_the_home() {
        let home = Some(PathBuf::from("/home/user"));
        assert_eq!(
            data_dir_with(home.clone(), &env(&[])),
            Path::new("/home/user/.local/share/opencode")
        );
        assert_eq!(
            data_dir_with(home, &env(&[("XDG_DATA_HOME", "/x/data")])),
            Path::new("/x/data/opencode")
        );
    }

    #[test]
    fn the_database_is_absolute_relative_or_in_the_data_dir() {
        let data = Path::new("/x/data/opencode");
        assert_eq!(db_path_with(None, data), data.join("opencode.db"));
        assert_eq!(
            db_path_with(Some(OsString::from("/y/sessions.db")), data),
            Path::new("/y/sessions.db")
        );
        assert_eq!(
            db_path_with(Some(OsString::from("sessions.db")), data),
            data.join("sessions.db")
        );
        assert_eq!(
            db_path_with(Some(OsString::from(":memory:")), data),
            Path::new(":memory:")
        );
    }

    #[test]
    fn the_instruction_skill_and_config_paths_sit_below_the_config_dir() {
        let home = Path::new("/home/user");
        let config = config_dir_in(home);
        assert_eq!(
            config.join("AGENTS.md"),
            home.join(".config/opencode/AGENTS.md")
        );
        assert_eq!(
            config.join("skills").join("census"),
            home.join(".config/opencode/skills/census")
        );
        assert_eq!(
            config.join("opencode.json"),
            home.join(".config/opencode/opencode.json")
        );
    }
}
