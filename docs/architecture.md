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
| User actions and screen state | [Desktop commands](../src/desktop/ipc.rs), [app state](../src/desktop/app.rs), [UI scripts](../ui/scripts) |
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

## Concurrent playback

The server reads the client IP from the accepted socket. An authorized request updates recent device activity. Each valid video GET opens its own handle and byte range. A metered reader increments atomic byte counters as the HTTP response consumes data. Dropping the reader closes its transfer count, including early disconnects. HEAD, bad ranges and metadata requests do not create streaming sessions.

While sharing, the desktop samples the counters once a second. The tracker groups transfers by address and video ID and retains inactive sessions for 90 seconds. It sends a small activity message to the window independently of the full library snapshot. SQLite history and Windows power requests run on the desktop side. No activity or history API is exposed on the network.

## Desktop lifecycle

[build.rs](../build.rs) assembles the [UI manifest](../ui/bundle.txt) into a single HTML document for WebView2. [events.js](../ui/scripts/events.js) sends commands to Rust. [app.js](../ui/scripts/app.js) receives snapshots and renders the active page. Keep the private link key out of snapshots.

Closing the window drops the WebView. The tray and server continue running. The updater can download and verify a release during playback. Installation waits for a full launch, an explicit restart with sharing off or the [idle timer](../src/desktop/idle.rs) with sharing off. Keep that guard in the Rust event loop even when changing the UI.
