# Build and test Cineso

[Project home](../README.md) / [Architecture](architecture.md) / [Release process](releases.md)

## Windows x64

Use stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK and PowerShell 7. The app uses the installed WebView2 Runtime. The first build downloads the dependencies pinned in [Cargo.lock](../Cargo.lock).

Run these commands from the repository root.

```powershell
rustup component add rustfmt clippy
./scripts/build.ps1
```

The [build script](../scripts/build.ps1) checks formatting, runs Clippy with warnings as errors, tests the optimized x64 build and verifies its Windows name, version and embedded desktop interface against the checkout. Use a separate Cargo target directory for instrumented builds. The default output is `target/x86_64-pc-windows-msvc/release/cineso.exe`. Setting `CARGO_TARGET_DIR` changes the output root.

The desktop UI, SQLite and the C runtime ship in the executable. FFprobe is optional for [media inspection](guide.md#inspect-files-and-choose-a-stream).

## Run focused checks

```powershell
cargo fmt --all -- --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release --lib
cargo test --locked --release --test integration
node --test tests/ui.test.cjs
```

Use a current Node.js LTS for the last command. It uses Node’s built-in test runner and requires no npm install. Building and running the Windows app itself requires no Node.js installation.

- Unit tests live beside the Rust modules they exercise. The [updater suite](../src/updates/tests.rs) stages a fixture during an open stream and verifies that subsequent seeks still work.
- [Integration tests](../tests/integration) share a temporary-directory fixture and use loopback sockets for HTTP checks. Run one group with `cargo test --locked --release --test integration series::`.
- [UI tests](../tests/ui.test.cjs) check the bundle list, initial desktop message, smart rows, episode versions, escaping and restart controls.
- [Windows CI](../.github/workflows/windows.yml) runs the UI tests and build script on pushes and pull requests.

Seven tests are opt-in. The Windows test `desktop::tools::tests::synthetic_tool_check` uses a local FFmpeg and FFprobe pair. The reel and offline artwork checks are described below. The catalog and series checks call live metadata services. The probe test requires FFprobe and the expected videos under `TEST_FOLDER`. The legacy playback test also needs the matching `TEST_CACHE` fixture. See [catalog](../src/library/catalog.rs), [series](../tests/integration/series.rs), [media](../tests/integration/media.rs) and [playback](../tests/integration/playback.rs) before running them individually with `-- --ignored`.

## Change a screen

1. Find the screen in [ui/scripts](../ui/scripts) and its styles in [ui/styles](../ui/styles).
2. List any new CSS or JavaScript file exactly once in [bundle.txt](../ui/bundle.txt). The scripts share one classic JavaScript scope. Keep the event bindings and initial ready message last.
3. Run the UI tests and rebuild. [build.rs](../build.rs) embeds the result at compile time.

Use synthetic fixtures for new tests. Keep personal libraries, database files, private add-on URLs and release credentials out of the repository.


## Personal media checks

The standard suite uses disposable roots and local HTTP clients to check isolation between the main library and two personal folders. It also covers album IDs, restoring a backup, legacy settings, edition labels, episode mapping, subtitles and watcher updates.

To run the optional reel test, put the following two synthetic clips in an empty scratch folder. Use a build of FFmpeg with libx264 and make FFmpeg and FFprobe available on PATH. From the repository root, run these PowerShell commands.

```powershell
$env:CINESO_CLIPS = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))).FullName
ffmpeg -v error -n -f lavfi -i testsrc2=s=320x240:r=24:d=1.5 -f lavfi -i anullsrc=r=44100:cl=mono:d=1.5 -metadata creation_time=2019-01-08T10:10:00Z -c:v libx264 -c:a aac "$env:CINESO_CLIPS/Intro.mp4"
ffmpeg -v error -n -f lavfi -i color=c=0xBD6C33:s=180x320:r=25:d=1.2 -metadata creation_time=2019-01-08T11:00:00Z -c:v libx264 "$env:CINESO_CLIPS/Walk.mp4"
cargo test --locked --release personal::render_reel -- --ignored
```

The optional `personal::offline_poster_cache` test needs the public catalog and a TMDB poster download. It reloads the poster from a client-free cache on the second pass. Live tests never need a real media folder.
