# Cineso roadmap

[Project home](../README.md) / [User guide](guide.md) / [Releases](https://github.com/alwinpamintuan/cineso/releases)

Cineso should let you add a folder once and then watch from the TV. The Windows app stays lightweight, works without a Cineso account and keeps your media under your control.

Future milestones describe priorities. Their scope can change as we test with more libraries, players and networks.

## 0.4.1 / Shared watch progress

Released. Matched movies, series and episodes use consistent identifiers across Cineso rows and Nuvio search. Each file remains a separate stream choice.

## 0.5.0 / Now Playing

- [x] See simultaneous streams, posters, filenames, transfer counts and session duration.
- [x] See per-stream speeds, combined network output and the last minute of activity.
- [x] Name devices, inspect recent connections and manage local streaming history.
- [x] Indicate activity in the Windows tray and optionally prevent automatic sleep during streams.
- [x] Install signed updates automatically while idle with sharing off.
- [x] Test simultaneous playback, overlapping byte ranges, seeks and disconnects.

[How activity works](guide.md#activity-and-parallel-streams)

## 0.6.0 / Your Library

- [x] Pick a library type for every new folder. Keep personal films, memories and other videos out of online matching.
- [x] Give each personal folder an optional separate link, search switch and local history switch.
- [x] Browse Timeline, Albums, Favorites, On This Day and Memory Reels.
- [x] Group memories by subfolder or recording date. Keep stable local clip and episode IDs across rescans.
- [x] Detect recording dates and portrait video. Generate local stills, select frames in Cover Studio or import artwork.
- [x] Edit titles, descriptions, years, locations and albums. Import and export individual JSON records.
- [x] Render a continuous MP4 from an album, including clips without audio.
- [x] Compare posters and years in Match Studio, lock a catalog match and apply local overrides.
- [x] Label editions and bonus videos, group movies by franchise and map absolute episodes with season lengths.
- [x] Discover language-only sidecars for single-video folders and refresh changed files incrementally.
- [x] Cache movie and show artwork for offline use. Back up and restore folders, rows, matches and edits.

[Personal libraries](guide.md#personal-libraries) / [Match Studio](guide.md#match-studio) / [Backup and restore](guide.md#backup-and-restore)

## 0.7.0 / Personal Collections

- [x] Combine up to 16 conditions with **Match all** or **Match any** and preview matching titles. Choose a folder, resolution, HDR format, audio format, audio or subtitle language, genre, runtime, year, date and episode gaps.
- [x] Start with **Under 90 minutes**, **4K HDR with Atmos** or **Shows without gaps**.
- [x] Pick titles by hand, arrange them in order and add custom artwork. Keep collections of personal videos and albums inside their own folder.
- [x] Drag rows into place or use the arrows. Choose which stream appears first without hiding other copies.
- [x] Import and export collection definitions without private add-on links, keys, folder assignments or artwork. Keep local artwork and preferences in library backups.

[Collection guide](guide.md#personal-collections) / [Release notes](https://github.com/alwinpamintuan/cineso/releases/tag/v0.7.0)

## 0.8.0 / The Cinema Experience

- [ ] Guide first-time setup from choosing a folder to playing a title.
- [ ] Pair by QR code and diagnose private network connectivity.
- [ ] Simplify FFprobe setup and verification.
- [ ] Refine title and episode views, tray controls and transitions.
- [ ] Improve keyboard navigation, display scaling, contrast and reduced-motion support.

## 0.9.0 / Reliability and Distribution

- [ ] Offer an installer, uninstaller and portable build. Explore Windows Authenticode signing subject to certificate availability.
- [ ] Reconnect to a NAS after outages, detect changes to the PC address and recover after unexpected exits.
- [ ] Test database migration and recovery with backups.
- [ ] Add per-device access controls and diagnostic exports that omit private information.
- [ ] Separate stable and beta update channels and automate release preparation.
- [ ] Benchmark large libraries and concurrent high-bitrate streams on representative networks.

## 1.0 / Public release criteria

- [ ] A first-time user can start watching within five minutes.
- [ ] The desktop stays responsive with 10,000 titles.
- [ ] Update tests cover streaming, pausing, seeking, disconnects and automatic restart safety.
- [ ] Sign-in restores sharing reliably and temporary NAS outages preserve the index.
- [ ] Verify movie and episode progress across supported Nuvio playback paths on real devices.
- [ ] Core features work without a Cineso account.
- [ ] Publish a download page, setup instructions, troubleshooting and recovery guides.

## Beyond 1.0

Explore a headless server for Linux, Docker and NAS devices, a local browser remote, personal viewing insights, multi-server libraries and optional hardware transcoding. Direct playback and local control remain the defaults.
