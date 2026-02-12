use std::path::Path;
use std::process::Command;

use tracing::info;

/// A single cron job entry.
#[derive(Debug, Clone)]
pub struct CronEntry {
    pub schedule: String,
    pub command: String,
    pub user: Option<String>,
    pub comment: Option<String>,
    pub is_active: bool,
    pub source_file: Option<String>,
    pub line_number: Option<usize>,
}

/// Result of parsing crontab file(s).
#[derive(Debug, Default)]
pub struct CrontabParseResult {
    pub entries: Vec<CronEntry>,
    pub errors: Vec<String>,
    pub source: String,
}

/// Predefined cron schedule shortcuts.
const PREDEFINED: &[(&str, &str)] = &[
    ("@yearly", "0 0 1 1 *"),
    ("@annually", "0 0 1 1 *"),
    ("@monthly", "0 0 1 * *"),
    ("@weekly", "0 0 * * 0"),
    ("@daily", "0 0 * * *"),
    ("@midnight", "0 0 * * *"),
    ("@hourly", "0 * * * *"),
];

/// Parse a single crontab line.
fn parse_line(line: &str, line_number: usize) -> Option<CronEntry> {
    let trimmed = line.trim();

    if trimmed.is_empty() {
        return None;
    }

    // Skip pure comments that aren't commented-out cron entries
    if trimmed.starts_with('#') {
        return None;
    }

    // Skip variable assignments
    if trimmed.contains('=') && !trimmed.starts_with('/') && !trimmed.starts_with('*') {
        let before_eq = trimmed.split('=').next().unwrap_or("");
        if before_eq.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
    }

    // Extract inline comment
    let (working, comment) = if let Some(idx) = trimmed.find(" #") {
        (&trimmed[..idx], Some(trimmed[idx + 2..].trim().to_string()))
    } else {
        (trimmed, None)
    };

    // Check for predefined schedules
    for &(keyword, schedule) in PREDEFINED {
        if working.starts_with(keyword) {
            let command = working[keyword.len()..].trim().to_string();
            if !command.is_empty() {
                return Some(CronEntry {
                    schedule: schedule.to_string(),
                    command,
                    user: None,
                    comment,
                    is_active: true,
                    source_file: None,
                    line_number: Some(line_number),
                });
            }
        }
    }

    // Standard 5-field cron expression
    let parts: Vec<&str> = working.splitn(6, char::is_whitespace).collect();
    if parts.len() >= 6 {
        // Validate each of the 5 schedule fields (basic check)
        let schedule_valid = parts[..5].iter().all(|p| {
            !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || "*/,-".contains(c))
        });

        if schedule_valid {
            let schedule = parts[..5].join(" ");
            let command = parts[5..].join(" ").trim().to_string();
            return Some(CronEntry {
                schedule,
                command,
                user: None,
                comment,
                is_active: true,
                source_file: None,
                line_number: Some(line_number),
            });
        }
    }

    None
}

/// Parse crontab content string.
pub fn parse_crontab_content(content: &str, source: &str) -> CrontabParseResult {
    let mut result = CrontabParseResult {
        source: source.to_string(),
        ..Default::default()
    };

    let mut pending_comment: Option<String> = None;

    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();

        // Track comment blocks as descriptions
        if trimmed.starts_with('#') && !trimmed.is_empty() {
            let comment_text = trimmed.trim_start_matches('#').trim().to_string();
            if !comment_text.is_empty() {
                pending_comment = Some(comment_text);
            }
            continue;
        }

        match parse_line(line, i + 1) {
            Some(mut entry) => {
                entry.source_file = Some(source.to_string());
                if entry.comment.is_none() {
                    entry.comment = pending_comment.take();
                } else {
                    pending_comment = None;
                }
                result.entries.push(entry);
            }
            None => {
                pending_comment = None;
            }
        }
    }

    result
}

