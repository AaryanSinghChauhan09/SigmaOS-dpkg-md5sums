#![forbid(unsafe_code)]
//! dpkg-md5sums — generate DEBIAN/md5sums for a package tree.

use sigmaos_dpkg_md5sums::{generate, write_entries};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!("usage: dpkg-md5sums [-o FILE] [DIR...]");
    eprintln!("Scans DIR(s) (default: .) and prints an md5sums file listing");
    eprintln!("every regular file except those under DEBIAN/.");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" | "--output" => out = Some(PathBuf::from(args.next().unwrap_or_else(|| usage()))),
            "-h" | "--help" => usage(),
            s if s.starts_with('-') => usage(),
            s => roots.push(PathBuf::from(s)),
        }
    }
    if roots.is_empty() {
        roots.push(PathBuf::from("."));
    }
    match generate(&roots).and_then(|e| write_entries(&e, out.as_deref())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dpkg-md5sums: {}", e);
            ExitCode::FAILURE
        }
    }
}
