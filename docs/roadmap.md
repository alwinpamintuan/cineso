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

## 0.6.0 / Intelligent Library

- [ ] Build Match Studio with poster comparisons, candidate years, metadata overrides and locked matches.
- [ ] Distinguish theatrical cuts, extended editions, movie franchises, trailers and bonus features.
- [ ] Improve anime numbering, absolute episode mapping and subtitle discovery.
- [ ] Index changed files incrementally and keep artwork available offline.
- [ ] Back up and restore library settings, matches and collections.

## 0.7.0 / Personal Collections

- [ ] Combine folder, quality, HDR, audio, language, genre, runtime, date and episode completeness rules.
- [ ] Create hand-picked collections with custom artwork.
- [ ] Reorder rows by dragging and choose stream quality preferences.
- [ ] Import and export collection definitions without including private add-on links.

Example rows include movies under 90 minutes, 4K HDR movies with Atmos and shows with no known missing episodes.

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
