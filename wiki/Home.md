# SigmaOS-dpkg-md5sums

dpkg-md5sums-compatible DEBIAN/md5sums generator

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `dpkg-md5sums`, `sigmaos-dpkg-md5sums`
- **Depends on:** none declared
- **Test evidence:** `cargo test; tests/build-deb.sh PASS`
- **Next milestone:** exclude-file support, --rootdir, root-owned uid/gid recording

## Overview

> `dpkg-md5sums`-compatible `DEBIAN/md5sums` generator

Creates the `DEBIAN/md5sums` file inside a built `.deb` — one
`<md5>  <path>` line per shipped file — exactly as `dpkg-deb`/`dpkg` expect.

## Details

- **Kind:** binary + library (`sigmaos-dpkg-md5sums`)
- **Language:** Rust
- **Maturity:** Implemented — `cargo test`; `tests/build-deb.sh` PASS
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
tests/build-deb.sh
```

## Usage

```sh
sigmaos-dpkg-md5sums [--rootdir DIR] [--output FILE] [--exclude PATTERN] <dir>
sigmaos-dpkg-md5sums --check <package.deb>
```

Generates md5sums for a package tree; `--check` verifies them against an
installed or unpacked package. See `--help` for the full option set.

## What's next

`exclude-file` support, `--rootdir`, root-owned uid/gid recording — see
`COMPONENT.toml`.

## See Also

- [SigmaOS-dpkg-query](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg-query)
- [SigmaOS-deb-to-pkg](https://github.com/AaryanSinghChauhan09/SigmaOS-deb-to-pkg)

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg-md5sums)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
