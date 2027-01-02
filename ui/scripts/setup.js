// Wizard, pairing and media tools share the same controls as Connect and Settings.
let setupStep = 1,
  advanceOnSave = false,
  cinemaRequest = 0,
  toolsResult,
  toolsPending = false,
  networkResult,
  waitingQR = "";
function desktopSettings() {
  const check = (key, name, description) =>
    `<label class="prefCheck"><span><b>${name}</b><small>${description}</small></span><input data-pref="${key}" type="checkbox" ${prefs[key] ? "checked" : ""}></label>`;
  return `<h2 class="group">Desktop</h2><div class="panel localPrefs">
 <div class="setting"><div><h3>Appearance</h3><p>Desktop choices are saved immediately.</p></div><select id="theme" aria-label="Theme">${choiceOptions(Object.entries(themes), prefs.theme || "midnight")}</select></div>
 <div class="setting"><div><h3>Local player</h3><p>Use Play on PC beside any version.</p></div><select id="player" aria-label="Local player">${choiceOptions(
   [
     ["default", "Windows default"],
     ["vlc", "VLC"],
     ["mpv", "mpv"],
   ],
   prefs.player || "default",
 )}</select></div>
 ${check("still", "Reduce motion", "Disable artwork transitions and loading animations.")}
 ${check("streams", "Stream notifications", "Show a Windows notification when a session starts or ends.")}
 ${check("newFiles", "New video notifications", "Notify me when the main library gains new files.")}
 <div class="flex">${btn("customHome", "Customize Home", "home", "quiet")}${btn("setupOpen", "Setup guide", "connect", "quiet")}${btn("stats", "Statistics", "stats", "quiet")}</div></div>
 <h2 class="group">Media tools</h2>${toolBox()}`;
}
function toolBox() {
  const p = state.progress,
    t = toolsResult;
  const busy = toolsPending || state.toolsBusy;
  const row = (name, detected, help) => {
    const found = t?.[name.toLowerCase()];
    return `<div class="setting">${icon(detected || found?.ok ? "check" : "film", 18)}<div><h3>${name} <small>${found?.ok ? esc(found.version) : found ? "Check failed" : detected ? "Detected" : "Not found"}</small></h3><p>${help}</p>${found ? `<small class="toolPath">${esc(found.path)}</small>` : ""}</div></div>`;
  };
  return `<section id="mediaTools" class="panel">${row("FFprobe", p.probe, "Measures video, audio, HDR and subtitle details.")}${row("FFmpeg", p.ffmpeg, "Creates cover frames and continuous Memory Reels.")}
 <div class="toolsFooter"><p>${busy ? "Checking media tools…" : esc(t?.error || t?.test?.error || (t?.test?.ok ? "Inspection and thumbnail tests passed." : t?.installer === false ? "Install Windows App Installer or place both executables beside Cineso." : "Both are optional for direct streaming."))}</p>
 <div class="flex">${btn("detect", "Check versions", "refresh", "quiet", busy)}${btn("test", "Run test", "play", "", busy)}${btn("install", "Install with WinGet", "plus", "", busy || state.progress.busy)}${btn("repair", "Repair", null, "quiet", busy || state.progress.busy)}</div></div></section>`;
}
function task(op, id = "", extra = {}) {
  const request = ++cinemaRequest;
  post("cinemaTask", { op, id, request, ...extra });
  return request;
}
let qrTicket, fileTicket;
function showQR(path = "") {
  waitingQR = path || "main";
  showPanel("Private add-on link", '<div id="qrCode"><p>Generating code on this PC…</p></div>');
  qrTicket = task("qr", path);
}
function drawQR(data) {
  const el = $("#qrCode");
  if (!el || !$("#sheet").open || !state.sharing) return;
  if (data.error) {
    el.textContent = data.error;
    return;
  }
  const w = data.width;
  const path = data.cells
    .map((v, i) => (v ? `M${i % w} ${Math.floor(i / w)}h1v1h-1z` : ""))
    .join("");
  el.innerHTML = `<svg role="img" aria-label="Private add-on URL" viewBox="-4 -4 ${w + 8} ${w + 8}" shape-rendering="crispEdges"><rect x="-4" y="-4" width="100%" height="100%" fill="white"/><path d="${path}" fill="black"/></svg>
 <h3>${waitingQR === "main" ? "Movies and TV" : esc(leaf(waitingQR))}</h3>
 <p>Scan on a trusted device and copy the URL into Nuvio’s add-on manager. Keep this code private. It grants access to ${waitingQR === "main" ? "the main library" : "this entire personal folder"}.</p>
 <p id="qrNotice" aria-live="polite"></p>`;
  contactUpdate();
}
function contactUpdate() {
  const manifest = currentLive().manifests || {};
  if ($("#qrNotice"))
    $("#qrNotice").textContent =
      manifest[waitingQR] != null
        ? "A device requested this add-on " + lastSeen(manifest[waitingQR]).toLowerCase()
        : "Waiting for a device to request this link…";
  if ($("#reachStatus"))
    $("#reachStatus").textContent =
      manifest.main != null
        ? "Add-on requested " + lastSeen(manifest.main).toLowerCase()
        : "No recent request for the main link";
  if ($("#liveSetup"))
    $("#liveSetup").textContent = currentLive().sessions.length
      ? "Cineso received a playback request."
      : "Waiting for a local stream…";
}
function diagnostics() {
  const c = state.config,
    n = networkResult,
    stale = !state.ips.includes(c.ip);
  const ok = n && n.ip === c.ip && n.port === c.port && n.sharing === state.sharing;
  return `<div class="panel diag"><div class="setting">${icon("wifi", 20)}<div><h3>Connection check</h3><p id="reachStatus"></p><p>${stale ? "This PC’s address changed. Select the new address in Settings, save, then reinstall your link." : state.ips[0] && state.ips[0] !== c.ip ? "Suggested address " + esc(state.ips[0]) + ". Choose the address on your TV’s network." : "Use this PC’s private address on the same network as your TV."}</p></div>${btn("network", "Run check", "refresh")}</div>
 <div id="netReport" role="status">${ok ? networkText(n) : ""}</div>
 <details><summary>TV can’t connect?</summary><p>Use the same trusted Wi-Fi or Ethernet network. Guest isolation and VPNs can block connections. In Windows Security, allow Cineso through the firewall on private networks only. Keep port ${esc(c.port)} closed to the internet.</p><p>If your PC’s address, port or private link changed, remove the old add-on in Nuvio and install the new link.</p></details></div>`;
}
function networkText(n) {
  return esc(
    n.error ||
      (!n.valid
        ? "Address unavailable. Choose a current address in Settings."
        : n.sharing
          ? n.reachable
            ? "Manifest available on this PC in " +
              n.elapsed +
              " ms. Confirm access from the TV separately."
            : "Could not open the local add-on. Check the address and port."
          : n.available
            ? "Port available. Start sharing when ready."
            : "Port unavailable. Close another server or choose a different port.") +
        (n.ips?.length ? " Interfaces on this PC / " + n.ips.join(" / ") : ""),
  );
}
function receiveTask(msg) {
  const { op, request, data } = msg;
  if (op === "qr") {
    if (request === qrTicket) drawQR(data);
    return;
  }
  if (op === "file") {
    if (request === fileTicket && $("#fileResult"))
      $("#fileResult").textContent =
        data.error ||
        "Read " +
          fmt(data.bytes) +
          " in " +
          data.elapsed +
          " ms. " +
          (data.range == null
            ? "Start sharing this folder to test seeking."
            : data.range
              ? "The server accepted a byte range."
              : "The server could not confirm range support.");
    return;
  }
  if (op === "network") {
    networkResult = data;
    if (data.ips) state.ips = data.ips;
    if ($("#netReport")) $("#netReport").textContent = networkText(data);
    return;
  }
  if (op === "play" || op === "trailer") {
    if (data?.error) toast(data.error);
    return;
  }
  toolsPending = false;
  state.toolsBusy = false;
  toolsResult = data;
  if ($("#mediaTools")) $("#mediaTools").outerHTML = toolBox();
  else toast(data.error || "Media tool check complete");
}
function setup() {
  const steps = ["Welcome", "Folders", "Media", "Connect", "Play"];
  const next = btn("walk:next", "Continue", "chevron", "primary");
  const back = btn("walk:back", "Back", "back", "quiet");
  const finish = btn("walk:done", "Open Cineso", "home", "primary");
  let content = "";
  switch (setupStep) {
    case 1:
      content = `<div class="welcome"><svg viewBox="0 0 410 184" class="projection" aria-hidden="true">
<defs><linearGradient id="beam"><stop stop-color="#ffb77c" stop-opacity=".46"/><stop offset=".99" stop-color="#ffbc83" stop-opacity=".06"/></linearGradient></defs>
<rect x="193" y="10" rx="12" width="205" height="134" fill="#221e20" stroke="#645044" stroke-width="3"/>
<path d="M270 158h50m-25-13v12" stroke="#786055" stroke-width="4" stroke-linecap="round"/>
<path d="M74 105 212 24H380v106H212L74 121Z" fill="url(#beam)"/>
<g transform="translate(269 48) scale(.88)">${$(".brand svg").innerHTML}</g>
<g fill="#39271e" stroke="#f5b77c" stroke-width="3"><rect x="18" y="97" width="62" height="48" rx="8"/><circle cx="34" cy="78" r="17"/><circle cx="73" cy="70" r="23"/><path d="M80 108l17-8v29l-17-6z"/></g>
<path d="M34 75v6m39-15v8M36 146l-8 13m34-13 8 13" stroke="#ffc084" stroke-width="5" stroke-linecap="round"/></svg>
<h1>Welcome to Cineso</h1><p>Bring movies, shows and home videos from this PC or a Windows share to your TV. You choose when sharing starts.</p>${next}${btn("walk:done", "Skip setup", null, "quiet")}</div>`;
      break;
    case 2:
      content = `<h1>Choose your folders</h1><p>Pick a type for each folder. Use Memories for personal videos that should stay out of online matching.</p>${organize().split('<section class="collectionIntro">')[0]}`;
      break;
    case 3:
      content = `<h1>Set up your library</h1>${setupStep === 3 && state.config.folder ? scanInfo() : ""}<div class="panel">${sw("online", "Match movies and shows", "Send title searches to Nuvio Catalog for posters and metadata. Personal folders are excluded.", "film", state.sharing)}</div>${toolBox()}`;
      break;
    case 4:
      content = `<h1>Connect your TV</h1>${scanInfo()}<div class="panel fields"><label class="field">PC address<select id="ip" ${state.sharing ? "disabled" : ""}>${choiceOptions(
        [...new Set([...state.ips, draft.ip])].map((ip) => [
          ip,
          ip + (ip === state.ips[0] ? " (suggested)" : ""),
        ]),
        draft.ip,
      )}</select></label></div>
 ${dirty() ? btn("wizardSave", "Save address", "check", "primary") : state.sharing ? connect() : btn("toggle", "Start sharing", "play", "primary", !state.progress.valid)}${!state.sharing ? diagnostics() : ""}`;
      break;
    case 5:
      content = `<h1>Try a local stream</h1>${scanInfo()}<p>Open your title in Nuvio and choose a stream labeled Cineso. Autoplay may select another provider.</p><div class="notice" id="liveSetup" role="status"></div>`;
  }
  return `<section class="guide"><div class="setupSteps">${steps.map((name, i) => `<span ${i === setupStep - 1 ? 'aria-current="step"' : ""}>${i + 1} / ${name}</span>`).join("")}</div>${content}
 <div class="walkbar">${setupStep > 1 ? back : ""}${setupStep === 1 ? "" : setupStep !== 5 ? btn("walk:done", "Skip setup", null, "quiet") : finish}${setupStep > 1 && setupStep < 5 ? btn("walk:next", dirty() ? "Save and continue" : "Continue", "chevron", "primary", waiting || (!draft.folder && setupStep === 2)) : ""}</div></section>`;
}
function scanInfo() {
  const p = state.progress;
  return `<p class="scanInfo" role="status">${p.busy ? "Scanning" : "Library"} / ${count(state.movies.length, "title")} / ${count(clips().filter((m) => !m.meta.album).length, "personal video")}${p.pending ? " / " + p.pending + " remaining" : ""}</p>`;
}
function walk(action) {
  if (action === "done") {
    storePrefs({ guided: true });
    go("home");
    return;
  }
  if (action === "next" && dirty()) {
    advanceOnSave = true;
    saveDraft();
    return;
  }
  setupStep = Math.max(1, Math.min(5, setupStep + (action === "next" ? 1 : -1)));
  render();
  $("main").scrollTop = 0;
}
