# How Cineso works

[Project home](../README.md) / [Build and test](development.md) / [Product goals](reference/product.md) / [Desktop design](reference/design.md)

Cineso is one Rust package with a Windows binary and a library. [main.rs](../src/main.rs) launches the desktop. [lib.rs](../src/lib.rs) exposes the same services to the binary and the integration tests.

```mermaid
flowchart LR
    folders["Local folders and SMB shares"] --> scanner["Library monitor"]
    metadata["FFprobe and catalog"] --> scanner
    scanner --> snapshot["Library snapshot"]
    snapshot --> desktop["Desktop and tray"]
    snapshot --> server["HTTP server"]
    desktop -->|Start or stop| server
    server -->|Rows, streams and subtitles| player["Nuvio"]
    desktop -->|Check and stage| updates["Updater"]
```

## Find the code

| Change | Start here |
| --- | --- |
| Window, tray or event dispatch | [desktop](../src/desktop/mod.rs), [window](../src/desktop/window.rs), [tray](../src/desktop/tray.rs) |
| Window placement, preferences, notifications and controller | [Shell](../src/desktop/shell.rs), [XInput](../src/desktop/controller.rs), [navigation](../ui/scripts/controls.js) |
| Desktop browsing | [Home](../ui/scripts/home.js), [title views](../ui/scripts/details.js), [cinema styles](../ui/styles/cinema.css) |
| First run, QR codes, file checks and local playback | [Guide](../ui/scripts/setup.js), [desktop tasks](../src/desktop/cinema.rs), [media tools](../src/desktop/tools.rs) |
| User actions and screen state | [Desktop commands](../src/desktop/ipc.rs), [app state](../src/desktop/app.rs), [UI scripts](../ui/scripts) |
| Collection editing and transfer | [Editor](../ui/scripts/composer.js), [desktop requests](../src/desktop/collections.rs), [validation and exchange format](../src/config/collections.rs) |
| Row membership and stream priority | [Shared matcher](../src/library/collections.rs), [collection controls](../ui/scripts/collections.js), [integration tests](../tests/integration/collections.rs) |
| Personal libraries and sharing | [Grouping and local notes](../src/library/personal.rs), [link scopes](../src/server/private.rs), [Memories UI](../ui/scripts/memories.js) |
| Editors, covers, reels and backups | [Editor actions](../src/desktop/studio.rs), [local artwork](../src/media/artwork.rs), [rendering](../src/media/reels.rs), [portable data](../src/config/backup.rs) |
| Settings, migration or Windows sign-in | [Validation](../src/config/mod.rs), [SQLite store](../src/config/store.rs), [Windows integration](../src/config/windows.rs) |
| Title grouping and episode parsing | [Scanner](../src/library/scan.rs), [naming rules](../src/library/naming.rs), [models](../src/library/model.rs) |
| Posters, matching or missing episodes | [Catalog](../src/library/catalog.rs), [health checks](../src/library/health.rs) |
| Codecs, audio tracks and subtitles | [FFprobe](../src/media/ffprobe.rs), [metadata](../src/media/metadata.rs), [inspection cache](../src/media/inspection.rs), [sidecars](../src/media/subtitles.rs) |
| Add-on requests and playback | [Router](../src/server/routes.rs), [manifest and streams](../src/server/addon.rs), [byte ranges](../src/server/playback.rs) |
| Session tracking and local history | [Metered video responses](../src/server/activity.rs), [desktop activity](../src/desktop/activity.rs), [Activity UI](../ui/scripts/activity.js) |
| Signed updates | [GitHub Releases](../src/updates/github.rs), [verification](../src/updates/verification.rs), [staging](../src/updates/cache.rs), [installation](../src/updates/install.rs) |

## From a folder to a stream

