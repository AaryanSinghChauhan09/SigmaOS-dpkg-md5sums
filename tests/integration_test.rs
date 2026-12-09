use std::process::Command;

fn fixture(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("md5sums-it-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("usr/bin")).unwrap();
    std::fs::create_dir_all(dir.join("DEBIAN")).unwrap();
    std::fs::write(dir.join("usr/bin/tool"), "#!/bin/sh\necho hi\n").unwrap();
    std::fs::write(dir.join("usr/bin/README"), "readme\n").unwrap();
    std::fs::write(dir.join("DEBIAN/control"), "Package: x\n").unwrap();
    std::os::unix::fs::symlink("tool", dir.join("usr/bin/tool-link")).unwrap();
    dir
}

#[test]
fn lists_regular_files_skips_debian_and_symlinks() {
    let dir = fixture("a");
    let out = Command::new(env!("CARGO_BIN_EXE_dpkg-md5sums"))
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "got: {}", text);
    assert!(lines.iter().all(|l| l.len() > 34 && &l[32..34] == "  "));
    assert!(text.contains("  usr/bin/tool\n"));
    assert!(text.contains("  usr/bin/README\n"));
    assert!(!text.contains("DEBIAN"));
    assert!(!text.contains("tool-link"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn output_flag_writes_file() {
    let dir = fixture("b");
    let of = dir.join("out.md5sums");
    let out = Command::new(env!("CARGO_BIN_EXE_dpkg-md5sums"))
        .arg("-o")
        .arg(&of)
        .arg(dir.join("usr"))
        .output()
        .unwrap();
    assert!(out.status.success());
    let body = std::fs::read_to_string(&of).unwrap();
    assert_eq!(body.lines().count(), 2);
    // paths relative to the scanned root (usr/)
    assert!(body.contains("  bin/tool\n"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_dir_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_dpkg-md5sums"))
        .arg("/nonexistent/definitely-not-here")
        .output()
        .unwrap();
    assert!(!out.status.success());
}