/// Read system crontab for current or specified user.
pub fn read_system_crontab(user: Option<&str>) -> CrontabParseResult {
    let mut cmd = Command::new("crontab");
    cmd.arg("-l");
    if let Some(u) = user {
        cmd.arg("-u").arg(u);
    }

    let source = format!("crontab (user: {})", user.unwrap_or("current"));

    match cmd.output() {
        Ok(output) => {
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if stderr.to_lowercase().contains("no crontab for") {
                    return CrontabParseResult {
                        source,
                        ..Default::default()
                    };
                }
                return CrontabParseResult {
                    errors: vec![format!("crontab -l failed: {}", stderr.trim())],
                    source,
                    ..Default::default()
                };
            }
            let content = String::from_utf8_lossy(&output.stdout);
            let mut result = parse_crontab_content(&content, &source);
            if let Some(u) = user {
                for entry in &mut result.entries {
                    entry.user = Some(u.to_string());
                }
            }
            result
        }
        Err(e) => CrontabParseResult {
            errors: vec![format!("crontab command failed: {e}")],
            source,
            ..Default::default()
        },
    }
}

/// Read and parse a crontab-format file.
pub fn read_crontab_file(path: &Path) -> CrontabParseResult {
    let source = path.display().to_string();
    match std::fs::read_to_string(path) {
        Ok(content) => parse_crontab_content(&content, &source),
        Err(e) => CrontabParseResult {
            errors: vec![format!("Failed to read {source}: {e}")],
            source,
            ..Default::default()
        },
    }
}

/// Parse a YAML cron configuration file (Verdikt format).
pub fn read_cron_yaml(path: &Path) -> CrontabParseResult {
    let source = path.display().to_string();
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            return CrontabParseResult {
                errors: vec![format!("Failed to read: {e}")],
                source,
                ..Default::default()
            };
        }
    };

    // Simple YAML parsing without heavy dependency — parse key: "value" lines
    let mut result = CrontabParseResult {
        source,
        ..Default::default()
    };

    let mut current_name: Option<String> = None;
    let mut current_schedule: Option<String> = None;
    let mut current_command: Option<String> = None;
    let mut current_user: Option<String> = None;

    let flush = |entries: &mut Vec<CronEntry>,
                 name: &mut Option<String>,
                 schedule: &mut Option<String>,
                 command: &mut Option<String>,
                 user: &mut Option<String>,
                 src: &str| {
        if let (Some(sched), Some(cmd)) = (schedule.take(), command.take()) {
            entries.push(CronEntry {
                schedule: sched,
                command: cmd,
                user: user.take(),
                comment: name.take(),
                is_active: true,
                source_file: Some(src.to_string()),
                line_number: None,
            });
        } else {
            *name = None;
            *schedule = None;
            *command = None;
            *user = None;
        }
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("- name:") || trimmed.starts_with("- schedule:") {
            // Flush previous entry
            flush(
                &mut result.entries,
                &mut current_name,
                &mut current_schedule,
                &mut current_command,
                &mut current_user,
                &result.source,
            );
        }

        let extract_value = |prefix: &str| -> Option<String> {
            trimmed
                .strip_prefix(prefix)
                .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
        };

        if let Some(v) = extract_value("- name:").or_else(|| extract_value("name:")) {
            current_name = Some(v);
        } else if let Some(v) = extract_value("schedule:") {
            current_schedule = Some(v);
        } else if let Some(v) = extract_value("command:") {
            current_command = Some(v);
        } else if let Some(v) = extract_value("user:") {
            current_user = Some(v);
        }
    }

    // Flush last entry
    flush(
        &mut result.entries,
        &mut current_name,
        &mut current_schedule,
        &mut current_command,
        &mut current_user,
        &result.source,
    );

    result
}

