# Cineso

## Platform

Windows x64 desktop utility. Cineso is an independent media server that works with Nuvio on the same home network.

## User and job

The owner keeps movies and series on a Windows PC or accessible SMB share and watches them on a TV. They need to find local copies through ordinary movie search, choose a version, and keep the desktop window closed during playback.

Personal videos should stay on the PC until their owner explicitly shares a folder. Keep individual clips, albums and generated reels usable independently of online matching. Changes to the main link must never grant access to a personal source.

## Behavior

Each folder is read-only from the server's perspective. Movies are grouped by title and year. TV shows are grouped by series, season and episode. Multiple folders can contribute versions. The owner can choose the name, order, type, source and sorting of catalog rows. Each file remains a distinct playback choice. Preserve existing private URLs and library identifiers across upgrades wherever possible. Keep the source, matching preference and trusted network address visible and editable.

The app closes to the tray. Launching and sharing at sign-in are independent opt-ins. The app never installs a system service or configures the firewall.

## Inspection and library health

The media scanner checks file headers locally and reuses cached results when size and modification time are unchanged. Keep measured facts distinct from filename hints. Each external subtitle belongs to one stream. Smart rows filter the browsing catalog and leave the choice of versions intact. The library health view supports explicit comparisons, matching and file inspection. Media files remain read-only.

## Activity

Multiple devices can stream independently. Activity groups requests by device address and file, with a separate count of open transfers. Preserve Nuvio’s ownership of playback position. Keep device labels and optional session history local. Updates must never stop a sharing server to restart the app.

The desktop can recommend titles using local history and library metadata. Keep personal anniversaries and Windows notifications opt-in. Show when a device requests stream choices even if no video follows. Treat video transfer as evidence of server activity. The selected external provider, playback position and TV decoder state are unknown.

## Stack

Rust application with Windows notification area controls, an embedded desktop WebView2 interface, SQLite metadata storage and a private HTTP add-on. No external UI server or JavaScript runtime installation is required.
