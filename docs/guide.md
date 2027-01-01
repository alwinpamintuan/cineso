# Cineso user guide

[Project home](../README.md) / [Download Cineso](https://github.com/alwinpamintuan/cineso/releases/latest)

## Installing and updating

Download **Cineso.exe** from [GitHub Releases](https://github.com/alwinpamintuan/cineso/releases). Keep that filename and use a writable folder of its own. Windows may show a warning because the executable has no Authenticode certificate.

### First connection

1. Add a local folder or Windows share in **Organize** and save. Wait for the first scan.
2. In **Settings**, select the PC’s private IPv4 address. Enable **Match movies and shows** for Nuvio search.
3. Choose **Start sharing** and copy the add-on link in **Connect**. In Nuvio’s add-on manager, install an add-on by URL and paste the link.
4. Play a title from a Cineso row or search for a matched movie or episode. Each version appears as its own stream.

Closing the window keeps Cineso in the system tray. Select **Quit Cineso** from the tray menu to stop the server and exit. For unattended use, enable **Launch at sign-in** and **Start sharing at sign-in** in Settings. Both are optional.

### First upgrade from an older build

Wait for playback to finish and quit the older app from the tray. Start the new **Cineso.exe** once. Check the library, address and port. Your existing link works with the same address, port and private key. If the app location changed, review **Launch at sign-in**. Turn it off and back on to register the new location if needed. **Start sharing at sign-in** is a separate opt-in.

Regular updates reuse your profile. A first launch can import folders, rows, matching preferences, saved matches, address, port and private key from earlier builds. An import starts with both sign-in options off.

### Future updates

Cineso checks GitHub Releases shortly after launch and every six hours, including while running in the tray. **Settings → Updates** shows the installed version, automatic updates switch and public GitHub repository. Save any changes before checking. **Check now** also downloads a newer stable release for the next launch.

The app verifies the release signature and file digest before queuing the update. It never stops sharing to install an update. A queued version installs on the next full launch. **Restart to update** appears only with sharing off.

Starting in 0.5.0, **Install while idle** is on by default with automatic updates. After a verified update is ready, Cineso can restart itself after five minutes in the tray with sharing off. It waits for background scans and comparisons to finish. Opening the window resets the timer. After this restart, Cineso stays in the tray with sharing off, even if you normally share at sign-in. Disable **Install while idle** to keep installation on full launch or explicit restart.

When upgrading from 0.4.x, use **Check now** and wait for the download. Once everyone has finished watching, stop sharing and choose **Restart to update**, or quit from the tray and relaunch.

The installer retains **Cineso.previous.exe** beside the app. It restores the previous version if Windows refuses to launch the new one. If an update starts but misbehaves, quit Cineso, open the backup and disable automatic updates before restoring the build you prefer. Reserve the backup filename for Cineso.

## Activity and parallel streams

Open **Activity → Live** to see current sessions. Each one shows the title, poster when available, version, device address or custom name, elapsed activity, throughput and transferred bytes. Expand a row for the filename, measured media information when available, peak rate and open transfers. The graph shows combined video output over the last minute. The byte total resets each time sharing starts.

Several devices can play the same file, different versions or different titles at once. A seek on one device leaves other file handles alone. Cineso sets no fixed viewer limit. Available throughput depends on the PC, drives, NAS and network. Two streams averaging 40 Mbps each need roughly 80 Mbps together, plus headroom for bursts. Reading from a NAS also consumes bandwidth between the NAS and the PC.

- **Streams** group requests by client IP address and file. Two players behind one address watching the same file can appear as one stream.
- **Transfers** count open video responses. A single stream can use several parallel requests, including overlapping ranges. Tiny probes and player prefetches can generate activity.
- **Time and speed** describe video bytes read into HTTP responses. They cannot reveal an exact playhead, paused state or decoded frames on the TV. A session stays visible for 90 seconds after transfers close so that buffering and seeks can reconnect. Retried bytes count again.
- **Devices** shows recent requests to your private link for five minutes, plus named devices and addresses in history. Select **Rename** to set a local label. Save a blank name to forget the label. Names are associated with IP addresses, which can change or be reused. Naming a device does not grant or revoke access.
- **History** keeps the last 100 completed sessions in local SQLite by default. It records the title, resolution label, IP address, start time, duration and bytes. Use **Clear history** to remove completed records without touching Nuvio progress. Disable **Settings → Streaming → Save streaming history** to stop recording new sessions.

A mint badge on the tray icon indicates recent streaming. Close the window to keep sharing. **Settings → Streaming → Keep this PC awake during streams** is optional and off by default. It requests that Windows prevent automatic system sleep during activity and the 90-second grace period. The display can still turn off. A player can buffer ahead for longer than the grace period.

## Add folders and rows

Stop sharing in Cineso to edit folders. Choose **Organize → Add folder**, or enter a path such as `\\NAS\Library` and use **Add path**. Sign in through File Explorer first. Each folder includes its subfolders. Use distinct media folders and avoid entire drives. Cineso watches the selected folders for changes and checks again periodically. An unavailable folder does not prevent other accessible folders from being indexed.

The default rows are Movies and TV shows. You can rename, reorder, hide, delete or add rows and choose a content type, folder and sort order for each. Try a TV row sorted by last modification time, or a movie row for a specific archive. Save the changes. Only rows with titles are shown in the Windows library. Nuvio may cache the add-on manifest or keep its own row order.

A row only controls browsing. Every video in a shared folder remains available through the same private link. A matched title can contain versions from several folders. To remove access, remove the folder from Cineso and save. Cineso never deletes media.

## Group movie versions

Keep the movie name and year the same across copies. Include the resolution in the filename so you can distinguish versions even before media inspection finishes.

    Example Film (2024) 1080p.mkv
    Example Film (2024) 2160p.mkv

Cineso lists the movie once and offers both files as streams. Versions can live in different folders.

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

### Continue Watching

With matching enabled, Cineso uses the movie or show’s IMDb ID when available and its TMDB ID otherwise. TV episodes also include the season and episode numbers. A Cineso row and a Nuvio search result with the same ID share one progress record, even if you switch between 1080p and 2160p. Unmatched files keep their local IDs.

After upgrading from 0.4.0, refresh the Cineso rows in Nuvio if they still show older entries. Older links still work. Cineso cannot merge existing Nuvio history. Check the resume position you want to keep before dismissing an old duplicate.

## Privacy and maintenance

HTTP is unencrypted. Anyone on the network with the link can read your shared videos and their matched subtitles. Only use a trusted private network. Never forward the port to the internet. Your player may sync the link to your account. **Connect → Reset link** rotates the private key for this profile. If you ran an older preview with a separate profile, stop or reset that server too.

If playback fails, make sure both devices are on the same network, the correct server is running and Windows permits private inbound traffic. The address 127.0.0.1 only works on the PC itself. A new IP, port or key requires an updated link. Direct playback depends on the TV player’s codec support.

Cineso keeps its database, key and WebView profile in `%LOCALAPPDATA%\Cineso\Desktop`. If you previously used the media inspection preview, Cineso continues using its existing profile in `%LOCALAPPDATA%\Cineso3`. Keep these folders private.
