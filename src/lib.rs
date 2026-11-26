pub mod config;
pub mod date;
pub mod locator;
pub mod parser;
pub mod storage;
pub mod tray;
pub mod ui;

pub use config::AppConfig;
pub use locator::{
    resolve_todo_file, resolve_todo_file_with_context, save_last_opened_file, LocationContext,
    LocationSource,
};
pub use parser::{clean_text, Task};
pub use storage::{DocumentLine, LineEnding, TodoDocument};
