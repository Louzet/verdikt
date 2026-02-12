use clap::{Parser, Subcommand};
use std::path::PathBuf;

mod config;
mod crontab_parser;
mod heartbeat;
mod job_wrapper;

use crontab_parser::{discover_all_crontabs, read_cron_json, read_cron_yaml, read_crontab_file};

#[derive(Parser)]
#[command(name = "verdikt-agent", version, about = "Verdikt Agent — Cron monitoring agent")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the Verdikt agent daemon
    Start {
        /// Verdikt API URL
        #[arg(long, env = "VERDIKT_AGENT_API_URL")]
        api_url: Option<String>,

        /// API key for authentication
        #[arg(long, env = "VERDIKT_AGENT_API_KEY")]
        api_key: Option<String>,

        /// Heartbeat interval in seconds
        #[arg(long, default_value = "60")]
        interval: u64,
    },

    /// Discover all cron jobs on this system
    Discover,

    /// Parse a cron configuration file
    Parse {
        /// Path to crontab or cron config file
        file: PathBuf,

        /// File format: auto, crontab, yaml, json
        #[arg(long, default_value = "auto")]
        format: String,
    },

    /// Initialize a cron config from existing crontab
    Init {
        /// Output file path
        #[arg(long, default_value = "verdikt-cron.yaml")]
        output: PathBuf,
    },

    /// Execute a command through the Verdikt wrapper (testing)
    Run {
        /// Command to execute
        command: String,

        /// Timeout in seconds
        #[arg(long)]
        timeout: Option<u64>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "verdikt_agent=info".into()),
        )
        .init();

    let _ = dotenvy::dotenv();
    let cli = Cli::parse();

    match cli.command {
        Commands::Start {
            api_url,
            api_key,
            interval,
        } => cmd_start(api_url, api_key, interval).await?,

        Commands::Discover => cmd_discover(),

        Commands::Parse { file, format } => cmd_parse(&file, &format),

        Commands::Init { output } => cmd_init(&output),

        Commands::Run { command, timeout } => cmd_run(&command, timeout),
    }

    Ok(())
}

async fn cmd_start(
    api_url: Option<String>,
    api_key: Option<String>,
    interval: u64,
) -> anyhow::Result<()> {
    let cfg = config::AgentConfig {
        api_url: api_url.unwrap_or_else(|| "https://api.verdikt.io".into()),
        api_key: api_key.unwrap_or_default(),
        heartbeat_interval_seconds: interval,
    };

    if cfg.api_key.is_empty() {
        anyhow::bail!("API key is required. Set VERDIKT_AGENT_API_KEY or use --api-key");
    }

    println!("Starting Verdikt agent...");
    println!("  API: {}", cfg.api_url);
    println!("  Heartbeat interval: {}s", cfg.heartbeat_interval_seconds);

    let service = heartbeat::HeartbeatService::new(cfg);
    service.run().await
}

fn cmd_discover() {
    println!("Discovering cron jobs...\n");
    let results = discover_all_crontabs();

    let mut table = comfy_table::Table::new();
    table.set_header(["Schedule", "Command", "User", "Source", "Active"]);

    let mut total = 0usize;
    for result in &results {
        for entry in &result.entries {
            let cmd_display = if entry.command.len() > 80 {
                format!("{}...", &entry.command[..80])
            } else {
                entry.command.clone()
            };
            table.add_row([
                &entry.schedule,
                &cmd_display,
                entry.user.as_deref().unwrap_or("-"),
                entry.source_file.as_deref().unwrap_or(&result.source),
                if entry.is_active { "yes" } else { "no" },
            ]);
            total += 1;
        }
        for err in &result.errors {
            eprintln!("  Warning: {err}");
        }
    }

    println!("{table}");
    println!("\nTotal: {total} cron jobs found");
}

fn cmd_parse(file: &PathBuf, format: &str) {
    if !file.exists() {
        eprintln!("File not found: {}", file.display());
        std::process::exit(1);
    }

    let fmt = if format == "auto" {
        match file.extension().and_then(|e| e.to_str()) {
            Some("yml" | "yaml") => "yaml",
            Some("json") => "json",
            _ => "crontab",
        }
    } else {
        format
    };

    let result = match fmt {
        "yaml" => read_cron_yaml(file),
        "json" => read_cron_json(file),
        _ => read_crontab_file(file),
    };

    for err in &result.errors {
        eprintln!("Error: {err}");
    }

    let mut table = comfy_table::Table::new();
    table.set_header(["Schedule", "Command", "Comment"]);

    for entry in &result.entries {
        table.add_row([
            &entry.schedule,
            &entry.command,
            entry.comment.as_deref().unwrap_or("-"),
        ]);
    }

    println!("{table}");
    println!("\n{} jobs parsed", result.entries.len());
}

fn cmd_init(output: &PathBuf) {
    let result = crontab_parser::read_system_crontab(None);

    if result.entries.is_empty() {
        println!("No cron jobs found in current user's crontab.");
        println!("Creating empty configuration file...");
    }

    let mut lines = vec![
        "# Verdikt Cron Configuration".to_string(),
        "# Generated from system crontab".to_string(),
        String::new(),
        "jobs:".to_string(),
    ];

    if result.entries.is_empty() {
        lines.push("  # Add your cron jobs here:".into());
        lines.push("  # - name: \"My backup job\"".into());
        lines.push("  #   schedule: \"0 2 * * *\"".into());
        lines.push("  #   command: \"/usr/local/bin/backup.sh\"".into());
    } else {
        for entry in &result.entries {
            let name = entry
                .comment
                .as_deref()
                .unwrap_or_else(|| entry.command.split('/').last().unwrap_or(&entry.command));
            lines.push(format!("  - name: \"{name}\""));
            lines.push(format!("    schedule: \"{}\"", entry.schedule));
            lines.push(format!("    command: \"{}\"", entry.command));
            if let Some(user) = &entry.user {
                lines.push(format!("    user: \"{user}\""));
            }
            lines.push(String::new());
        }
    }

    std::fs::write(output, lines.join("\n") + "\n").expect("Failed to write file");
    println!(
        "Created {} with {} jobs",
        output.display(),
        result.entries.len()
    );
}

fn cmd_run(command: &str, timeout: Option<u64>) {
    let result = job_wrapper::wrap_and_execute(command, timeout, None, None);

    println!("\nExecution Result:");
    println!("  Exit code: {}", result.exit_code);
    println!("  Duration: {:.3}s", result.duration_seconds);
    println!("  Log size: {} bytes", result.log_size_bytes);
    if let Some(mem) = result.peak_memory_mb {
        println!("  Peak memory: {mem:.1} MB");
    }

    if !result.stdout.is_empty() {
        println!("\n--- stdout ---");
        println!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprintln!("\n--- stderr ---");
        eprintln!("{}", result.stderr);
    }
}
