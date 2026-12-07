// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-importd — disk image inspection & import planning.

use std::path::Path;
use std::process::ExitCode;
use systemd_importd as lib;

fn usage() -> ! {
    eprintln!("usage: sigmaos-importd <cmd> [args]");
    eprintln!("  detect <image>            detect image format");
    eprintln!("  entries <tar>             list tar entries");
    eprintln!("  check <tar>               verify tar path safety");
    eprintln!("  plan <image> <target>     suggest import action");
    std::process::exit(2);
}

fn fmt_format(f: &lib::ImageFormat) -> String {
    match f {
        lib::ImageFormat::Tar => "tar".into(),
        lib::ImageFormat::TarCompressed(c) => format!("tar+{}", c.cmd()),
        lib::ImageFormat::Cpio => "cpio".into(),
        lib::ImageFormat::CpioCompressed(c) => format!("cpio+{}", c.cmd()),
        lib::ImageFormat::RawDisk => "raw-disk".into(),
        lib::ImageFormat::Filesystem => "filesystem".into(),
        lib::ImageFormat::Unknown => "unknown".into(),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
    }
    match args[1].as_str() {
        "detect" if args.len() == 3 => match lib::detect_format(Path::new(&args[2])) {
            Ok(f) => {
                println!("{}", fmt_format(&f));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "entries" if args.len() == 3 => match lib::read_tar(Path::new(&args[2])) {
            Ok(entries) => {
                for e in entries {
                    let kind = if e.is_dir() {
                        "dir"
                    } else if e.typeflag == b'2' {
                        "link"
                    } else {
                        "file"
                    };
                    let flag = if e.unsafe_path { " !UNSAFE" } else { "" };
                    println!(
                        "{kind:5} {size:10} {mode:4o} {name}{flag}",
                        kind = kind,
                        size = e.size,
                        mode = e.mode,
                        name = e.name,
                        flag = flag
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "check" if args.len() == 3 => match lib::read_tar(Path::new(&args[2])) {
            Ok(entries) => {
                let problems = lib::check_tar_safety(&entries);
                if problems.is_empty() {
                    println!("safe: {} entries", entries.len());
                    ExitCode::SUCCESS
                } else {
                    for p in problems {
                        eprintln!("{p}");
                    }
                    ExitCode::FAILURE
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "plan" if args.len() == 4 => match lib::detect_format(Path::new(&args[2])) {
            Ok(f) => {
                let action = lib::suggest_action(&f, Path::new(&args[3]));
                println!("format: {}", fmt_format(&f));
                println!("action: {action:?}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        _ => usage(),
    }
}
