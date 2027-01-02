function sw(key, title, text, ico, lock = false) {
  return (
    '<div class="setting">' +
    icon(ico, 20) +
    "<div><h3>" +
    title +
    "</h3><p>" +
    text +
    '</p></div><button role="switch" class="switch" data-do="switch" data-key="' +
    key +
    '" aria-label="' +
    title +
    '" aria-checked="' +
    draft[key] +
    '" ' +
    (lock ? "disabled" : "") +
    "></button></div>"
  );
}

function updatePanel() {
  const u = state.update || {},
    busy = !!u.busy;
  const label =
    u.message ||
    (draft.auto_update ? "Checks on launch and every six hours." : "Automatic checks are off.");
  const restart = u.ready && !state.sharing;
  const button = restart
    ? btn("restartUpdate", "Restart to update", "refresh", "primary", busy)
    : u.ready
      ? ""
      : btn("checkUpdates", busy ? "Checking…" : "Check now", "refresh", "", busy);
  return `<h2 class="group">Updates</h2><div class="panel">
    <div class="setting">${icon(u.failed ? "alert" : u.ready ? "check" : "refresh", 20)}
      <div role="status"><h3>Version ${esc(state.version)}</h3><p>${esc(label)}</p>
      ${u.ready && state.sharing ? "<p>Sharing is active. Installation will wait until sharing stops or Cineso starts again.</p>" : ""}</div>
      ${button}</div>
    ${sw("auto_update", "Automatic updates", "Download signed updates in the background. Cineso never restarts while sharing.", "bolt", busy)}
    ${sw("idle_install", "Install while idle", "Install a verified update after five minutes in the tray with sharing off. Cineso returns to the tray with sharing still off.", "clock", busy || !draft.auto_update)}
    <details id="updateSource" class="updateSource"><summary>GitHub Releases <span>${esc(state.config.update_repo)}</span></summary>
    <div class="field"><label for="update_repo">Public repository</label><input id="update_repo" maxlength="180" spellcheck="false" value="${esc(draft.update_repo)}" ${busy ? "disabled" : ""}>
    <p>Use owner/repository or a GitHub URL. Only releases signed with the Cineso update key are accepted.</p></div></details>
  </div>`;
}

function settings() {
  const c = draft,
    lock = state.sharing,
    off = lock ? " disabled" : "";
  const ips = Array.from(new Set([...state.ips, c.ip]));
  return (
    (lock
      ? '<div class="notice">' +
        icon("lock", 16) +
        "Stop sharing to edit matching or network settings.</div>"
      : "") +
    '<h2 class="group">Library</h2><div class="panel">' +
    sw(
      "online",
      "Match movies and shows",
      "Send movie and TV titles to Nuvio Catalog for search and artwork. Personal folders always stay out of matching.",
      "film",
      lock,
    ) +
    "</div>" +
    '<h2 class="group">Connection</h2><div class="panel fields"><div class="field"><label for="ip">PC address</label><select id="ip"' +
    off +
    ">" +
    ips
      .map(
        (ip) =>
          '<option value="' +
          esc(ip) +
          '" ' +
          (ip === c.ip ? "selected" : "") +
          ">" +
          esc(ip) +
          (ip === "127.0.0.1"
            ? " (this PC only)"
            : state.ips.includes(ip)
              ? ""
              : " (unavailable)") +
          "</option>",
      )
      .join("") +
    '</select></div><div class="field"><label for="port">Port</label><input id="port" type="number" min="1024" max="65535" value="' +
    esc(c.port) +
    '"' +
    off +
    "></div></div>" +
    desktopSettings() +
    '<h2 class="group">Streaming</h2><div class="panel">' +
    preferenceSetting() +
    sw(
      "prevent_sleep",
      "Keep this PC awake during streams",
      "Prevent automatic sleep while streaming and for 90 seconds afterward. The display can turn off.",
      "screen",
    ) +
    sw(
      "keep_history",
      "Save streaming history",
      "Keep the last 100 sessions on this PC, including titles and device addresses. Clear saved sessions in Activity.",
      "clock",
    ) +
    "</div>" +
    '<h2 class="group">Windows</h2><div class="panel">' +
    sw(
      "startup",
      "Launch at sign-in",
      "Start Cineso in the system tray when you sign in to Windows.",
      "bolt",
    ) +
    sw(
      "auto_share",
      "Start sharing at sign-in",
      "Make all shared folders available automatically on this network.",
      "wifi",
      !c.startup,
    ) +
    "</div>" +
    '<h2 class="group">Library backup</h2><div class="panel"><div class="setting">' +
    icon("folder") +
    "<div><h3>Folders, matches and edits</h3><p>Save trusted JSON locally. Links, playback history, videos and reels are excluded.</p></div>" +
    btn("backup", "Back up", null, "", dirty()) +
    btn(
      "restore",
      "Restore",
      null,
      "",
      dirty() || state.sharing || state.progress.busy || !!state.rendering,
    ) +
    "</div></div>" +
    updatePanel() +
    '<p class="footnote">Closing the window keeps Cineso running. Right-click the tray icon to quit.</p><p class="footnote">Cineso is independent of Nuvio and TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</p>' +
    '<footer class="sticky"><p id="pending"></p>' +
    btn("revert", "Discard", null, "quiet", !dirty()) +
    btn("save", "Save changes", null, "primary", !dirty()) +
    "</footer>"
  );
}
