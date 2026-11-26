use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::parser::Task;

/// Preserves the original file's line ending style for Linux/Windows portability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// Represents a line in a `todo.txt` document, preserving blank lines intact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentLine {
    Task(Task),
    Blank(String),
}

/// Full in-memory representation of a `todo.txt` file on disk with lossless round-trip persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoDocument {
    pub path: PathBuf,
    pub line_ending: LineEnding,
    pub trailing_newline: bool,
    pub lines: Vec<DocumentLine>,
}

impl TodoDocument {
    /// Loads and parses a `todo.txt` file from disk.
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let content = fs::read_to_string(&path)?;
        Ok(Self::from_str(path, &content))
    }

    /// Parses a `todo.txt` document from a string while recording line endings and trailing newline.
    pub fn from_str(path: PathBuf, content: &str) -> Self {
        let line_ending = if content.contains("\r\n") {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        };
        let trailing_newline = content.ends_with('\n');

        let lines = content
            .lines()
            .map(|line| {
                if line.trim().is_empty() {
                    DocumentLine::Blank(line.to_string())
                } else {
                    DocumentLine::Task(Task::parse(line))
                }
            })
            .collect();

        Self {
            path,
            line_ending,
            trailing_newline,
            lines,
        }
    }

    /// Returns `(line_index, &Task)` for all non-blank task lines in file order.
    pub fn tasks(&self) -> Vec<(usize, &Task)> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(idx, line)| match line {
                DocumentLine::Task(task) => Some((idx, task)),
                DocumentLine::Blank(_) => None,
            })
            .collect()
    }

    /// Returns all unique `+Project` tags present in the document, sorted alphabetically.
    pub fn all_projects(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for (_, task) in self.tasks() {
            for p in &task.projects {
                set.insert(p.clone());
            }
        }
        set.into_iter().collect()
    }

    /// Returns all unique `@Context` tags present in the document, sorted alphabetically.
    pub fn all_contexts(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for (_, task) in self.tasks() {
            for c in &task.contexts {
                set.insert(c.clone());
            }
        }
        set.into_iter().collect()
    }

    /// Returns all unique `(A)`..`(Z)` priorities present in the document, sorted A..Z.
    pub fn all_priorities(&self) -> Vec<char> {
        let mut set = BTreeSet::new();
        for (_, task) in self.tasks() {
            if let Some(p) = task.priority {
                set.insert(p);
            }
        }
        set.into_iter().collect()
    }

    /// Appends a new todo.txt task line and persists immediately to disk.
    pub fn add_task(&mut self, raw_line: &str) -> io::Result<usize> {
        let cleaned = raw_line.trim();
        if cleaned.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Task line cannot be empty",
            ));
        }

        let task = Task::parse(cleaned);
        self.lines.push(DocumentLine::Task(task));
        let idx = self.lines.len() - 1;
        self.save()?;
        Ok(idx)
    }

    /// Moves all completed (`x `) tasks from `todo.txt` into `done.txt` in the same directory
    /// (standard todo.txt archive behavior), preserving all original metadata and line endings.
    /// Returns the number of archived tasks.
    pub fn archive_done_tasks(&mut self) -> io::Result<usize> {
        let mut archived_lines: Vec<String> = Vec::new();
        let mut remaining: Vec<DocumentLine> = Vec::with_capacity(self.lines.len());

        for line in self.lines.drain(..) {
            match line {
                DocumentLine::Task(task) if task.completed => {
                    archived_lines.push(task.to_raw_line().to_string());
                }
                other => remaining.push(other),
            }
        }

        self.lines = remaining;

        if archived_lines.is_empty() {
            return Ok(0);
        }

        let done_path = self
            .path
            .parent()
            .map(|p| p.join("done.txt"))
            .unwrap_or_else(|| PathBuf::from("done.txt"));

        let sep = self.line_ending.as_str();
        let needs_leading_newline = if done_path.exists() {
            let existing = fs::read(&done_path)?;
            !existing.is_empty() && !existing.ends_with(b"\n")
        } else {
            false
        };

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&done_path)?;

        if needs_leading_newline {
            file.write_all(sep.as_bytes())?;
        }
        for line in &archived_lines {
            file.write_all(line.as_bytes())?;
            file.write_all(sep.as_bytes())?;
        }
        file.flush()?;

        self.save()?;
        Ok(archived_lines.len())
    }

    /// Toggles the completion status of the task at `line_index` using today's date
    /// and immediately writes the updated document back to disk.
    pub fn toggle_task(&mut self, line_index: usize) -> io::Result<bool> {
        let new_state = match self.lines.get_mut(line_index) {
            Some(DocumentLine::Task(task)) => {
                task.toggle_completed();
                task.completed
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("No task found at line index {}", line_index),
                ));
            }
        };

        self.save()?;
        Ok(new_state)
    }

    /// Toggles the completion status of the task at `line_index` with an explicit date
    /// (`YYYY-MM-DD`) and immediately writes the updated document back to disk.
    pub fn toggle_task_with_date(&mut self, line_index: usize, date: &str) -> io::Result<bool> {
        let new_state = match self.lines.get_mut(line_index) {
            Some(DocumentLine::Task(task)) => {
                task.toggle_completed_with_date(date);
                task.completed
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("No task found at line index {}", line_index),
                ));
            }
        };

        self.save()?;
        Ok(new_state)
    }

    /// Serializes the document back to its exact text representation.
    pub fn serialize(&self) -> String {
        if self.lines.is_empty() {
            return String::new();
        }

        let sep = self.line_ending.as_str();
        let mut out = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                out.push_str(sep);
            }
            match line {
                DocumentLine::Task(task) => out.push_str(task.to_raw_line()),
                DocumentLine::Blank(raw) => out.push_str(raw),
            }
        }
        if self.trailing_newline {
            out.push_str(sep);
        }
        out
    }

    /// Persists the document to disk atomically (write to sibling temp file, then rename).
    pub fn save(&self) -> io::Result<()> {
        let serialized = self.serialize();
        let tmp_path = temp_path_for(&self.path);

        fs::write(&tmp_path, serialized.as_bytes())?;

        match fs::rename(&tmp_path, &self.path) {
            Ok(()) => Ok(()),
            Err(_) => {
                // Fallback for filesystems/platforms where rename over an existing file fails.
                let write_res = fs::write(&self.path, serialized.as_bytes());
                let _ = fs::remove_file(&tmp_path);
                write_res
            }
        }
    }
}

fn temp_path_for(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "todo.txt".to_string());
    let tmp_name = format!(".{}.nettodo.tmp", file_name);
    match target.parent() {
        Some(parent) => parent.join(tmp_name),
        None => PathBuf::from(tmp_name),
    }
}
