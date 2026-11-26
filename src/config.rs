use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const CONFIG_FILENAME: &str = "config.ini";

/// Portable configuration stored in `config.ini` next to the executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub last_file: Option<PathBuf>,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            last_file: None,
            start_minimized: false,
            minimize_to_tray: true,
        }
    }
}

impl AppConfig {
    /// Returns the path to `config.ini` inside `exe_dir`.
    pub fn path_in_dir(exe_dir: &Path) -> PathBuf {
        exe_dir.join(CONFIG_FILENAME)
    }

    /// Loads `config.ini` from the given file path.
    /// Returns an empty default config if the file does not exist.
    pub fn load(config_path: &Path) -> io::Result<Self> {
        if !config_path.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(config_path)?;
        Ok(Self::parse(&content))
    }

    /// Saves `config.ini` to the given file path.
    pub fn save(&self, config_path: &Path) -> io::Result<()> {
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(config_path, self.serialize())
    }

    /// Parses INI text into `AppConfig`.
    pub fn parse(content: &str) -> Self {
        let mut config = Self::default();
        let mut current_section = String::new();

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                current_section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim().to_ascii_lowercase();
                let value = value.trim();
                if current_section.is_empty() || current_section == "general" {
                    match key.as_str() {
                        "last_file" if !value.is_empty() => {
                            config.last_file = Some(PathBuf::from(value));
                        }
                        "start_minimized" => {
                            config.start_minimized = parse_bool(value);
                        }
                        "minimize_to_tray" => {
                            config.minimize_to_tray = parse_bool(value);
                        }
                        _ => {}
                    }
                }
            }
        }

        config
    }

    /// Serializes `AppConfig` into standard INI format.
    pub fn serialize(&self) -> String {
        let mut out = String::from("[general]\n");
        if let Some(ref path) = self.last_file {
            out.push_str("last_file=");
            out.push_str(&path.to_string_lossy());
            out.push('\n');
        }
        out.push_str(&format!("start_minimized={}\n", self.start_minimized));
        out.push_str(&format!("minimize_to_tray={}\n", self.minimize_to_tray));
        out
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}
