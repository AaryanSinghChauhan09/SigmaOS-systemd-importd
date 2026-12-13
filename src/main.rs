// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-importd — SigmaOS disk image import tool.
//!
//! Subcommands: detect, list-tar, check-tar, plan
//!
//! Env vars:
//!   SIGMAOS_LOG      tracing level (error/warn/info/debug/trace)
//!   SIGMAOS_TAR_BIN  tar binary override (default: tar)

use std::path::Path;
use std::process;

use systemd_importd::{check_tar_safety, detect_format, read_tar, suggest_action, DetectOutput};

fn usage() {
    eprintln!(
        "Usage: sigmaos-importd <subcommand> [args...]

Subcommands:
  detect [--json] <image-file>   Detect image format
  list-tar <tar-file>            List entries in a tar archive
  check-tar <tar-file>           Check tar for unsafe paths (exit 0=safe, 1=unsafe)
  plan <image-file> <target>     Suggest import action for image

Env:
  SIGMAOS_LOG      log level (error/warn/info/debug/trace)
  SIGMAOS_TAR_BIN  tar binary override
"
    );
}

fn cmd_detect(args: &[String]) -> i32 {
    let (json, file) = if args.first().map(|s| s.as_str()) == Some("--json") {
        (true, args.get(1))
    } else {
        (false, args.first())
    };

    let path = match file {
        Some(p) => Path::new(p),
        None => {
            eprintln!("detect: missing <image-file>");
            usage();
            return 2;
        }
    };

    match detect_format(path) {
        Ok(fmt) => {
            if json {
                let out = DetectOutput::from_format(&fmt, path);
                match serde_json::to_string(&out) {
                    Ok(s) => println!("{}", s),
                    Err(e) => {
                        eprintln!("detect: JSON serialisation error: {}", e);
                        return 1;
                    }
                }
            } else {
                let out = DetectOutput::from_format(&fmt, path);
                if let Some(c) = &out.compression {
                    println!("format: {} compression: {}", out.format, c);
                } else {
                    println!("format: {}", out.format);
                }
            }
            0
        }
        Err(e) => {
            eprintln!("detect: {}", e);
            1
        }
    }
}

fn cmd_list_tar(args: &[String]) -> i32 {
    let path = match args.first() {
        Some(p) => Path::new(p),
        None => {
            eprintln!("list-tar: missing <tar-file>");
            usage();
            return 2;
        }
    };

    match read_tar(path) {
        Ok(entries) => {
            for e in &entries {
                let kind = if e.is_dir() { "DIR" } else { "FILE" };
                let unsafe_marker = if e.unsafe_path { " UNSAFE" } else { "" };
                println!(
                    "{} {} {} mode={:o}{}",
                    e.name, kind, e.size, e.mode, unsafe_marker
                );
            }
            0
        }
        Err(e) => {
            eprintln!("list-tar: {}", e);
            1
        }
    }
}

fn cmd_check_tar(args: &[String]) -> i32 {
    let path = match args.first() {
        Some(p) => Path::new(p),
        None => {
            eprintln!("check-tar: missing <tar-file>");
            usage();
            return 2;
        }
    };

    match read_tar(path) {
        Ok(entries) => {
            let unsafe_entries = check_tar_safety(&entries);
            if unsafe_entries.is_empty() {
                0
            } else {
                for msg in &unsafe_entries {
                    // Extract just the path from "unsafe path: <name>"
                    let path_part = msg.strip_prefix("unsafe path: ").unwrap_or(msg);
                    eprintln!("{}", path_part);
                }
                1
            }
        }
        Err(e) => {
            eprintln!("check-tar: {}", e);
            1
        }
    }
}

fn cmd_plan(args: &[String]) -> i32 {
    let image = match args.first() {
        Some(p) => Path::new(p),
        None => {
            eprintln!("plan: missing <image-file>");
            usage();
            return 2;
        }
    };
    let target = match args.get(1) {
        Some(p) => Path::new(p),
        None => {
            eprintln!("plan: missing <target-path>");
            usage();
            return 2;
        }
    };

    match detect_format(image) {
        Ok(fmt) => {
            let action = suggest_action(&fmt, target);
            let action_str = format!("{:?}", action);
            tracing::info!(action = %action_str, "import plan");
            println!("{}", action_str);
            0
        }
        Err(e) => {
            eprintln!("plan: {}", e);
            1
        }
    }
}

fn main() {
    // Initialise tracing filtered by SIGMAOS_LOG env var.
    let filter = std::env::var("SIGMAOS_LOG").unwrap_or_else(|_| "warn".to_string());
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_new(&filter)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        usage();
        process::exit(2);
    }

    let subcommand = &args[1];
    let rest = &args[2..].to_vec();

    let code = match subcommand.as_str() {
        "detect" => cmd_detect(rest),
        "list-tar" => cmd_list_tar(rest),
        "check-tar" => cmd_check_tar(rest),
        "plan" => cmd_plan(rest),
        _ => {
            eprintln!("sigmaos-importd: unknown subcommand '{}'", subcommand);
            usage();
            2
        }
    };

    process::exit(code);
}
