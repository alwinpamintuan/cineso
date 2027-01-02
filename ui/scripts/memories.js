// The main library and personal folders have different access and search scopes.
const libraryKinds = {
  mixed: "Movies and TV",
  movies: "Movies",
  shows: "TV shows",
  anime: "Anime",
  films: "Personal films",
  memories: "Memories",
  videos: "Other videos",
};
const localType = (k) => ["memories", "films", "videos"].includes(k);
const leaf = (p) => p.split(/[\\/]/).filter(Boolean).pop() || p;
const personalPaths = (c) => sources(c).filter((p) => localType(c.sources?.[p]?.kind));
function roots(folders, locked) {
  return folders
    .map((p, i) => {
      const s = draft.sources?.[p] || {},
        k = s.kind ?? "mixed",
        personal = localType(k);
      const check = (field, label, disabled = false) =>
        `<label class="checkOpt"><input type="checkbox" data-path="${i}" data-field="${field}" ${s[field] ? "checked" : ""} ${disabled || locked ? "disabled" : ""}>${label}</label>`;
      return `<section class="folderRow">
      <div class="setting">${icon(personal ? "lock" : "folder", 20)}<div><h3>${esc(p)}</h3><p>${!k ? "Select a library type" : personal ? (s.share ? "Separate personal link" : "Only on this PC") : "Main add-on link"}</p></div>
        <select data-path="${i}" data-field="kind" aria-label="Library type for ${esc(p)}" ${locked ? "disabled" : ""}>${!k ? '<option selected disabled value="">Choose type</option>' : ""}${Object.entries(
          libraryKinds,
        )
          .map(
            ([v, label]) => `<option value="${v}" ${v === k ? "selected" : ""}>${label}</option>`,
          )
          .join("")}</select>
        ${locked ? "" : ib("removeFolder:" + i, "close", "Remove folder")}</div>
      ${
        personal
          ? `<div class="grants"><p>${k === "memories" ? "Subfolders become albums. Loose clips are grouped by recording date." : k === "films" ? "Each film has its own cover and description." : "Browse by relative folder and filename."} Online matching stays off.</p>
        ${check("share", "Share through a separate link")}${check("search", "Allow Nuvio search", !s.share)}${check("history", "Save history", !s.share || !draft.keep_history)}
      </div>`
          : k === "anime"
            ? `<label class="grants">Episodes per completed season<input data-path="${i}" data-field="seasons" placeholder="12, 24, 12" value="${esc((s.seasons || []).join(", "))}" ${locked ? "disabled" : ""}><p>For absolute numbering, 12 means episode 13 starts season 2.</p></label>`
            : ""
      }
    </section>`;
    })
    .join("");
}
document.addEventListener("change", (e) => {
  const t = e.target;
  if (t.dataset.path === undefined || state.sharing) return;
  const p = sources(draft)[+t.dataset.path],
    field = t.dataset.field;
  if (!p) return;
  draft.sources ??= {};
  if (field === "kind") {
    draft.sources[p] = { kind: t.value, share: false, search: false, history: false, seasons: [] };
    draft.rows = draft.rows.filter((r) => r.source !== p || personalRow(r) === localType(t.value));
  } else if (field === "seasons") {
    draft.sources[p].seasons = t.value.trim()
      ? t.value
          .trim()
          .split(/[,\s]+/)
          .map(Number)
      : [];
  } else {
    draft.sources[p][field] = t.checked;
    if (field === "share" && !t.checked)
      Object.assign(draft.sources[p], { history: false, search: false });
  }
  render();
});
function personalLinks() {
  const paths = personalPaths(state.config);
  if (!paths.length) return "";
  return `<div class="heading"><h2>Personal links</h2></div>
    <p>Each link grants access to one folder, including its albums and reels. Keep it on a trusted network. Manage access in Organize.</p>
    <div class="panel">${paths
      .map((p, i) => {
        const s = state.config.sources[p];
        return `<div class="setting">${icon("lock")}<div><h3>${esc(leaf(p))}</h3><p>${esc(p)}</p></div>${s.share ? ib("resetPrivate:" + i, "refresh", "Reset this link", "quiet" + (state.sharing ? " dormant" : "")) + btn("qr:" + i, "QR", "qr", "quiet", !state.sharing) + btn("personalCopy:" + i, "Copy link", "copy", "", !state.sharing) : "<small>Only on this PC</small>"}</div>`;
      })
      .join("")}</div>`;
}
let memoryTab = "timeline",
  memoryPath = "",
  memoryYear = "",
  memoryID = "",
  memoryParent = "",
  memoryScroll = 0;
