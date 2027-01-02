<p align="center">
  <img src="ui/assets/logo.svg" width="76" alt="">
</p>
<h1 align="center">Cineso</h1>
<p align="center">Watch movies, TV shows and home videos from your Windows PC or NAS in Nuvio.</p>

<p align="center">
  <a href="https://github.com/alwinpamintuan/cineso/releases/latest/download/Cineso.exe"><strong>Download for Windows x64</strong></a>
  &nbsp; / &nbsp;
  <a href="docs/guide.md">User guide</a>
  &nbsp; / &nbsp;
  <a href="docs/development.md">Build from source</a>
  &nbsp; / &nbsp;
  <a href="docs/roadmap.md">Roadmap to 1.0</a>
</p>

Cineso reads local folders and Windows network shares. It serves the original files over your home network and keeps sharing from the system tray when you close the window.

**New in 0.8.0** / [The Cinema Experience](docs/guide.md#the-cinema-experience)

Press **F11** for fullscreen browsing or **Ctrl+K** to find a title or action. Customize Home, compare copies of a movie and explore upcoming episodes. **Activity → Live** now shows when a TV has requested stream options and when Cineso actually sends video.

## Start watching

1. Save **Cineso.exe** in a writable folder on your PC. Follow the setup guide or open **Organize**, add your media folders, choose each library type and select **Save changes**. For an SMB share, first open a path like `\\NAS\Movies` in File Explorer.
2. In **Settings**, choose the PC’s home network address. Turn on **Match movies and shows** to find local copies through Nuvio search.
3. Select **Start sharing**, then **Connect → QR code** or **Copy add-on link**. Install the link by URL in Nuvio’s add-on manager.
4. Search for a movie or open an episode. Pick a Cineso stream to play that version.

**Keep the PC awake and the link private.** Anyone on your network with the link can play files in your shared folders. Use a trusted network and keep the port closed to the internet.

## Manage your library

| Goal | Where to go |
| --- | --- |
| Build, reorder and export custom rows | [Personal Collections](docs/guide.md#personal-collections) |
| Browse family clips by date or share a single album folder | [Personal libraries](docs/guide.md#personal-libraries) |
| Pick a cover or turn an event into a continuous MP4 | [Cover Studio and reels](docs/guide.md#cover-studio-and-memory-reels) |
| Correct a match and label different cuts | [Match Studio](docs/guide.md#match-studio) |
| Move edits and settings between PCs | [Backup and restore](docs/guide.md#backup-and-restore) |
| See who is streaming, name devices and check transfer speeds | [Activity and parallel streams](docs/guide.md#activity-and-parallel-streams) |
| Choose between 1080p and 2160p copies of one title | [Streams and file details](docs/guide.md#inspect-files-and-choose-a-stream) |
| Group shows by season and episode | [Episode naming](docs/guide.md#naming-episodes) |
| Build a row for a folder, 4K HDR or a recent addition | [Smart rows](docs/guide.md#smart-rows) |
| Add external subtitles or find missing episodes | [Subtitles](docs/guide.md#external-subtitles) and [Library health](docs/guide.md#library-health) |
| Install updates between viewing sessions | [Updates](docs/guide.md#future-updates) |

## Explore the project

[![Windows build and tests](https://github.com/alwinpamintuan/cineso/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/alwinpamintuan/cineso/actions/workflows/windows.yml)

| Directory | Contents |
| --- | --- |
| [src](src) | Rust [desktop](src/desktop), [configuration](src/config), [library](src/library), [media inspection](src/media), [HTTP server](src/server) and [updater](src/updates) |
| [ui](ui) | Embedded WebView2 screens, styles and artwork |
| [resources](resources) | Windows icons and public update verification key |
| [tests](tests) | Rust integration tests and desktop UI checks |
| [scripts](scripts) | Windows build and release automation |
| [docs](docs) | [Architecture](docs/architecture.md), [development](docs/development.md), [releases](docs/releases.md) and [design](docs/reference/design.md) |

Cineso is independent of Nuvio and TMDB. It uses the TMDB API through Nuvio Catalog and is not endorsed or certified by TMDB. See [third-party notices](docs/reference/third-party.txt).
