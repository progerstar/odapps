# Building and releasing the Rust applications

GitHub Actions builds `odrfid-tool-modbus`, `wdtmon-rs` and `unitx-netfinder`.
Each application under `rust/<app>/` has its own workflow.

| File | Role |
| --- | --- |
| `.github/workflows/<app>.yml` | Triggers, path filters and concurrency for one application |
| `.github/workflows/rust-app.yml` | Shared checks, builds and release publishing |
| `rust/scripts/package.sh` | Release build and package for one platform |
| `rust/scripts/apps.sh` | Each application's description, bundle ID, icon and documentation link |

A push to `main` or a pull request triggers the application's workflow when
it changes `rust/<app>/`, `rust/scripts/`, `.github/workflows/<app>.yml` or
`.github/workflows/rust-app.yml`. Pushing a matching `<app>-v*` tag also
triggers the workflow. You can run it manually with `workflow_dispatch`.

The shared workflow runs `cargo fmt --check` and
`cargo clippy --locked --all-targets -- -D warnings` on Linux. On Linux,
Windows, macOS arm64 and macOS x86-64 it runs `cargo test --locked`,
builds the package and verifies its SHA-256 checksum. GitHub Actions
keeps the packages and checksums as workflow artifacts for 14 days.

`RUST_TOOLCHAIN` in `rust-app.yml` pins the Rust toolchain for all three apps.

## Packages

| Platform | File | Contents |
| --- | --- | --- |
| Windows x86-64 | `<app>-<version>-windows-x86_64.zip` | `<app>.exe`, static CRT |
| macOS arm64, x86-64 | `<app>-<version>-macos-<arch>.dmg` | `<app>.app`, ad-hoc signed, and a link to Applications |
| Linux x86-64 | `<app>-<version>-linux-x86_64.AppImage` | the binary, `.desktop` and icon, built on Ubuntu 22.04 |

The script runs `--version` on the Linux AppImage, the signed macOS app
before creating the DMG, and the Windows executable before creating the ZIP.
The command must exit successfully and print exactly `<app> <version>` on
stdout. The line may end with LF or CRLF. A Windows GUI executable can
produce no stdout, in which case the script checks only the exit status.

Each package gets a `.sha256` file. By default the builds use no developer
certificate. Set `MACOS_CODESIGN_IDENTITY` to sign the macOS app with one.

## Releasing

1. Set the version in `rust/<app>/Cargo.toml` and commit it with `Cargo.lock`.
2. Tag the commit `<app>-v<version>` and push the tag. For example, to release
   version 1.0.1 of `odrfid-tool-modbus`, run

   ```sh
   git tag odrfid-tool-modbus-v1.0.1
   git push origin odrfid-tool-modbus-v1.0.1
   ```

The workflow checks that the tag matches `Cargo.toml`, builds all four
packages and publishes a GitHub Release with them, `<app>-SHA256SUMS.txt` and
installation notes. It uses `--latest=false` to keep the newest `qt-apps-v*`
release marked as "Latest". The site links to Qt applications through
`releases/latest/download/...`. Use the release tag in Rust download URLs.

```text
https://github.com/progerstar/odapps/releases/download/<app>-v<version>/<app>-<version>-windows-x86_64.zip
```

For an existing release the workflow replaces matching assets with
`gh release upload --clobber`. It leaves the title and release notes intact.
To update a documentation link in an existing release, edit its notes
separately. Changing `APP_DOCS` in `apps.sh` affects future releases.

## Local packaging

```sh
APPIMAGETOOL=/usr/local/bin/appimagetool rust/scripts/package.sh odrfid-tool-modbus linux
rust/scripts/package.sh wdtmon-rs macos      # on a Mac, bash 4.2 or newer
```

Packages land in `rust/dist/` (ignored by git). `DIST_DIR` and
`CARGO_TARGET_DIR` move the output and the build. Linux needs `libudev-dev`
and `pkg-config` to build.

## Adding an application

Add `rust/<app>/` (package and binary named `<app>`, a `--version` option that
prints `<app> <version>` and exits), its entries in `apps.sh`, and a caller
workflow copied from `wdtmon-rs.yml` with the names changed.