const clips = () => state.personal || [];
const memoryItem = (id) => clips().find((x) => x.id === id);
function calendar() {
  const d = new Date();
  return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate());
}
const onThisDay = (x, today = calendar()) =>
  !!x.meta.date && x.meta.date < today && x.meta.date.slice(4) === today.slice(4);
function dateLabel(d, year = true) {
  if (!d) return "";
  return new Date(d + "T12:00:00").toLocaleDateString(undefined, {
    month: "long",
    day: "numeric",
    year: year ? "numeric" : undefined,
  });
}
function lengthLabel(x) {
  const n = Math.round(x.versions.reduce((sum, v) => sum + (v.media?.duration || 0), 0));
  return n
    ? (n >= 3600 ? Math.floor(n / 3600) + ":" : "") +
        pad(Math.floor(n / 60) % 60) +
        ":" +
        pad(n % 60)
    : "";
}
function memoryTile(x) {
  const m = x.meta;
  return `<article class="moment">
    <button class="momentOpen" data-do="moment" data-id="${x.id}"><div class="stillFrame ${m.portrait ? "portrait" : ""}">
      ${icon(m.album ? "library" : "film", 30)}${img(m.poster || m.background, "cover")}
      <small>${m.album ? count(x.versions.length, "clip") : m.reel ? "Reel" : lengthLabel(x)}</small>
    </div><h3 title="${esc(m.name)}">${esc(m.name)}</h3><p>${esc([dateLabel(m.date), m.location].filter(Boolean).join(" / "))}</p></button>
    ${m.reel ? "" : `<button class="starred" data-do="star" data-id="${x.id}" aria-label="Favorite ${esc(m.name)}" aria-pressed="${!!m.favorite}">${icon("star", 16, !!m.favorite)}</button>`}
  </article>`;
}
function memoryGrid(items) {
  return `<div class="moments">${items.map(memoryTile).join("")}</div>`;
}
function memoryDetail(x) {
  const m = x.meta,
    v = x.versions[0];
  const children = m.album ? x.versions.map((v) => memoryItem(v.id)).filter(Boolean) : [];
  const reel = m.reelId && memoryItem(m.reelId);
  return `<div class="actionbar">${btn("memBack", memoryParent ? "Album" : "Memories", "back", "quiet")}
    ${m.reel ? "" : btn("note:" + x.id, "Edit details", "settings", "quiet")}</div>
    <section class="memoryHero ${m.portrait ? "portrait" : ""}">${img(m.background || m.poster, "cover")}
      <div><small>${esc([dateLabel(m.date), m.album ? count(children.length, "clip") : lengthLabel(x), m.portrait ? "Portrait" : ""].filter(Boolean).join(" / "))}</small>
      <h1>${esc(m.name)}</h1><p>${esc(m.description)}</p>
      ${
        m.album
          ? reel
            ? btn("playReel:" + reel.id, "Play reel", "play", "primary")
            : btn(
                "reel:" + x.id,
                "Create memory reel",
                "film",
                "primary",
                !!state.rendering || !state.progress.ffmpeg || !state.progress.probe,
              )
          : btn("reveal:" + v.id, "Show in Explorer", "reveal", "")
      }</div></section>
    ${!m.album && m.reel ? btn("playReel:" + x.id, "Play reel", "play", "primary") : ""}
    ${m.album ? `<p class="footnote">${reel ? "The reel is ready. Shared albums also appear in the Memory Reels row." : !state.progress.ffmpeg || !state.progress.probe ? "Install FFmpeg and FFprobe for reels." : "Create one continuous 720p MP4 in Cineso’s local cache. Original files stay untouched."}</p>${memoryGrid(children)}` : fileList(x.versions, true)}`;
}
function memories() {
  const paths = personalPaths(state.config);
  if (!paths.includes(memoryPath)) memoryPath = "";
  const selectedItem = memoryItem(memoryID);
  const progress = state.rendering
    ? `<div class="actionbar"><span>${esc(state.rendering)}</span>${btn("cancelReel", "Cancel reel", "close")}</div>`
    : "";
  if (selectedItem) return progress + memoryDetail(selectedItem);
  const available = clips().filter((x) => !memoryPath || x.versions[0].source === memoryPath);
  const all = available
    .filter((x) => !x.meta.album && !x.meta.reel)
    .sort(
      (a, b) => b.meta.date.localeCompare(a.meta.date) || b.meta.order.localeCompare(a.meta.order),
    );
  const years = [...new Set(all.map((x) => x.meta.date.slice(0, 4)))];
  if (!years.includes(memoryYear)) memoryYear = "";
  const items =
    memoryTab === "timeline"
      ? all.filter((x) => !memoryYear || x.meta.date.startsWith(memoryYear))
      : memoryTab === "today"
        ? all.filter((x) => onThisDay(x))
        : available.filter((x) => x.meta[memoryTab]);
  const tabs = {
    timeline: "Timeline",
    album: "Albums",
    today: "On This Day",
    favorite: "Favorites",
    reel: "Reels",
    ...(state.config.rows?.some((r) => personalRow(r) && r.enabled) ? { sets: "Collections" } : {}),
  };
  let top =
    `<div class="memoryNav">${Object.entries(tabs)
      .map(
        ([k, label]) =>
          `<button data-do="memTab:${k}" aria-pressed="${memoryTab === k}">${label}</button>`,
      )
      .join("")}
    ${paths.length > 1 ? `<select id="memPath" aria-label="Filter by folder"><option value="">All folders</option>${paths.map((p, i) => `<option value="${i}" ${memoryPath === p ? "selected" : ""}>${esc(leaf(p))}</option>`).join("")}</select>` : ""}
    ${memoryTab === "timeline" && years.length > 1 ? `<select id="memYear" aria-label="Filter by year"><option value="">All years</option>${years.map((y) => `<option ${memoryYear === y ? "selected" : ""}>${y}</option>`).join("")}</select>` : ""}</div>` +
    progress;
  if (!state.progress.ffmpeg)
    top +=
      '<p class="footnote">Install FFmpeg for automatic stills, Cover Studio and reels. Custom artwork works without it.</p>';
  if (memoryTab === "sets") return top + privateCollections();
  if (!items.length)
    return (
      top +
      empty(
        memoryTab === "favorite" ? "star" : "film",
        {
          timeline: "No videos yet",
          today: "No memories on " + dateLabel(calendar(), false),
          favorite: "No favorites yet",
          album: "No albums yet",
          reel: "No reels yet",
        }[memoryTab],
        {
          timeline: "Check your personal folders in Organize.",
          today: "Videos recorded on this date in previous years will appear here.",
          favorite: "Use the star on a video or album to keep it here.",
          album: "Choose Memories for a folder or give a clip an album in Edit details.",
          reel: "Open an album and select Create memory reel.",
        }[memoryTab],
      )
    );
  if (memoryTab !== "timeline") return top + memoryGrid(items);
  const groups = new Map();
  for (const item of items) {
    const month = item.meta.date.slice(0, 7);
    if (!groups.has(month)) groups.set(month, []);
    groups.get(month).push(item);
  }
  return (
    top +
    [...groups]
      .map(
        ([month, group]) =>
          `<section class="memoryMonth"><div class="heading"><h2>${esc(new Date(month + "-01T12:00:00").toLocaleDateString(undefined, { month: "long", year: "numeric" }))}</h2><small>${count(group.length, "video")}</small></div>${memoryGrid(group)}</section>`,
      )
      .join("")
  );
}
document.addEventListener("input", (e) => {
  if (e.target.id === "memPath") {
    memoryShelf = "";
    memoryPath = personalPaths(state.config)[e.target.value] || "";
    render();
  }
  if (e.target.id === "memYear") {
    memoryYear = e.target.value;
    render();
  }
});
function memoryAction(a, b) {
  const [op, arg] = a.split(":"),
    id = b.dataset.id;
  if (op === "memTab") {
    memoryShelf = "";
    memoryTab = arg;
    memoryYear = "";
    memoryID = memoryParent = "";
  } else if (a === "moment") {
    if (page === "home") {
      page = "memories";
      memoryID = memoryParent = memoryPath = "";
      memoryTab = "timeline";
    }
    if (!memoryID) memoryScroll = $("main").scrollTop;
    memoryParent = memoryID;
    memoryID = id;
  } else if (a === "memBack") {
    memoryID = memoryParent;
    memoryParent = "";
  } else if (a === "star") {
    post("favorite", { id, favorite: !memoryItem(id).meta.favorite });
    return true;
  } else if (op === "playReel") {
    post("playReel", { id: arg });
    return true;
  } else if (op === "reel") {
    post("makeReel", { id: arg });
    return true;
  } else if (op === "personalCopy") {
    post("personalCopy", personalPaths(state.config)[+arg]);
    return true;
  } else if (op === "resetPrivate") {
    if (state.sharing) toast("Stop sharing before resetting this link");
    else
      ask(
        "Reset this personal link?",
        "Only this folder’s old link will stop working.",
        "Reset link",
        () => post("save", { ...state.config, resetFolder: personalPaths(state.config)[+arg] }),
      );
    return true;
  } else if (a === "restore") {
    ask(
      "Restore a trusted backup?",
      "This replaces folders, rows, matches and edits. All links reset. Online matching and automatic sharing turn off. Back up this library first.",
      "Choose backup",
      () => post("restore"),
    );
    return true;
  } else return false;
  render();
  $("main").scrollTop = a === "memBack" && !memoryID ? memoryScroll : 0;
  return true;
}
