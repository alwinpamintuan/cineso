# Cineso for Windows

Cineso serves movies and TV shows from this PC and Windows network shares. Nuvio plays the original files, so your PC must stay awake. Cineso does not transcode or change your videos.

## Installing and updating

Download **Cineso.exe** from [GitHub Releases](https://github.com/alwinpamintuan/cineso/releases). Keep that filename and use a writable folder of its own. Windows may show a warning because the executable has no Authenticode certificate.

### First upgrade from an older build

Wait for playback to finish and quit the older app from the tray. Start the new **Cineso.exe** once. Check the library, address and port. Your existing link works with the same address, port and private key. If the app location changed, review **Launch at sign-in**. Turn it off and back on to register the new location if needed. **Start sharing at sign-in** is a separate opt-in.

Regular updates reuse your profile. A first launch can import folders, rows, matching preferences, saved matches, address, port and private key from earlier builds. An import starts with both sign-in options off.

### Future updates

Cineso checks GitHub Releases shortly after launch and every six hours, including while running in the tray. **Settings → Updates** shows the installed version, automatic updates switch and public GitHub repository. Save any changes before checking. **Check now** also downloads a newer stable release for the next launch.

The app verifies the release signature and file digest before queuing the update. It never stops sharing to install an update. A queued version installs on the next full launch. **Restart to update** appears only with sharing off. Closing and reopening the window from the tray leaves the running version in place.

The installer retains **Cineso.previous.exe** beside the app. It restores the previous version if Windows refuses to launch the new one. If an update starts but misbehaves, quit Cineso, open the backup and disable automatic updates before restoring the build you prefer. Reserve the backup filename for Cineso.

## Add folders and rows

Stop sharing in Cineso to edit folders. Choose **Organize → Add folder**, or enter a path such as \\NAS\Library and use **Add path**. Sign in through File Explorer first. Each folder includes its subfolders. Use distinct media folders and avoid entire drives. Cineso watches the selected folders for changes and checks again periodically. An unavailable folder does not prevent other accessible folders from being indexed.

The default rows are Movies and TV shows. You can rename, reorder, hide, delete or add rows and choose a content type, folder and sort order for each. Try a TV row sorted by last modification time, or a movie row for a specific archive. Save the changes. Only rows with titles are shown in the Windows library. Nuvio may cache the add-on manifest or keep its own row order.

A row only controls browsing. Every video in a shared folder remains available through the same private link. A matched title can contain versions from several folders. To remove access, remove the folder from Cineso and save. Cineso never deletes media.

## Inspect files and choose a stream

Open a movie or expand an episode in **Library**, then click a file. The inspector shows the video profile, pixel dimensions, bit depth, dynamic range, frame rate, overall bitrate, runtime, audio tracks, embedded subtitles and matching external files when available. Use the folder button to reveal the file in Explorer.

Cineso searches for a local FFprobe executable beside the app, in supported WinGet locations and on PATH. Use a trusted FFmpeg installation or place its **ffprobe.exe** beside the app and choose **Health → Rescan**. The executable is separate from this release. No video is uploaded for inspection. The first scan can take time on large shares. Results are cached by file path, size and modification time. Files remain available during inspection. A failed inspection is retried on a scan after ten minutes, or when the file changes.

Nuvio TV gets a stream name and description for each version returned by search or by a Cineso row. The name includes a resolution class and known dynamic range. Cropped 3840-wide movies still get the 2160p label. The description gives the actual pixel dimensions, codec, bit depth, fps, average file bitrate, up to two audio tracks with the default first, subtitle count and filename. The original filename and byte size also travel in the stream hints. A filename-based resolution is marked when inspection is unavailable. Individual Nuvio clients may render these fields differently.

## Smart rows

In **Organize**, choose a preset above the row list or change **Collection** in any row. Choose **Movies** or **TV shows**, a folder and an order. Check the title count and save. You can add the same rule for both movies and shows as separate rows. A title qualifies when one file satisfies the folder and collection together. Opening the title still gives you every local version.

| Preset | What qualifies |
| --- | --- |
| 4K HDR | A file at least 3600 pixels wide or 2100 pixels tall with an HDR signal |
| Dolby Vision | Dolby Vision side data detected by FFprobe |
| Anime | Animation with Japanese origin or language in the catalog, or a folder named Anime |
| Last 30 days | A path first indexed by Cineso in the last 30 days. The first scan includes the existing library |
| External subtitles | A file with a matched SRT, ASS, SSA or WebVTT sidecar |

Cineso recognizes PQ, HLG, HDR10+ and Dolby Vision when the corresponding metadata is present. Some containers expose only a PQ signal. Ten-bit video by itself cannot establish HDR. Empty shelves stay out of the Windows library. If Nuvio has cached its row list, refresh the add-on or re-add the link.

## External subtitles

Give each subtitle the same base name as its video. Put it beside the file or in a **Subs** or **Subtitles** subfolder. Include the resolution when the video name includes it. Optional language, forced and SDH tags help identify tracks.

    Example.S01E02.1080p.mkv
    Example.S01E02.1080p.en.srt
    Subs\Example.S01E02.1080p.ja.ass
    Example.S01E02.2160p.mkv
    Example.S01E02.2160p.en.forced.srt

Cineso sends external tracks with the corresponding stream. Select the track in Nuvio’s player. Embedded tracks stay inside the original video. Use UTF-8 or UTF-16 with a byte order mark. External files are limited to 16 MiB each. Subtitle selection and ASS styling depend on the player.

## Library health

- **Missing episodes** checks seasons you have started against known release dates in UTC. When release dates are unavailable it checks gaps up to the last local episode. Specials and completely absent seasons are excluded.
- **Possible duplicates** groups files of the same size. Choose a reference in groups of three or more. **Compare** checks the bytes until a difference is found or both files end. You can cancel it. Comparing large files on a NAS may take time. Cineso never removes files.
- **Unmatched titles** opens the same manual ID editor used in the library. Online matching must be enabled.
- **Inspection issues** lists files FFprobe could not read. Use Explorer to check incomplete copies or network access.

## Naming episodes

Use a consistent series name and include the premiere year for shows with the same name. Examples of recognized paths follow.

    Example Show (2023)\Season 01\Example Show (2023) S01E01 2160p.mkv
    Example Show (2023)\Season 01\Example Show (2023) S01E01 1080p.mkv
    Example Show (2023)\Season 02\01 - Return.mp4
    Example Show (2023)\Specials\01 - Behind the scenes.mkv
    Example Show (2023) 1x02.mkv
    Example Show (2023) S01E03-E04.mkv

The first two files are separate choices for one episode. A double episode points both episode entries to the full file, without chapter offsets. Season 0 is for specials. Bare episode numbers need a season folder under a show folder. Absolute anime numbering and date-only episode names are not automatically mapped. Use season and episode numbers matching the catalog.

## Find local videos in Nuvio

Turn on **Match movies and shows** in Settings. Search for a title in Nuvio. For TV, open the season and episode, then select a Cineso stream. The add-on supports IMDb and TMDB series identifiers with season and episode numbers. Other identifiers or alternate episode numbering may not match. You can also open the Cineso rows directly.

The Windows show page lists episodes on disk. Pick a season and expand an episode to see its files. Use **Edit match** or **Match title** to enter a full series or movie ID such as tt11280740 or tmdb:95396. A manual match affects all versions grouped under that title. **Use automatic** clears the override. **Needs matching** appears at the bottom of the library when matching is on and a title has no ID.

Matching sends title searches and movie or series IDs to Nuvio Catalog. The Windows app loads images from TMDB and caches metadata in SQLite. Artwork may require an internet connection. Without matching, browse local rows by filename.

## Privacy and maintenance

HTTP is unencrypted. Anyone on the network with the link can read your shared videos and their matched subtitles. Only use a trusted private network. Never forward the port to the internet. Your player may sync the link to your account. **Connect → Reset link** rotates the private key for this profile. If you ran an older preview with a separate profile, stop or reset that server too.

If playback fails, make sure both devices are on the same network, the correct server is running and Windows permits private inbound traffic. The address 127.0.0.1 only works on the PC itself. A new IP, port or key requires an updated link. Direct playback depends on the TV player’s codec support.

Cineso keeps its database, key and WebView profile in %LOCALAPPDATA%\Cineso\Desktop. If you previously used the media inspection preview, Cineso continues using its existing profile in %LOCALAPPDATA%\Cineso3. Keep these folders private.

## Versioning

The package version in Cargo.toml supplies the Settings version, Windows executable metadata, Nuvio manifest and catalog client identifier. Keep the executable name and add-on ID stable. During pre-1.0 development, increment the patch for fixes and the minor for feature updates. Update the package version and its lockfile entry together. Run build.ps1 and tag the checked commit as vX.Y.Z. Early prototype tags v2.0.0 and v3.0.0 predate this numbering scheme. Use the release history on main to identify the current release.

## Preparing a release

1. Set a new stable X.Y.Z version in Cargo.toml and Cargo.lock. Run **./release.ps1** in PowerShell 7 on the release signing account. This runs the build checks and prepares **dist/vX.Y.Z/Cineso.exe** and **Cineso.update.json** locally.
2. Tag the tested commit with the matching vX.Y.Z version. Create a GitHub release draft with both files. Publish it as the latest stable release after both uploads finish. A Git tag on its own does not trigger updates.
3. Check **Settings → Updates** on an older build. An already current build should report that it is up to date.

The updater queries public GitHub Releases over HTTPS using the repository name and app version. It sends no media library, private link or GitHub token. Only packages signed by the key matching update-public.hex are accepted. The release script uses the Windows account’s non-exportable CNG key Cineso.Desktop.ReleaseSigning.P256.v1. Keep access to this Windows profile. Losing the key requires a manual transition to a build with a new verification key. Forks need their own key and default repository.

## Build

The x64 executable embeds Rust, SQLite, the C runtime and the desktop UI. It uses the installed Microsoft Edge WebView2 Runtime. Cineso signs the update manifest separately from Windows Authenticode. No Python or Node.js installation is required.

Use stable Rust, Visual Studio C++ Build Tools and the Windows SDK. Run build.ps1 from PowerShell to check formatting, lint, test and produce a release. Cargo needs internet access to download dependencies on the first build. The standard tests use local temporary files and loopback ports. Optional ignored tests exercise live catalog metadata, FFprobe on TEST_FOLDER and the original migration fixture with TEST_CACHE. See src/media_tests.rs, src/tests.rs, src/series_tests.rs and src/catalog.rs.

Cineso is independent of Nuvio and TMDB. It uses the TMDB API through Nuvio Catalog and is not endorsed or certified by TMDB. See THIRD-PARTY.txt for dependency notices.
