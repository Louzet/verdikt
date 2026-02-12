use std::process::Command;
use std::time::Instant;

use chrono::{DateTime, Utc};
use tracing::{info, warn};

/// Result of a wrapped job execution.
#[derive(Debug)]
pub struct ExecutionResult {
    pub command: String,
    pub exit_code: i32,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub duration_seconds: f64,
    pub stdout: String,
    pub stderr: String,
    pub log_size_bytes: usize,
    pub peak_memory_mb: Option<f64>,
    pub timed_out: bool,
}

/// Execute a command and capture all execution metadata.
///
/// This wraps cron commands to capture stdout, stderr, timing, exit code,
/// and resource usage for monitoring.
pub fn wrap_and_execute(
    command: &str,
    timeout_seconds: Option<u64>,
    working_directory: Option<&str>,
    env_vars: Option<&[(&str, &str)]>,
) -> ExecutionResult {
    let started_at = Utc::now();
    let start_instant = Instant::now();

    info!(command, "Job execution starting");

    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command);

    if let Some(cwd) = working_directory {
        cmd.current_dir(cwd);
    }
    if let Some(vars) = env_vars {
        for (key, value) in vars {
            cmd.env(key, value);
        }
    }

    let result = cmd.output();

    let finished_at = Utc::now();
    let duration = start_instant.elapsed().as_secs_f64();

    match result {
        Ok(output) => {
            let exit_code = output.status.code().unwrap_or(-1);

            let max_log_bytes: usize = 10 * 1024 * 1024; // 10MB

            let mut stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let mut stderr = String::from_utf8_lossy(&output.stderr).into_owned();

            if stdout.len() > max_log_bytes {
                stdout.truncate(max_log_bytes);
                stdout.push_str("\n... [truncated by Verdikt]");
            }
            if stderr.len() > max_log_bytes {
                stderr.truncate(max_log_bytes);
                stderr.push_str("\n... [truncated by Verdikt]");
            }

            let log_size = stdout.len() + stderr.len();

            info!(
                command,
                exit_code,
                duration_seconds = format!("{duration:.3}"),
                "Job execution completed"
            );

            ExecutionResult {
                command: command.to_string(),
                exit_code,
                started_at,
                finished_at,
                duration_seconds: (duration * 1000.0).round() / 1000.0,
                stdout,
                stderr,
                log_size_bytes: log_size,
                peak_memory_mb: None,
                timed_out: false,
            }
        }
        Err(e) => {
            warn!(command, error = %e, "Job execution failed");

            ExecutionResult {
                command: command.to_string(),
                exit_code: -2,
                started_at,
                finished_at,
                duration_seconds: (duration * 1000.0).round() / 1000.0,
                stdout: String::new(),
                stderr: format!("Verdikt wrapper error: {e}"),
                log_size_bytes: 0,
                peak_memory_mb: None,
                timed_out: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execute_simple_command() {
        let result = wrap_and_execute("echo hello", None, None, None);
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.stdout.trim(), "hello");
        assert!(!result.timed_out);
    }

    #[test]
    fn capture_exit_code() {
        let result = wrap_and_execute("exit 42", None, None, None);
        assert_eq!(result.exit_code, 42);
    }

    #[test]
    fn capture_stderr() {
        let result = wrap_and_execute("echo error >&2", None, None, None);
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.stderr.trim(), "error");
    }

    #[test]
    fn duration_is_positive() {
        let result = wrap_and_execute("sleep 0.1", None, None, None);
        assert!(result.duration_seconds > 0.0);
    }
}
