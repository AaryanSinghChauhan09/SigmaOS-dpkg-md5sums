#![forbid(unsafe_code)]
//! dpkg-md5sums — generate and verify DEBIAN/md5sums for a package tree.

use sigmaos_dpkg_md5sums::{
    check, check_summary, generate, generate_excluding, parse_md5sums, render_check, write_entries,
    CheckStatus,
};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!("usage: dpkg-md5sums [-c|--check] [-e PATTERN]... [-o FILE] [FILE|DIR...]");
    eprintln!("Generate mode: scans DIR(s) (default: .) and prints an md5sums");
    eprintln!("file listing every regular file except those under DEBIAN/.");
    eprintln!("Check mode (-c): verifies files listed in the md5sums file(s)");
    eprintln!("given as arguments (or stdin with '-'), relative to the cwd.");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut excludes: Vec<String> = Vec::new();
    let mut check_mode = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" | "--output" => out = Some(PathBuf::from(args.next().unwrap_or_else(|| usage()))),
            "-e" | "--exclude" => excludes.push(args.next().unwrap_or_else(|| usage())),
            "-c" | "--check" => check_mode = true,
            "-h" | "--help" => usage(),
            s if s.starts_with('-') && s != "-" => usage(),
            s => roots.push(PathBuf::from(s)),
        }
    }

    if check_mode {
        return run_check(&roots);
    }

    if roots.is_empty() {
        roots.push(PathBuf::from("."));
    }
    let gen = if excludes.is_empty() {
        generate(&roots)
    } else {
        generate_excluding(&roots, &excludes)
    };
    match gen.and_then(|e| write_entries(&e, out.as_deref())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dpkg-md5sums: {}", e);
            ExitCode::FAILURE
        }
    }
}

/// `-c` mode: read md5sums files (or stdin for `-`), verify each entry
/// against the current directory, print per-file results and a summary.
/// Exit status is FAILURE if any check failed — matching md5sum -c.
fn run_check(files: &[PathBuf]) -> ExitCode {
    if files.is_empty() {
        // default: read md5sums from stdin
        let mut buf = String::new();
        if std::io::stdin().read_to_string(&mut buf).is_err() {
            eprintln!("dpkg-md5sums: failed to read stdin");
            return ExitCode::FAILURE;
        }
        return finish_check(&buf);
    }
    let mut all_bad = false;
    for f in files {
        let text = if f.as_os_str() == "-" {
            let mut buf = String::new();
            match std::io::stdin().read_to_string(&mut buf) {
                Ok(_) => buf,
                Err(e) => {
                    eprintln!("dpkg-md5sums: {}: {}", f.display(), e);
                    return ExitCode::FAILURE;
                }
            }
        } else {
            match std::fs::read_to_string(f) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("dpkg-md5sums: {}: {}", f.display(), e);
                    return ExitCode::FAILURE;
                }
            }
        };
        if finish_check(&text) == ExitCode::FAILURE {
            all_bad = true;
        }
    }
    if all_bad {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn finish_check(text: &str) -> ExitCode {
    let entries = parse_md5sums(text);
    if entries.is_empty() {
        eprintln!("dpkg-md5sums: no properly formatted MD5 checksum lines found");
        return ExitCode::FAILURE;
    }
    let root = PathBuf::from(".");
    let results = check(&root, &entries);
    print!("{}", render_check(&results));
    print!("{}", check_summary(&results));
    if results.iter().any(|r| r.status != CheckStatus::Ok) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
