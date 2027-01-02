# Cineso user guide

[Project home](../README.md) / [Download Cineso](https://github.com/alwinpamintuan/cineso/releases/latest)

## Installing and updating

Download **Cineso.exe** from [GitHub Releases](https://github.com/alwinpamintuan/cineso/releases). Keep that filename and use a writable folder of its own. Windows may show a warning because the executable has no Authenticode certificate.

### First connection

On a new profile the setup guide walks you through **Welcome**, **Folders**, **Media**, **Connect** and **Play**. Check the scan count as you go. You can skip the guide or reopen it from **Settings → Desktop → Setup guide**. Existing libraries open directly.

1. Add a local folder or Windows share in **Organize**, choose a library type and save. For family videos, follow [Personal libraries](#personal-libraries). Wait for the first scan.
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

## The Cinema Experience

### Find something to watch

**Home → Customize Home** lets you move or hide each section. These choices affect the desktop. Use [Personal Collections](#personal-collections) to change rows in Nuvio. **On this day** can show dated personal memories on this PC. It starts hidden and enabling it leaves folder sharing unchanged.

**Recently streamed** uses active sessions and saved local history. **Tonight’s pick** favors titles related to a recent stream by genre, cast or franchise. When there is no match, it chooses a daily title from your library. **Surprise me** chooses a random movie and can narrow the choice by genre or runtime. **Library statistics** counts storage and measured runtime across files, including multiple versions of one title. Missing duration data contributes no running time.

| Control | Action |
| --- | --- |
| Ctrl+K | Find a main-library title, page or action |
| F11 | Enter or leave fullscreen Cinema Mode |
| Arrow keys and Enter | Move focus and open an item in Cinema Mode |
| Escape | Close a dialog, go back or leave Cinema Mode |
| XInput controller | Use the D-pad or left stick, A to select and B to go back while Cinema Mode has focus |

In **Settings → Desktop**, choose Midnight, Graphite, OLED black or Artwork. Turn on **Reduce motion** to limit animation. Desktop choices save immediately. Cineso remembers the window size and position. The tray menu opens Home, live activity and device setup while the server keeps running. Optional Windows notifications announce session starts, session ends and new main-library videos. Both switches start off. Notifications omit titles.

### Compare and play a version

Select a cast member to see other titles in your library. Open **Artwork Studio** to preview images, then **Edit artwork** to choose local posters, backdrops or logos. You can restore automatic images. **Trailer** opens a catalog-provided YouTube link in the browser. Cast portraits, trailers, season posters, stills and upcoming air dates depend on the matched catalog entry.

Open a show and choose a season to see episodes and gaps. For a movie with multiple copies, choose **Compare versions**. Expand a version to inspect the filename and measured tracks.

- **Play on PC** opens the selected file directly. Choose the Windows default player, VLC or mpv under **Settings → Desktop**. The player must be installed. Opening a file this way bypasses the streaming server and its history.
- **Test stream** reads a small sample and, while sharing, checks whether the server accepts a byte range. It creates no playback session. Try playback on the TV to check decoding and sustained network speed.

### Connect a device

1. Start sharing. In **Connect**, choose **QR code** or **Copy add-on link**. Scan the QR code on a trusted device and copy the complete URL into Nuvio’s add-on manager. The code contains the private link. Keep it out of screenshots.
2. For an enabled personal folder, use that folder’s own code or link. The main link covers movies and TV. See [Personal libraries](#personal-libraries) for the sharing scope.
3. Choose **Run check** to refresh the network information and test the local server. If the saved address is stale, choose the address on the TV’s network in Settings, save it and replace the old add-on URL in Nuvio. Expand **TV can’t connect?** for network and firewall guidance. Cineso leaves firewall rules unchanged.
4. Look for a recent add-on request. This confirms that a device reached the link. Select a Cineso stream and check **Activity → Live** to confirm video transfer.

### Check media tools

Open **Settings → Media tools → Check versions**. **Run test** creates a temporary sample, inspects it with FFprobe and extracts a thumbnail with FFmpeg. No personal clip is needed.

**Install with WinGet** asks Windows Package Manager to install Gyan.FFmpeg for your account. **Repair** requests a forced reinstall of that package. Confirming accepts the source and package agreements. WinGet checks the package hash. If you prefer to supply both tools yourself, place them beside Cineso.exe. These copies take priority, so check their paths if a repair has no effect. Rescan after the tools are working. Direct streaming works without them.

## Activity and parallel streams

**Checking streams** means Nuvio requested available copies. If the TV is playing a movie and you see only this status, open its stream list and select **Cineso**. Autoplay may have picked another provider. Cineso cannot see which outside source the TV chose.

**Connected** indicates a recent request. **Browsing** covers catalogs and metadata. **Streaming** means video bytes moved recently. **Idle** can appear while the player uses its buffer. Each device has a recent throughput graph and peak rate.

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

A row only controls browsing. The main link covers movies, TV shows and anime. Each shared personal folder uses a separate link that grants access to that whole folder. A matched title can contain versions from several folders. To remove access, remove the folder from Cineso and save. Cineso never deletes media.

## Personal libraries

Before saving a new folder in **Organize**, choose how Cineso should read it. Existing folders stay on **Movies and TV** after upgrading. Review any personal footage you previously added to the main library. Changing its type prevents future matching and removes it from the main add-on. It cannot recall old searches, cached player metadata or already downloaded files.

| Type | What appears in Memories |
| --- | --- |
| Personal films | One title per file, even if two names look like different resolutions of one film |
| Memories | A timeline plus albums by relative subfolder. Loose clips at the root form an album for each recording date |
| Other videos | Individual videos labeled with their relative folder and filename |

1. If sharing is running, wait until playback finishes and stop sharing. Choose **Organize → Add folder**, or enter a Windows share path. Select a type and **Save changes**. Pick distinct folders. A folder already contains all its subfolders.
2. Open **Memories**. Filter **Timeline** by folder or year. **On This Day** finds clips from the same month and day in previous years using the PC’s calendar. Use the star to save favorites. A missing recording tag falls back to a date in the filename and then the file modification date. Edit the date to correct it.
3. Select **Edit details** on a clip to change its title, album, recording date, description, location or artwork. Use the same album name to group clips within one source. Empty overrides restore automatic details. **Export JSON** saves portable metadata and selected artwork. **Import JSON** previews it for the current title before saving.
4. To watch on TV, enable **Share through a separate link** on that folder, save and start sharing. Open **Connect → Personal links** and copy the correct link into Nuvio. Albums appear as series with each clip as an episode. Reels and individual clips appear as movies.

### Personal access

Each personal folder starts local to this PC. Cineso skips external title and artwork searches for its files. Enabling personal search lets its add-on return results to Nuvio. **Save history** also requires the global streaming history switch. Both options start off. The live dashboard still reports active traffic. History and search switches do not limit access to the video files.

Anyone on your network with a personal link can read that entire source, including descriptions, locations, filenames, captions and artwork. Keep sensitive footage in separate unshared folders. The network connection is unencrypted. Nuvio or another player may cache data or sync links, queries and watch progress. Stop sharing and reset a personal link in **Connect**, or disable access and save in **Organize**, to revoke it.

Cineso derives personal IDs from the folder and relative path. Renaming the display title preserves the ID. Moving or renaming files can change it. A clip keeps its album episode number when another clip arrives or is removed. Gaps may remain. The reel follows recording order even when an older clip joins later.

## Cover Studio and Memory Reels

Cineso uses a local **FFprobe** for recording dates, duration, orientation and tracks. **FFmpeg** supplies automatic stills, frame selection and reel creation. Use a trusted build including libx264 and AAC. Put both executables beside Cineso.exe or install them on PATH, then relaunch Cineso. These tools are optional and distributed separately. You can still assign a JPEG or PNG up to 8 MB without them.

- In **Edit details → Cover Studio**, scrub to a frame, preview it and use it as a cover or backdrop. For an album the slider uses its first clip. Choose **Save details** to apply the selection.
- In **Memories → Albums**, open an album after inspection finishes. **Create memory reel** renders a new 720p MP4 with stereo audio, padding portrait clips and adding silence when needed. Keep free disk space available for the segments and final file. You can cancel from Memories.
- Use **Play reel** to launch the Windows default MP4 player. The finished file also appears in **Reels** and the folder’s personal add-on. Changes to the source files, order or membership can require a new render.

The originals stay in place. Generated artwork and reels remain in the local Cineso profile under `artwork` and `.reels`. Removing a folder from sharing leaves cached files and previous history on the PC. Keep that profile private.

## Match Studio

For a commercial movie or series, enable matching and open its page. Choose **Match Studio** or **Match title**, enter a search, compare posters and years, then select a result and **Lock match**. You can also enter an IMDb or TMDB ID. **Use automatic** clears the lock. Local **Edit details** overrides apply on top of matched metadata. Assign the same franchise name to display related titles together on their desktop detail pages.

Movie and show posters, backgrounds and logos are cached on disk when available. Keep matching enabled to load stored catalog results when offline. Artwork that has never downloaded and some episode stills may still need internet access.

## Backup and restore

In **Settings → Library backup**, save a new JSON file. It contains folder paths, types, rows, collections, stream preference, matches, local edits, custom artwork and album episode numbers. It excludes link keys, device names, history, generated reels, video files and automatic artwork caches. Store it privately. Exports require a new filename and are limited to 256 MB.

Back up the current library first. Wait for scanning and rendering to finish, stop sharing and select **Restore**. Use a trusted Cineso export. Restore replaces the library configuration, matches and edits in one database transaction. It rotates the main link, clears all personal links and turns off automatic sharing and online matching. Review the paths and settings before enabling either. Reinstall the new links in Nuvio. Keep paths unchanged for the closest match to saved local IDs.

## Group movie versions

Include `Theatrical`, `Extended Cut`, `Director's Cut` or `{edition-Restoration}` alongside the title, year and resolution. Cineso labels the editions in stream choices. Keep supplemental files in `Extras`, `Bonus`, `Trailers` or `Featurettes` so they stay separate from the feature.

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

## Personal collections

Open **Organize → New collection** after saving your folders. To build on an existing row, choose **Rules** beside its name.

1. Choose **Smart** for a collection that updates with your library, or **Hand-picked** to search and select titles yourself. Pick a content type and folder. A personal folder offers videos and albums.
2. Name the collection. Select **Artwork** to choose a JPEG or PNG up to 8 MB. A wide image works well on the collection card.
3. Check the preview. For a hand-picked list, choose **My order** and use the arrows beside the selected titles. You can also sort automatically.
4. Select **Add collection** or **Apply changes**. Drag a row by its handle or use the up and down arrows. Select **Save changes** in Organize to publish your edits.
5. Browse the new row in **Library**, or open **Memories → Collections** for a personal folder. If Nuvio still shows an older layout, refresh the add-on. Some players use their own row order or omit collection artwork.

### Try a smart collection

Choose one of these starters in a blank smart collection. Each one gives you editable rules.

| Starter | How Cineso chooses titles |
| --- | --- |
| Under 90 minutes | A movie copy runs for less than 90 minutes. Cineso uses measured runtime first and falls back to the movie runtime when available. |
| 4K HDR with Atmos | A single file has at least 4K resolution, an HDR signal and an Atmos audio track. |
| Shows without gaps | Regular seasons present in the chosen folders have no known missing episodes. Cineso skips specials and future releases. Without release dates it checks the numbering up to the last local episode. Entirely absent seasons fall outside this check. |

Select **Add rule** for up to 16 conditions. With **Match all**, the same file must satisfy every file condition. If you request English and Atmos, one track must have both. **Match any** accepts any one condition. The folder and any existing preset always apply. Opening a matching title still gives you every available version.

You can also filter by genre, subtitle language, release year, date added, file modification date or personal recording date. **Last N days** includes today and uses UTC calendar days. **On or after** and **On or before** include the day you choose. A missing detail cannot satisfy a condition that needs it. Install FFprobe for measured audio, HDR and runtime details.

### Set a preferred stream

Open **Settings → Streaming → Preferred stream**. The default puts the highest resolution first. Choose a limit of 4K, 1080p or 720p to put the highest resolution within that limit first. If all copies exceed it, Cineso prefers the closest larger version. You can also prefer the smallest file, HDR or SDR. Save to apply the new order to subsequent stream lists. Playback continues and your player can apply its own sorting.

### Share a collection definition

Choose **Export collection** on a collection row and save a new JSON file. It includes the name, rules, sort order, folder type and selected title IDs. Review the name, rules and picks before sharing. Exports omit your add-on links, keys, local folder assignment, artwork and video files.

In **Organize → Import**, open the file, select a local folder if prompted and check the preview before saving. Catalog IDs can match titles across PCs. Local IDs may show as unavailable in another library. For a private copy with folder paths, artwork and stream preferences, use [Library backup](#backup-and-restore).

**Collections only organize browsing.** Creating or importing one leaves sharing settings alone. A personal collection belongs to one folder and stays off the main add-on. Anyone with that folder’s active link can access the whole folder, including videos outside your picks.

## External subtitles

When a directory has exactly one video, a language-only sidecar in its `Subs` or `Subtitles` subfolder also works, for example `Subs/English.srt`. For multiple videos, include the matching filename.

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
- **Unmatched titles** opens the same Match Studio editor used in the library. Online matching must be enabled.
- **Inspection issues** lists files FFprobe could not read. Use Explorer to check incomplete copies or network access.

## Naming episodes

Use a consistent series name and include the premiere year for shows with the same name. Examples of recognized paths follow.

    Example Show (2023)\Season 01\Example Show (2023) S01E01 2160p.mkv
    Example Show (2023)\Season 01\Example Show (2023) S01E01 1080p.mkv
    Example Show (2023)\Season 02\01 - Return.mp4
    Example Show (2023)\Specials\01 - Behind the scenes.mkv
    Example Show (2023) 1x02.mkv
    Example Show (2023) S01E03-E04.mkv

The first two files are separate choices for one episode. A double episode points both episode entries to the full file, without chapter offsets. Season 0 is for specials. For a mixed library, put bare numbers in a season folder under a show folder. Choose **Anime** on a dedicated folder to map absolute numbering. For a series with 12 episodes in season 1 and 24 in season 2, enter `12, 24` in **Episodes per completed season**. Cineso reads `Series - 014 [720p].mkv` as S02E02. Use separate anime roots for different season lengths. Date-only names need explicit episode numbers. Use season and episode numbers matching the catalog.

## Find local videos in Nuvio

Turn on **Match movies and shows** in Settings. Search for a title in Nuvio. For TV, open the season and episode, then select a Cineso stream. The add-on supports IMDb and TMDB series identifiers with season and episode numbers. Other identifiers or alternate episode numbering may not match. You can also open the Cineso rows directly.

The Windows show page lists episodes on disk. Pick a season and expand an episode to see its files. Use **Match Studio** or **Match title** to enter a full series or movie ID such as tt11280740 or tmdb:95396. A manual match affects all versions grouped under that title. **Use automatic** clears the override. **Needs matching** appears at the bottom of the library when matching is on and a title has no ID.

Matching sends title searches and movie or series IDs to Nuvio Catalog. The Windows app loads images from TMDB and caches metadata in SQLite. Artwork may require an internet connection. Without matching, browse local rows by filename.

### Continue Watching

With matching enabled, Cineso uses the movie or show’s IMDb ID when available and its TMDB ID otherwise. TV episodes also include the season and episode numbers. A Cineso row and a Nuvio search result with the same ID share one progress record, even if you switch between 1080p and 2160p. Unmatched files keep their local IDs.

After upgrading from 0.4.0, refresh the Cineso rows in Nuvio if they still show older entries. Older links still work. Cineso cannot merge existing Nuvio history. Check the resume position you want to keep before dismissing an old duplicate.

## Privacy and maintenance

HTTP is unencrypted. Anyone on the network with the link can read your shared videos and their matched subtitles. Only use a trusted private network. Never forward the port to the internet. Your player may sync the link to your account. **Connect → Reset link** rotates the private key for this profile. If you ran an older preview with a separate profile, stop or reset that server too.

If playback fails, make sure both devices are on the same network, the correct server is running and Windows permits private inbound traffic. The address 127.0.0.1 only works on the PC itself. A new IP, port or key requires an updated link. Direct playback depends on the TV player’s codec support.

Cineso keeps its database, key and WebView profile in `%LOCALAPPDATA%\Cineso\Desktop`. If you previously used the media inspection preview, Cineso continues using its existing profile in `%LOCALAPPDATA%\Cineso3`. Keep these folders private.
