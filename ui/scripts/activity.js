let activityTab = "live";
const currentLive = () => state.live || { sessions: [], devices: {}, total: 0, mbps: 0, rates: [] };
const friendlyName = (ip) => state.names?.[ip] || ip;
function elapsed(seconds) {
  const n = Math.floor(seconds);
  return (
    (n >= 3600 ? Math.floor(n / 3600) + ":" : "") + pad(Math.floor(n / 60) % 60) + ":" + pad(n % 60)
  );
}
function rate(value) {
  return (value > 0 && value < 0.1 ? "<0.1" : value.toFixed(1)) + " Mbps";
}
function lastSeen(age) {
  if (age == null) return "Offline";
  if (age < 5) return "Just now";
  return age < 60 ? age + "s ago" : Math.floor(age / 60) + "m ago";
}
function activityTabs() {
  return (
    '<div class="activityTabs" role="group" aria-label="Activity view">' +
    [
      ["live", "Live"],
      ["devices", "Devices"],
      ["history", "History"],
    ]
      .map(
        ([k, label]) =>
          '<button data-do="activityTab" data-id="' +
          k +
          '" aria-pressed="' +
          (k === activityTab) +
          '">' +
          label +
          "</button>",
      )
      .join("") +
    "</div>"
  );
}
function traffic(live) {
  const samples = live.rates.slice(-60),
    top = Math.max(1, ...samples);
  const points = samples.map((r, i) =>
    [(((60 - samples.length + i) / 59) * 600).toFixed(1), (60 - (54 * r) / top).toFixed(1)].join(
      ",",
    ),
  );
  const transfers = live.sessions.reduce((n, s) => n + s.transfers, 0);
  return `<div class="trafficTop"><div><h2>Network output</h2><span>${fmt(live.total)} since sharing started</span></div>
    <div><strong>${esc(rate(live.mbps))}</strong><span>${count(transfers, "open transfer")}</span></div></div>
    <svg class="trafficChart" viewBox="0 0 600 62" preserveAspectRatio="none" role="img" aria-label="Output over the last minute, peak ${esc(rate(Math.max(0, ...samples)))}">
    <defs><linearGradient id="outputFill" x1="0" y1="0" x2="0" y2="1"><stop stop-color="var(--ok)" stop-opacity=".23"/><stop offset="1" stop-color="var(--ok)" stop-opacity="0"/></linearGradient></defs>
    <path d="M0 6H600 M0 33H600 M0 60H600" stroke="var(--line)" stroke-width="1"/>
    ${
      points.length > 1
        ? `<polygon points="${points[0].split(",")[0]},60 ${points.join(" ")} 600,60" fill="url(#outputFill)"/>
    <polyline points="${points.join(" ")}" fill="none" stroke="var(--ok)" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>`
        : ""
    }</svg>
    <div class="trafficAxis"><span>60s ago</span><span>Peak ${esc(rate(Math.max(0, ...samples)))}</span><span>Now</span></div>`;
}
function renameButton(ip) {
  return `<button class="quiet" data-do="nameDevice" data-ip="${esc(ip)}" aria-label="Rename ${esc(friendlyName(ip))}">Rename</button>`;
}
function sessionSpeed(s) {
  if (!s.transfers && s.quiet >= 5) return "Last data " + lastSeen(s.quiet);
  return rate(s.mbps);
}
function sessionRow(s, index) {
  return `<details class="session" id="stream-${esc(s.ip)}-${esc(s.video_id || index)}">
    <summary>${poster(s)}
      <div class="sessionTitle">
        <div class="peer">${icon("screen", 16)}<b>${esc(friendlyName(s.ip))}</b></div>
        <h3 title="${esc(s.title)}">${esc(s.title)}</h3>
        <p>${esc(joinInfo(["Direct play", s.quality, s.media?.split("\n")[0].split("  /  ").slice(0, 3).join("  /  ")]))}</p>
      </div>
      <div class="streamNumbers"><strong data-speed>${esc(sessionSpeed(s))}</strong>
        <span data-volume>${fmt(s.bytes)} sent</span><span data-time>${elapsed(s.duration)}</span>
      </div>${icon("down", 16)}
    </summary>
    <div class="streamBody"><div class="heading"><b>${esc(s.file)}</b>${renameButton(s.ip)}</div>
      <p>${esc(joinInfo([s.ip, fmt(s.size, 2), s.media]))}</p>
      <p data-extra>${streamExtra(s)}</p>
    </div>
  </details>`;
}
function streamExtra(s) {
  return (
    (s.transfers ? count(s.transfers, "open transfer") : "Last transfer " + lastSeen(s.quiet)) +
    "  /  Peak " +
    esc(rate(s.peak))
  );
}
function nowPlaying(live) {
  if (!state.sharing)
    return empty(
      "screen",
      "Sharing is off",
      "Start sharing to see devices, streams and network activity here.",
      state.progress.valid
        ? btn("toggle", "Start sharing", "play", "primary")
        : btn("organize", "Choose folders", "folder", "primary"),
    );
  const sessions = live.sessions;
  return `<div id="traffic">${traffic(live)}</div><div id="peerPanel">${livePeers(live, true)}</div>${
    sessions.length
      ? `<div class="heading nowHeading"><h2>Now playing</h2><small>${count(sessions.length, "stream")}${state.awake ? "  /  Keeping PC awake" : ""}</small></div>
     <div class="streamList">${sessions.map(sessionRow).join("")}</div>`
      : empty(
          "screen",
          "Ready for playback",
          "Play a Cineso stream in Nuvio to see it here.",
          btn("connect", "Connect a device", "connect"),
        )
  }
    ${state.powerError ? '<p role="alert">Windows could not change the sleep request. Check your power settings.</p>' : ""}
    <p class="footnote">Each device and file counts as one stream. Requests can overlap during seeks. Times reflect server activity. Streams stay visible for 90 seconds after the last transfer.</p>`;
}
function deviceRows(live) {
  const peers = [
    ...new Set([
      ...live.sessions.map((s) => s.ip),
      ...Object.keys(live.devices),
      ...Object.keys(state.names || {}),
      ...(state.history || []).map((r) => r.ip),
    ]),
  ];
  if (!peers.length)
    return empty(
      "screen",
      "No devices yet",
      "Open your Cineso add-on in Nuvio to see devices here.",
      btn("connect", "Connection guide", "connect"),
    );
  return `<div id="peerPanel">${livePeers(live)}</div><div class="deviceList">${peers
    .map((ip) => {
      const n = live.sessions.filter((s) => s.ip === ip).length;
      return `<div class="deviceRow">${icon("screen", 23)}<div><h3>${esc(friendlyName(ip))}</h3>
      ${state.names?.[ip] ? `<p>${esc(ip)}</p>` : ""}</div>
      <span class="${n ? "online" : ""}">${n ? count(n, "stream") : lastSeen(live.devices[ip])}</span>${renameButton(ip)}</div>`;
    })
    .join(
      "",
    )}</div><p class="footnote">Devices are identified by network address. Names stay on this PC. Recent requests are shown for five minutes. An address can change or be shared by several players.</p>`;
}
function historyRows() {
  const rows = state.history || [];
  if (!rows.length)
    return empty(
      "clock",
      state.config.keep_history ? "No recent streams" : "History is paused",
      state.config.keep_history
        ? "Completed streaming sessions will appear here."
        : "Turn on streaming history in Settings to save future sessions.",
      btn("settings", "Settings", "settings"),
    );
  return `<div class="heading"><h2>Recent streams</h2>${btn("clearHistory", "Clear history", null, "quiet")}</div>
    <div class="logList">${rows
      .map(
        (r) => `<div class="logRow">
    <div><h3>${esc(r.title)}</h3><p>${esc(joinInfo([friendlyName(r.ip), r.quality]))}</p></div>
    <time>${esc(new Date(r.started * 1000).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }))}</time>
    <span>${elapsed(r.duration)}</span><span>${fmt(r.bytes)}</span></div>`,
      )
      .join("")}</div>
    <p class="footnote">${state.config.keep_history ? "The last 100 sessions are saved on this PC." : "History is paused."} Clearing this list leaves Nuvio watch progress untouched.</p>`;
}
function activityPage() {
  const live = currentLive();
  return `<div id="activityBody">${activityTab === "devices" ? deviceRows(live) : activityTab === "history" ? historyRows() : nowPlaying(live)}</div>`;
}
function markActivity() {
  const b = $('nav [data-do="activity"]');
  if (!b) return;
  const n = currentLive().sessions.length;
  b.classList.toggle("hasStreams", n > 0);
  b.title = n ? count(n, "active stream") : "Streaming activity";
}
function updateActivity(msg) {
  if (!state || !state.sharing) return;
  const prev = currentLive();
  state.live = msg.live;
  state.awake = msg.awake;
  const changed = state.powerError !== msg.powerError;
  state.powerError = msg.powerError;
  if (msg.history) state.history = msg.history;
  if (msg.error && msg.error !== state.error) {
    state.error = msg.error;
    render();
    return;
  }
  markActivity();
  updatePeers();
  if (page !== "activity") return;
  const live = currentLive();
  const keys = (x) => JSON.stringify(x.sessions.map((s) => [s.ip, s.video_id, s.file, s.started]));
  if (activityTab === "history") {
    if (msg.history) render();
    return;
  }
  if (changed || keys(prev) !== keys(live)) {
    render();
    return;
  }
  if (activityTab === "devices") {
    if (JSON.stringify(Object.keys(prev.devices)) !== JSON.stringify(Object.keys(live.devices)))
      render();
    else
      for (const b of document.querySelectorAll(".deviceRow button")) {
        const text = b.previousElementSibling;
        if (!text.classList.contains("online"))
          text.textContent = lastSeen(live.devices[b.dataset.ip]);
      }
    return;
  }
  if (
    JSON.stringify(Object.keys(prev.peers || {})) !== JSON.stringify(Object.keys(live.peers || {}))
  ) {
    render();
    return;
  }
  if ($("#traffic")) $("#traffic").innerHTML = traffic(live);
  document.querySelectorAll(".session").forEach((el, i) => {
    const s = live.sessions[i];
    el.querySelector("[data-speed]").textContent = sessionSpeed(s);
    el.querySelector("[data-volume]").textContent = fmt(s.bytes) + " sent";
    el.querySelector("[data-time]").textContent = elapsed(s.duration);
    el.querySelector("[data-extra]").innerHTML = streamExtra(s);
  });
}
function activityAction(action, button) {
  if (action === "activityTab") {
    activityTab = button.dataset.id;
    render();
    $("main").scrollTop = 0;
  } else if (action === "nameDevice") {
    const ip = button.dataset.ip;
    ask("Name this device", ip + "  /  Leave the name blank to use the address.", "Save name", () =>
      post("renameDevice", { ip, name: $("#deviceName").value.trim() }),
    );
    const input = $("#deviceName");
    input.hidden = false;
    input.value = state.names?.[ip] || "";
    input.select();
  } else if (action === "clearHistory") {
    ask(
      "Clear streaming history?",
      "Remove completed streaming sessions from this PC. Your device names and Nuvio progress will stay unchanged.",
      "Clear history",
      () => post(action),
    );
  } else return false;
  return true;
}
