# Development

## What you need

- **Rust**, through [rustup](https://rustup.rs). `rust-toolchain.toml` picks the version.
- **Blood 0.0.25**, from its
  [installer](https://github.com/anomalyco/blood/tree/v0.0.25/tools/install).
- **A C compiler with Clang 16 or newer**, which Blood uses to link:

| System | |
|---|---|
| Debian 12 | `apt install clang-16 lld-16`, with `/usr/lib/llvm-16/bin` on the `PATH` |
| Ubuntu 24.04 | `apt install clang lld` |
| Fedora | `dnf install clang lld` |
| macOS | `xcode-select --install`, on Apple silicon |
| Windows | Visual Studio Build Tools with C++, and LLVM with `clang` and `lld-link` on the `PATH` |

## Everyday

```sh
cargo xtask run          # build both programs and start the app
cargo xtask check        # what a change must pass: `lint`, then `test`
cargo xtask core         # only the core, put beside the app in target/debug
cargo xtask              # all tasks
```

The app looks for the core beside itself, so `cargo run` alone works once `cargo xtask core` has run.

In `core/`, Blood's own commands work as usual: `blood check`, `blood lint`, `blood test`. The browser
extension has no build step; `node --test` in `extension/` runs its tests.

## Look at it

The app can draw any of its pages into a file, with made-up content and without a display:

```sh
cargo run --features snap -- --snap out.png --scene hunt --theme sanguine --scale 2
```

The look has a gallery of its own:

```sh
cargo run -p bloodlust-art --example gallery -- --snap out.png
```

`bloodlust --self-test` is the real app with the real core and a small server of its own, without a
display. `bloodlust --self-test window` does the same with a real window. `packaging/leave.py` ends the
app in the middle of a download, as a log out does, and looks whether the next start goes on.

The tests leave out what changes the computer of whoever runs them: the trash, the password store,
start with the system, staying awake, a message and a sound. This tries them on a real desktop, and
says what it could not show there and why:

```sh
cargo test -p bloodlust-host --test desktop -- --ignored --test-threads 1 --show-output
```

## Packages

`cargo xtask package` builds the packages for the system it runs on into `target/dist`. On Linux it
needs `dpkg-deb`, `rpmbuild`, `mksquashfs`, `objdump`, `curl` and `python3`. On Windows it only builds
the two programs; the setup and the ZIP are put together from them on Linux, with `makensis` and `zip`:

```sh
cargo xtask package windows-installers <folder with both programs>
```

`packaging/<system>/test` installs the finished packages and starts the app.

## Releasing

Raise the version in the root `Cargo.toml`, in `core/package.blood` and in
`packaging/linux/metainfo.xml`, and say in `CHANGELOG.md` what is new. A tag `v` with the version on
`main` then builds, tries and publishes the packages. `cargo xtask tidy` finds a number that was
forgotten.

## Dependencies

Each one needs a reason, and only the features that are used. Versions live in the root `Cargo.toml`.
Rune is pinned to a commit and has its own manifest, `crates/rune/Cargo.toml`, with the list of its
parts that the app uses. A part that is missing there often still compiles and then does nothing, so
try what needs it. After a change, `cargo xtask notices` writes `THIRD_PARTY_NOTICES.md` again.
