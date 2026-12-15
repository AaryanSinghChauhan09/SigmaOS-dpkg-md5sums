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

// ---------------------------------------------------------------------------
// Check mode (`dpkg-md5sums -c` / `md5sum -c` semantics)
// ---------------------------------------------------------------------------

/// Parse an md5sums file body. Lines are `<hex> <mode-char?><path>` —
/// the mode char is a space (text) or `*` (binary) after the digest.
pub fn parse_md5sums(text: &str) -> Vec<Md5Entry> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_end();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            // digest is first whitespace-delimited token; path is the rest
            // with an optional single mode char (' ' handled by trim, '*' stripped)
            let (digest, rest) = l.split_once(char::is_whitespace)?;
            if digest.len() != 32 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let path = rest.trim_start();
            let path = path.strip_prefix('*').unwrap_or(path);
            if path.is_empty() {
                return None;
            }
            Some(Md5Entry {
                digest: digest.to_ascii_lowercase(),
                path: path.to_string(),
            })
        })
        .collect()
}

/// Per-file verification result for `-c` mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckStatus {
    /// Digest matched.
    Ok,
    /// File exists but digest differs.
    Failed,
    /// File is absent.
    Missing,
    /// File could not be read (permissions etc.).
    ReadError,
}

/// One checked entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    /// Path as recorded in the md5sums file.
    pub path: String,
    /// Verification outcome.
    pub status: CheckStatus,
}

/// Verify `entries` against files under `root`. `root` is the directory the
/// recorded relative paths resolve against (the package tree, not the dir
/// containing the md5sums file).
pub fn check(root: &Path, entries: &[Md5Entry]) -> Vec<CheckResult> {
    entries
        .iter()
        .map(|e| {
            let rel = e.path.strip_prefix("./").unwrap_or(&e.path);
            let abs = root.join(rel);
            let status = match md5_file(&abs) {
                Ok(d) if d == e.digest => CheckStatus::Ok,
                Ok(_) => CheckStatus::Failed,
                Err(err) if err.kind() == io::ErrorKind::NotFound => CheckStatus::Missing,
                Err(_) => CheckStatus::ReadError,
            };
            CheckResult {
                path: e.path.clone(),
                status,
            }
        })
        .collect()
}

/// Render check results like `md5sum -c`: `<path>: OK|FAILED|No such file`.
pub fn render_check(results: &[CheckResult]) -> String {
    let mut s = String::new();
    for r in results {
        let word = match r.status {
            CheckStatus::Ok => "OK",
            CheckStatus::Failed => "FAILED",
            CheckStatus::Missing => "FAILED open or read",
            CheckStatus::ReadError => "FAILED open or read",
        };
        s.push_str(&format!("{}: {}\n", r.path, word));
    }
    s
}

/// Summary line like `md5sum -c`: `WARNING: N computed checksums did NOT match`.
pub fn check_summary(results: &[CheckResult]) -> String {
    let bad = results
        .iter()
        .filter(|r| r.status != CheckStatus::Ok)
        .count();
    if bad == 0 {
        format!("{}: OK\n", results.len())
    } else {
        format!("WARNING: {} computed checksums did NOT match\n", bad)
    }
}

// ---------------------------------------------------------------------------
// Exclusion patterns (`--exclude` / `-e`)
// ---------------------------------------------------------------------------

/// Minimal glob matcher for `*` (any run) and `?` (one char), same
/// semantics as dpkg-md5sums' `--exclude` (matched against the relative
/// path).
fn glob_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = pi;
            star_t = ti;
            pi += 1;
        } else if star_p != usize::MAX {
            pi = star_p + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Like [`generate`] but drops files whose relative path matches any of
/// `excludes` (glob patterns).
pub fn generate_excluding(roots: &[PathBuf], excludes: &[String]) -> io::Result<Vec<Md5Entry>> {
    let mut entries = Vec::new();
    for root in roots {
        for (rel, abs) in collect_files(root)? {
            let rel_str = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if excludes.iter().any(|p| glob_match(p, &rel_str)) {
                continue;
            }
            entries.push(Md5Entry {
                digest: md5_file(&abs)?,
                path: rel_str,
            });
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dpkgmd5-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn generate_skips_debian_and_special() {
        let d = tmpdir("gen");
        fs::create_dir_all(d.join("DEBIAN")).unwrap();
        fs::write(d.join("DEBIAN/control"), b"Package: x\n").unwrap();
        fs::write(d.join("usr.txt"), b"hello").unwrap();
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::write(d.join("sub/nested.txt"), b"nested").unwrap();
        std::os::unix::fs::symlink("usr.txt", d.join("link")).unwrap();

        let e = generate(std::slice::from_ref(&d)).unwrap();
        assert_eq!(e.len(), 2);
        assert!(e.iter().all(|x| !x.path.contains("DEBIAN")));
        assert!(e.iter().all(|x| x.path != "link"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn parse_and_check_roundtrip() {
        let d = tmpdir("chk");
        fs::create_dir_all(d.join("usr")).unwrap();
        fs::write(d.join("usr/a.txt"), b"aaa").unwrap();
        fs::write(d.join("usr/b.txt"), b"bbb").unwrap();

        let entries = generate(std::slice::from_ref(&d)).unwrap();
        let text = render(&entries);
        let parsed = parse_md5sums(&text);
        assert_eq!(parsed.len(), entries.len());

        // verify against same root → all OK
        let res = check(&d, &parsed);
        assert!(res.iter().all(|r| r.status == CheckStatus::Ok));
        assert!(check_summary(&res).contains("OK"));

        // corrupt one file → FAILED
        fs::write(d.join("usr/a.txt"), b"corrupted").unwrap();
        let res2 = check(&d, &parsed);
        assert_eq!(
            res2.iter()
                .filter(|r| r.status == CheckStatus::Failed)
                .count(),
            1
        );

        // delete one → Missing
        fs::remove_file(d.join("usr/b.txt")).unwrap();
        let res3 = check(&d, &parsed);
        assert!(res3.iter().any(|r| r.status == CheckStatus::Missing));

        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn parse_handles_binary_marker_and_comments() {
        let text = "# comment\nd41d8cd98f00b204e9800998ecf8427e  empty\n\
                    5d41402abc4b2a76b9719d911017c592 *bin\n\
                    not-a-checksum line\n";
        let e = parse_md5sums(text);
        assert_eq!(e.len(), 2);
        assert_eq!(e[1].path, "bin");
    }

    #[test]
    fn exclude_glob() {
        let d = tmpdir("exc");
        fs::create_dir_all(d.join("keep")).unwrap();
        fs::create_dir_all(d.join("skipme")).unwrap();
        fs::write(d.join("keep/a.txt"), b"a").unwrap();
        fs::write(d.join("skipme/b.txt"), b"b").unwrap();
        fs::write(d.join("top.txt"), b"t").unwrap();

        let e = generate_excluding(std::slice::from_ref(&d), &["skipme/*".to_string()]).unwrap();
        assert_eq!(e.len(), 2);
        assert!(e.iter().any(|x| x.path == "keep/a.txt"));
        assert!(e.iter().any(|x| x.path == "top.txt"));
        assert!(!e.iter().any(|x| x.path.starts_with("skipme")));
        let _ = fs::remove_dir_all(&d);
    }
}