1. The [monitor](../src/library/monitor.rs) watches configured paths and also rescans periodically. It publishes a snapshot after indexing, then refreshes it as inspection and online matching finish.
2. The scanner groups local versions under one title. Series versions carry season and episode pairs. Each version retains its own path, media details and subtitle tracks.
3. The desktop and HTTP server read the same snapshots. Cineso keeps local IDs for saved matches and resolves older links. Catalog rows and metadata share one public title ID, preferring IMDb, then TMDB, then the local ID. Episode IDs append the season and episode numbers to that ID. A row filter decides which titles appear while browsing. Stream requests resolve the title or episode independently, so all matching versions stay available.
4. The server checks the private link key and resolves a stream ID to an indexed file. Playback checks the resolved path against its library root before opening the file. HTTP range requests let the player seek within the original media.

## Collections and stream order

The editor previews a draft against the current library snapshot. Saved collections use the same Rust matcher for desktop membership and HTTP catalogs. It filters each copy by source and preset, tests conditions, sorts matches and removes duplicate catalog IDs before pagination. With **Match all**, audio conditions share a single track. Episode checks combine known versions of a show in the selected folder.

The HTTP router resolves the add-on key before selecting rows or serving artwork. A personal collection stays within the selected folder. Portable JSON has a separate schema that omits paths, links and artwork. Imports receive a fresh row ID and require a local folder choice for folder-specific definitions.

The server reads the current rows and stream preference on new requests. Saving a new order leaves open media responses alone. Title and episode IDs stay the same across collections and search.

## Personal media boundaries

Each watcher batch invalidates changed files and subtrees in a per-source inventory. A manual scan or periodic reconciliation walks all folders. Local inspection results are keyed by path, length and modification time. A personal video receives a path-based ID before grouping. It has no matching query. The catalog, desktop match command and monitor all exclude personal items.

A published snapshot contains the main movie list and a distinct library per personal folder. HTTP requests select their library by key before resolving any metadata, stream, subtitle, still or file. Artwork references use opaque hashes, with access checked against the selected snapshot. WebView2 uses an internal protocol for the same images, even when sharing is stopped.

The notes and slots tables retain user edits and album episode numbers. The order of an existing episode is independent of a reel’s chronological order. Reel generation uses per-clip normalization and an internal list of generated segment names. Final output becomes visible only after rendering succeeds. Signed updates wait for rendering to finish.

## Concurrent playback

The server reads the client IP from the accepted socket. An authorized request updates recent device activity. Each valid video GET opens its own handle and byte range. A metered reader increments atomic byte counters as the HTTP response consumes data. Dropping the reader closes its transfer count, including early disconnects. HEAD, bad ranges and metadata requests do not create streaming sessions.

While sharing, the desktop samples the counters once a second. The tracker groups transfers by address and video ID and retains inactive sessions for 90 seconds. It sends a small activity message to the window independently of the full library snapshot. SQLite history and Windows power requests run on the desktop side. No activity or history API is exposed on the network.

The tracker also records recent device requests and distinguishes a stream lookup from a video transfer. It samples per-address throughput over the last minute. The desktop can check a file with a short read and an HTTP range HEAD request without starting a session.

## Desktop lifecycle

[build.rs](../build.rs) assembles the [UI manifest](../ui/bundle.txt) into a single HTML document for WebView2. [events.js](../ui/scripts/events.js) sends commands to Rust. [app.js](../ui/scripts/app.js) receives snapshots and renders the active page. Keep the private link key out of snapshots.

The SQLite desktop table stores window placement and interface preferences independently of server settings. A QR request resolves the enabled source in Rust and returns a grid to the requesting window. The raw link stays out of ordinary UI snapshots. Media installation and external playback require explicit desktop actions.

Closing the window drops the WebView. The tray and server continue running. The updater can download and verify a release during playback. Installation waits for a full launch, an explicit restart with sharing off or the [idle timer](../src/desktop/idle.rs) with sharing off. Keep that guard in the Rust event loop even when changing the UI.
