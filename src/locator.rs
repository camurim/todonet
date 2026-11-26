use std::env;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::AppConfig;

pub const DEFAULT_TODO_FILENAME: &str = "todo.txt";

/// Indicates how the `todo.txt` file was automatically discovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocationSource {
    EnvTodoFile(PathBuf),
    EnvTodoDir(PathBuf),
    PortableSibling(PathBuf),
    ConfigIni(PathBuf),
}

impl LocationSource {
    pub fn path(&self) -> &Path {
        match self {
            Self::EnvTodoFile(p)
            | Self::EnvTodoDir(p)
            | Self::PortableSibling(p)
            | Self::ConfigIni(p) => p.as_path(),
        }
    }
}

/// Environment and directory inputs used to resolve the active `todo.txt` path.
#[derive(Debug, Clone, Default)]
pub struct LocationContext {
    pub env_todo_file: Option<String>,
    pub env_todo_dir: Option<String>,
    pub exe_dir: Option<PathBuf>,
}

impl LocationContext {
    /// Captures the live environment (`TODO_FILE`, `TODO_DIR`, and executable directory).
    pub fn from_system() -> Self {
        let env_todo_file = env::var("TODO_FILE").ok().filter(|v| !v.trim().is_empty());
        let env_todo_dir = env::var("TODO_DIR").ok().filter(|v| !v.trim().is_empty());
        let exe_dir = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));

        Self {
            env_todo_file,
            env_todo_dir,
            exe_dir,
        }
    }
}

/// Automatically locates `todo.txt` using the system environment and executable directory.
pub fn resolve_todo_file() -> Option<LocationSource> {
    resolve_todo_file_with_context(&LocationContext::from_system())
}

/// Automatically locates `todo.txt` in strict priority order:
/// 1. `TODO_FILE` environment variable (if it points to an existing file)
/// 2. `TODO_DIR` environment variable (`<TODO_DIR>/todo.txt` if it exists)
/// 3. `todo.txt` next to the executable (portable / USB drive mode)
/// 4. `last_file` stored in `config.ini` next to the executable (if it exists)
///
/// Returns `None` if no file is found, signaling the UI to prompt via `File -> Open...`.
pub fn resolve_todo_file_with_context(ctx: &LocationContext) -> Option<LocationSource> {
    if let Some(ref raw_path) = ctx.env_todo_file {
        let candidate = PathBuf::from(raw_path.trim());
        if candidate.is_file() {
            return Some(LocationSource::EnvTodoFile(candidate));
        }
    }

    if let Some(ref raw_dir) = ctx.env_todo_dir {
        let candidate = PathBuf::from(raw_dir.trim()).join(DEFAULT_TODO_FILENAME);
        if candidate.is_file() {
            return Some(LocationSource::EnvTodoDir(candidate));
        }
    }

    if let Some(ref exe_dir) = ctx.exe_dir {
        let sibling = exe_dir.join(DEFAULT_TODO_FILENAME);
        if sibling.is_file() {
            return Some(LocationSource::PortableSibling(sibling));
        }

        let config_path = AppConfig::path_in_dir(exe_dir);
        if let Ok(config) = AppConfig::load(&config_path) {
            if let Some(last_file) = config.last_file {
                if last_file.is_file() {
                    return Some(LocationSource::ConfigIni(last_file));
                }
            }
        }
    }

    None
}

/// Persists the last opened `todo.txt` path into `config.ini` next to the executable,
/// preserving any other user preferences stored in `config.ini`.
pub fn save_last_opened_file(exe_dir: &Path, todo_path: &Path) -> io::Result<()> {
    let config_path = AppConfig::path_in_dir(exe_dir);
    let mut config = AppConfig::load(&config_path).unwrap_or_default();
    config.last_file = Some(todo_path.to_path_buf());
    config.save(&config_path)
}
