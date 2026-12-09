#![forbid(unsafe_code)]
//! dpkg-md5sums — generate a Debian `md5sums` control file from a
//! package-content tree.
//!
//! Semantics follow dpkg-dev's `dpkg-md5sums`: scan the given directory
//! trees (default `.`), emit one `<md5>  <path>` line per regular file
//! (two spaces, coreutils md5sum format), paths relative to the scan
//! root without a leading `./`, and `DEBIAN` directories are always
//! skipped. Symlinks, device nodes and other non-regular files are not
//! listed.

use md5::{Digest, Md5};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// One entry of a generated md5sums file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md5Entry {
    /// Lowercase hex MD5 digest.
    pub digest: String,
    /// Path relative to the scan root, `/`-separated, no `./` prefix.
    pub path: String,
}

impl Md5Entry {
    /// Render as an md5sums line: `digest` + two spaces + `path`.
    pub fn render(&self) -> String {
        format!("{}  {}", self.digest, self.path)
    }
}

/// Lowercase hex MD5 of a file's contents.
pub fn md5_file(path: &Path) -> io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Md5::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// True when any component of `rel` (relative path) is `DEBIAN`.
fn under_debian(rel: &Path) -> bool {
    rel.components().any(|c| c.as_os_str() == "DEBIAN")
}

/// Recursively collect regular files under `root`, skipping `DEBIAN`
/// directories, returning `(relative-path, absolute-path)` pairs sorted
/// by relative path.
fn collect_files(root: &Path) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut entries: Vec<_> = fs::read_dir(&dir)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let ft = e.file_type()?;
            if ft.is_dir() {
                if e.file_name() == "DEBIAN" {
                    continue;
                }
                stack.push(p);
            } else if ft.is_file() {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_path_buf();
                if !under_debian(&rel) {
                    out.push((rel, p));
                }
            }
            // symlinks and special files are skipped, matching dpkg.
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Generate md5sums entries for `roots` (each a directory to scan).
/// Relative paths in the output are relative to each root; if several
/// roots are given their paths may collide — callers should scan one
/// package tree at a time, as dpkg-md5sums is normally invoked.
pub fn generate(roots: &[PathBuf]) -> io::Result<Vec<Md5Entry>> {
    let mut entries = Vec::new();
    for root in roots {
        for (rel, abs) in collect_files(root)? {
            let rel_str = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            entries.push(Md5Entry {
                digest: md5_file(&abs)?,
                path: rel_str,
            });
        }
    }
    Ok(entries)
}

/// Render entries as an md5sums file body (trailing newline per line).
pub fn render(entries: &[Md5Entry]) -> String {
    let mut s = String::new();
    for e in entries {
        s.push_str(&e.render());
        s.push('\n');
    }
    s
}

/// Write entries to `out` (or stdout when `None`).
pub fn write_entries(entries: &[Md5Entry], out: Option<&Path>) -> io::Result<()> {
    let body = render(entries);
    match out {
        Some(p) => fs::write(p, body),
        None => {
            let mut so = io::stdout().lock();
            so.write_all(body.as_bytes())
        }
    }
}
