use crate::date::{is_valid_date, today_utc};

/// Represents a single parsed todo.txt task line while retaining the exact raw line
/// so toggling completion never loses any metadata, spacing, or special tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub raw: String,
    pub completed: bool,
    pub completion_date: Option<String>,
    pub priority: Option<char>,
    pub creation_date: Option<String>,
    pub description: String,
    pub contexts: Vec<String>,
    pub projects: Vec<String>,
    pub metadata: Vec<(String, String)>,
}

impl Task {
    /// Parses a single todo.txt line according to the official todo.txt format.
    ///
    /// Also supports priorities preserved after completion markers
    /// (e.g. `x 2026-11-26 (A) 2026-11-20 Task +Proj @Ctx due:2026-12-01`)
    /// so that toggling completion round-trips losslessly.
    pub fn parse(line: &str) -> Self {
        let mut rest = line;
        let mut completed = false;
        let mut completion_date = None;
        let mut priority = None;
        let mut creation_date = None;

        if let Some(after_x) = rest.strip_prefix("x ") {
            completed = true;
            rest = after_x;

            if let Some((date_tok, remainder)) = take_date_prefix(rest) {
                completion_date = Some(date_tok.to_string());
                rest = remainder;
            }

            if let Some((prio, remainder)) = take_priority_prefix(rest) {
                priority = Some(prio);
                rest = remainder;
            }

            if let Some((date_tok, remainder)) = take_date_prefix(rest) {
                creation_date = Some(date_tok.to_string());
                rest = remainder;
            }
        } else {
            if let Some((prio, remainder)) = take_priority_prefix(rest) {
                priority = Some(prio);
                rest = remainder;
            }

            if let Some((date_tok, remainder)) = take_date_prefix(rest) {
                creation_date = Some(date_tok.to_string());
                rest = remainder;
            }
        }

        let description = rest.to_string();
        let mut contexts = Vec::new();
        let mut projects = Vec::new();
        let mut metadata = Vec::new();

        for token in description.split_whitespace() {
            if is_context_token(token) {
                if !contexts.iter().any(|c| c == token) {
                    contexts.push(token.to_string());
                }
            } else if is_project_token(token) {
                if !projects.iter().any(|p| p == token) {
                    projects.push(token.to_string());
                }
            } else if let Some((k, v)) = parse_metadata_token(token) {
                metadata.push((k.to_string(), v.to_string()));
            }
        }

        Self {
            raw: line.to_string(),
            completed,
            completion_date,
            priority,
            creation_date,
            description,
            contexts,
            projects,
            metadata,
        }
    }

    /// "Cinematic Cleanup" (`CleanText`):
    /// Returns only the human-readable description of the task, stripping the `x` marker,
    /// header dates, priority `(A)`, projects `+Project`, contexts `@Context`, and `key:value` tags.
    pub fn clean_text(&self) -> String {
        let mut parts = Vec::new();
        for token in self.description.split_whitespace() {
            if is_context_token(token)
                || is_project_token(token)
                || parse_metadata_token(token).is_some()
            {
                continue;
            }
            parts.push(token);
        }
        parts.join(" ")
    }

    /// Returns the first value matching a `key:value` metadata tag, if present.
    pub fn metadata_value(&self, key: &str) -> Option<&str> {
        self.metadata
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Returns true if the task contains the given `@Context` tag (case-insensitive).
    pub fn has_context_ignore_case(&self, context: &str) -> bool {
        self.contexts
            .iter()
            .any(|c| c.eq_ignore_ascii_case(context))
    }

    /// Returns true if the task contains the given `+Project` tag (case-insensitive).
    pub fn has_project_ignore_case(&self, project: &str) -> bool {
        self.projects
            .iter()
            .any(|p| p.eq_ignore_ascii_case(project))
    }

    /// Returns true if this task belongs to the Cinematic View (`@NextActions`, case-insensitive).
    pub fn is_next_action(&self) -> bool {
        self.has_context_ignore_case("@NextActions")
    }

    /// Returns true if this task belongs to the `SHOPPING LIST:` footer (`@Shopping` or `+Shopping`).
    pub fn is_shopping_item(&self) -> bool {
        self.has_context_ignore_case("@Shopping") || self.has_project_ignore_case("+Shopping")
    }

    /// Toggles the completion state using today's UTC date (`YYYY-MM-DD`),
    /// preserving all original metadata, priority, creation date, projects, contexts, and spacing.
    pub fn toggle_completed(&mut self) {
        let today = today_utc();
        self.toggle_completed_with_date(&today);
    }

    /// Toggles the completion state using an explicit completion date (`YYYY-MM-DD`).
    ///
    /// - Incomplete -> Complete: prepends `x YYYY-MM-DD ` (or `x ` if date is empty) to `raw`.
    /// - Complete -> Incomplete: strips `x ` and the leading completion date (if any) from `raw`.
    pub fn toggle_completed_with_date(&mut self, date: &str) {
        let new_raw = if self.completed {
            strip_completion_prefix(&self.raw)
        } else if date.is_empty() {
            format!("x {}", self.raw)
        } else {
            format!("x {} {}", date, self.raw)
        };

        *self = Self::parse(&new_raw);
    }

    /// Returns the exact raw todo.txt line for serialization.
    pub fn to_raw_line(&self) -> &str {
        &self.raw
    }
}

/// Convenience function for "Cinematic Cleanup" (`CleanText`) directly from a raw todo.txt line.
pub fn clean_text(line: &str) -> String {
    Task::parse(line).clean_text()
}

fn take_priority_prefix(input: &str) -> Option<(char, &str)> {
    let bytes = input.as_bytes();
    if bytes.len() >= 4
        && bytes[0] == b'('
        && bytes[1].is_ascii_uppercase()
        && bytes[2] == b')'
        && bytes[3] == b' '
    {
        Some((bytes[1] as char, &input[4..]))
    } else {
        None
    }
}

fn take_date_prefix(input: &str) -> Option<(&str, &str)> {
    if input.len() < 10 || !input.is_char_boundary(10) {
        return None;
    }
    let candidate = &input[..10];
    if !is_valid_date(candidate) {
        return None;
    }
    if input.len() == 10 {
        Some((candidate, ""))
    } else if input.as_bytes()[10] == b' ' {
        Some((candidate, &input[11..]))
    } else {
        None
    }
}

fn strip_completion_prefix(raw: &str) -> String {
    let after_x = match raw.strip_prefix("x ") {
        Some(rest) => rest,
        None => return raw.to_string(),
    };

    if let Some((_, remainder)) = take_date_prefix(after_x) {
        remainder.to_string()
    } else {
        after_x.to_string()
    }
}

fn is_context_token(token: &str) -> bool {
    token.starts_with('@') && token.len() > 1
}

fn is_project_token(token: &str) -> bool {
    token.starts_with('+') && token.len() > 1
}

/// Parses a todo.txt `key:value` metadata token while excluding URLs (`https://...`)
/// and clock times (`20:30`).
fn parse_metadata_token(token: &str) -> Option<(&str, &str)> {
    if token.contains("://") {
        return None;
    }

    let (key, value) = token.split_once(':')?;
    if key.is_empty() || value.is_empty() || value.contains(':') {
        return None;
    }

    let mut key_chars = key.chars();
    let first = key_chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !key_chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return None;
    }

    Some((key, value))
}