/// Parse a JSON cron configuration file (Verdikt format).
pub fn read_cron_json(path: &Path) -> CrontabParseResult {
    let source = path.display().to_string();
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            return CrontabParseResult {
                errors: vec![format!("Failed to read: {e}")],
                source,
                ..Default::default()
            };
        }
    };

    let value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            return CrontabParseResult {
                errors: vec![format!("Invalid JSON: {e}")],
                source,
                ..Default::default()
            };
        }
    };

    let mut result = CrontabParseResult {
        source: source.clone(),
        ..Default::default()
    };

    let jobs = if let Some(arr) = value.as_array() {
        arr.clone()
    } else if let Some(obj) = value.as_object() {
        obj.get("jobs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
    } else {
        return result;
    };

    for job in &jobs {
        let schedule = job.get("schedule").and_then(|v| v.as_str());
        let command = job.get("command").and_then(|v| v.as_str());

        if let (Some(sched), Some(cmd)) = (schedule, command) {
            result.entries.push(CronEntry {
                schedule: sched.to_string(),
                command: cmd.to_string(),
                user: job.get("user").and_then(|v| v.as_str()).map(String::from),
                comment: job
                    .get("name")
                    .or_else(|| job.get("description"))
                    .and_then(|v| v.as_str())
                    .map(String::from),
                is_active: true,
                source_file: Some(source.clone()),
                line_number: None,
            });
        }
    }

    result
}

/// Discover and parse all crontab sources on the system.
pub fn discover_all_crontabs() -> Vec<CrontabParseResult> {
    let mut results = vec![];

    // Current user's crontab
    results.push(read_system_crontab(None));

    // System cron directories
    let cron_dirs = [
        "/etc/cron.d",
        "/etc/cron.daily",
        "/etc/cron.hourly",
        "/etc/cron.weekly",
        "/etc/cron.monthly",
    ];

    for dir in &cron_dirs {
        let dir_path = Path::new(dir);
        if dir_path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(dir_path) {
                let mut files: Vec<_> = entries.filter_map(|e| e.ok()).collect();
                files.sort_by_key(|e| e.file_name());
                for entry in files {
                    let path = entry.path();
                    if path.is_file()
                        && !path
                            .file_name()
                            .map(|n| n.to_string_lossy().starts_with('.'))
                            .unwrap_or(true)
                    {
                        results.push(read_crontab_file(&path));
                    }
                }
            }
        }
    }

    // System crontab
    let system_crontab = Path::new("/etc/crontab");
    if system_crontab.exists() {
        results.push(read_crontab_file(system_crontab));
    }

    let total_jobs: usize = results.iter().map(|r| r.entries.len()).sum();
    info!(
        sources = results.len(),
        total_jobs, "Crontab discovery complete"
    );

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_standard_cron_line() {
        let entry = parse_line("0 * * * * /usr/bin/backup.sh", 1).unwrap();
        assert_eq!(entry.schedule, "0 * * * *");
        assert_eq!(entry.command, "/usr/bin/backup.sh");
        assert!(entry.is_active);
    }

    #[test]
    fn parse_predefined_schedule() {
        let entry = parse_line("@daily /usr/bin/cleanup.sh", 1).unwrap();
        assert_eq!(entry.schedule, "0 0 * * *");
        assert_eq!(entry.command, "/usr/bin/cleanup.sh");
    }

    #[test]
    fn skip_empty_lines() {
        assert!(parse_line("", 1).is_none());
        assert!(parse_line("   ", 1).is_none());
    }

    #[test]
    fn skip_comments() {
        assert!(parse_line("# This is a comment", 1).is_none());
    }

    #[test]
    fn skip_variable_assignments() {
        assert!(parse_line("SHELL=/bin/bash", 1).is_none());
        assert!(parse_line("PATH=/usr/bin:/usr/local/bin", 1).is_none());
    }

    #[test]
    fn parse_inline_comment() {
        let entry = parse_line("0 2 * * * /usr/bin/backup.sh # nightly backup", 1).unwrap();
        assert_eq!(entry.comment.as_deref(), Some("nightly backup"));
    }

    #[test]
    fn parse_full_content() {
        let content = r#"
# System backups
0 2 * * * /usr/bin/backup.sh
# Cleanup temp files
30 3 * * 0 /usr/bin/cleanup.sh
MAILTO=admin@example.com
@hourly /usr/bin/health-check.sh
"#;
        let result = parse_crontab_content(content, "test");
        assert_eq!(result.entries.len(), 3);
        assert_eq!(result.entries[0].comment.as_deref(), Some("System backups"));
        assert_eq!(result.entries[2].schedule, "0 * * * *");
    }
}
