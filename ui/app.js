"use strict";
const $ = (s) => document.querySelector(s);
const esc = (x) =>
  String(x ?? "").replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
const paths = {
  back: "M15 6l-6 6 6 6",
  up: "M6 15l6-6 6 6",
  down: "M6 9l6 6 6-6",
  plus: "M12 4v16M4 12h16",
  library: "M3 4v16M8 4v16M13 6l5-1.5L22 19l-5 1.5z",
  connect: "M8 18H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-3M8 21l4-6 4 6z",
  settings:
    "M9.5 4l1-2h3l1 2 2.5 1.5 2.3-.1 1.6 2.8-1.4 2v3.6l1.4 2-1.6 2.8-2.3-.1-2.5 1.5-1 2h-3l-1-2L7 18.5l-2.3.1-1.6-2.8 1.4-2v-3.6l-1.4-2 1.6-2.8 2.3.1z M15.2 12a3.2 3.2 0 1 1-6.4 0 3.2 3.2 0 1 1 6.4 0",
  play: "M6 4l14 8-14 8z",
  stop: "M5 5h14v14H5z",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6",
  refresh: "M20 10a8 8 0 0 0-14-3L3 10m0-6v6h6m-5 4a8 8 0 0 0 14 3l3-3m0 6v-6h-6",
  folder: "M3 7V5a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 9h18",
  reveal: "M12 6h-1L9 4H4a1 1 0 0 0-1 1v13a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-6M16 3h5v5m0-5-9 9",
  star: "M12 2.4l3 6.2 6.9 1-5 4.9 1.2 6.9L12 18l-6.1 3.4L7.1 14.5 2 9.6l7-1z",
  film: "M3 4h18v16H3zM7 4v16M17 4v16M3 9h4m-4 6h4m10-6h4m-4 6h4M7 12h10",
  copy: "M8 8h12v13H8zM4 16H3V3h12v1",
  close: "M6 6l12 12M6 18 18 6",
  check: "M4 12l5 5L20 6",
  lock: "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 4v3",
  bolt: "M14 2 4 14h7l-1 8 10-12h-7z",
  wifi: "M2 8a15 15 0 0 1 20 0M5 12a10 10 0 0 1 14 0m-11 4a6 6 0 0 1 8 0m-4 4h.1",
  chevron: "M9 6l6 6-6 6",
  alert: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6m0 3v.2",
};
function icon(name, size = 18, fill = false) {
  return (
    '<svg aria-hidden="true" width="' +
    size +
    '" height="' +
    size +
    '" viewBox="0 0 24 24" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.75" fill="' +
    (fill ? "currentColor" : "none") +
    '"><path d="' +
    paths[name] +
    '"/></svg>'
  );
}
function btn(action, label, ico, cls = "", disabled = false) {
  return (
    '<button data-do="' +
    action +
    '" class="' +
    cls +
    '" ' +
    (disabled ? "disabled" : "") +
    ">" +
    (ico ? icon(ico, 16, ["play", "stop"].includes(ico)) : "") +
    esc(label) +
    "</button>"
  );
}
function ib(action, ico, title, cls = "quiet") {
  return (
    '<button class="icon ' +
    cls +
    '" data-do="' +
    action +
    '" aria-label="' +
    esc(title) +
    '" title="' +
    esc(title) +
    '">' +
    icon(ico) +
    "</button>"
  );
}
const post = (action, value) => window.ipc.postMessage(JSON.stringify({ action, value }));
let state,
  draft,
  page = "library",
  selected = "",
  filter = "",
  timer,
  confirmFn,
  waiting = false,
  applied = false;
const pages = {
  library: "Library",
  organize: "Organize",
  health: "Health",
  connect: "Connect",
  settings: "Settings",
};
const dirty = () => JSON.stringify(draft) !== JSON.stringify(state.config);
const fmt = (n, precision = 1) =>
  n >= 1e9
    ? (n / 1e9).toFixed(precision) + " GB"
    : n >= 1e6
      ? (n / 1e6).toFixed(1) + " MB"
      : Math.ceil(n / 1024) + " KB";
const count = (n, s) => n + " " + s + (n === 1 ? "" : "s");
function toast(msg) {
  $("#toast").textContent = msg;
  clearTimeout(timer);
  timer = setTimeout(() => ($("#toast").textContent = ""), 2500);
}
function ask(title, body, label, fn, movie = null) {
  $("#manual").hidden = !movie;
  $("#manual").value = movie?.ids?.find((x) => x.startsWith("tt")) || movie?.ids?.[0] || "";
  $("[data-do=automatic]").hidden = !movie?.manual;
  $("#manual").dataset.local = movie?.id || "";
  $("#question").textContent = title;
  $("#explain").textContent = body;
  $("#confirm").textContent = label;
  confirmFn = fn;
  $("dialog").showModal();
  if (movie) $("#manual").select();
}
function go(p) {
  if (dirty() && p !== page)
    return ask("Discard changes?", "Your saved settings will stay in use.", "Discard", () => {
      draft = structuredClone(state.config);
      go(p);
    });
  if (p === "library") {
    listing = "";
    searchOpen = false;
    selected = "";
    filter = "";
  }
  fromHealth = false;
  page = p;
  $("main").scrollTop = 0;
  render();
}
function head(title, sub, tools = "") {
  return "<div><h1>" + title + "</h1><p>" + esc(sub) + "</p></div>" + tools;
}
function img(url, cls = "") {
  if (typeof url !== "string" || !url.startsWith("https://image.tmdb.org/t/p/")) return "";
  return (
    "<img " +
    (cls === "cover" ? 'loading="lazy" ' : "") +
    'alt="" referrerpolicy="no-referrer" class="' +
    cls +
    '" src="' +
    esc(url) +
    '">'
  );
}
function poster(m) {
  return '<div class="poster">' + icon("film", 38) + img(m.poster, "cover") + "</div>";
}
function empty(ico, title, desc, action = "") {
  return (
    '<div class="empty">' +
    icon(ico, 42) +
    "<h2>" +
    title +
    "</h2><p>" +
    esc(desc) +
    "</p>" +
    action +
    "</div>"
  );
}

let scene = "",
  season = null,
  episode = null,
  searchOpen = false,
  listing = "",
  shelfScroll = 0;
const sources = (c) => [c.folder, ...c.extra].filter(Boolean);
const typeName = (k) => (k === "series" ? "TV shows" : "Movies");
const pad = (n) => String(n).padStart(2, "0");
function details(m) {
  const runtime = /^\d+m$/.test(m.runtime)
    ? Math.floor(parseInt(m.runtime) / 60) + "h " + (parseInt(m.runtime) % 60) + "m"
    : m.runtime;
  const series = m.type === "series";
  const seasons = new Set((m.videos || []).map((v) => v.season)).size;
  const parts = [
    m.releaseInfo,
    series ? count(seasons, "season") : runtime,
    m.genres?.slice(0, 2).join(", "),
  ].filter(Boolean);
  return `<div class="facts">${parts.map((x) => "<span>" + esc(x) + "</span>").join("")}${m.imdbRating ? '<span class="rating">' + icon("star", 13, true) + esc(m.imdbRating) + "</span>" : ""}</div>`;
}
function banner(movie, all = null) {
  const m = movie.meta,
    description =
      m.description && m.description !== m.name
        ? `<p title="${esc(m.description)}">${esc(m.description)}</p>`
        : "";
  const pos = all?.indexOf(movie);
  return `<article class="bigscreen ${all ? "spotlight" : "detail"}">
 ${img(m.background || m.poster, "wall")}
 <div class="stage">
 ${all ? "" : poster(m)}
 <div class="story">
 <h1 class="screenTitle">${all ? img(m.logo, "wordmark") : ""}<span>${esc(m.name)}</span></h1>
 ${details(m)}${description}
 ${all ? `<button class="openFilm" data-do="pick" data-id="${movie.id}">${icon(m.type === "series" ? "connect" : "film", 17)}${m.type === "series" ? "Browse episodes" : "View streams"}${icon("chevron", 14)}</button>` : ""}
 </div></div>
 ${all && all.length > 1 ? `<div class="seek">${ib("previous", "back", "Previous title")}<span>${pad(pos + 1)} <em>/</em> ${pad(all.length)}</span>${ib("next", "chevron", "Next title")}</div>` : ""}
 </article>`;
}
function cards(titles, grid = false) {
  return `<div class="${grid ? "wallGrid" : "strip"}">${titles
    .map(
      (x) => `<button data-do="pick" data-id="${x.id}" class="tile" title="${esc(x.meta.name)}">
   ${poster(x.meta)}
   <b>${esc(x.meta.name)}</b>
   <small>${esc(x.meta.releaseInfo)}<span>${x.meta.type === "series" ? count(x.meta.videos.length, "episode") : esc(x.versions[0].quality || x.versions[0].ext.toUpperCase())}</span></small>
 </button>`,
    )
    .join("")}</div>`;
}

const collections = [
  ["", "All titles"],
  ["hdr4k", "4K HDR"],
  ["dv", "Dolby Vision"],
  ["anime", "Anime"],
  ["new", "Last 30 days"],
  ["subs", "External subtitles"],
];
function rowTitles(row) {
  const entries = [];
  for (const m of state.movies) {
    if (m.meta.type !== row.kind) continue;
    const files = m.versions.filter(
      (v) => (!row.source || v.source === row.source) && (!row.rule || v.rules.includes(row.rule)),
    );
    if (!files.length) continue;
    const prop = { recent: "modified", quality: "rank", added: "added" }[row.sort];
    const score =
      row.sort === "year"
        ? parseInt(m.meta.releaseInfo) || 0
        : prop
          ? files.reduce((n, v) => Math.max(n, v[prop]), 0)
          : 0;
    entries.push({ m, score });
  }
  return entries
    .sort((a, b) => b.score - a.score || a.m.meta.name.localeCompare(b.m.meta.name))
    .map((x) => x.m);
}
const joinInfo = (values) => values.filter(Boolean).join("  /  ");
function trackLine(t) {
  return joinInfo([
    t.language,
    t.codec,
    t.layout,
    t.label,
    t.default && "Default",
    t.forced && "Forced",
  ]);
}
function fileInfo(v) {
  const m = v.media;
  const groups = [];
  function add(name, items) {
    if (items.length)
      groups.push(`<dt>${name}</dt><dd>${items.map((x) => `<div>${esc(x)}</div>`).join("")}</dd>`);
  }
  if (m) {
    const mins = Math.floor(m.duration / 60);
    add("Video", [
      joinInfo([
        m.width + "×" + m.height,
        m.codec,
        m.profile,
        m.bits && m.bits + "-bit",
        m.range,
        m.fps && +m.fps.toFixed(3) + " fps",
      ]),
    ]);
    add("File", [
      joinInfo([
        v.ext.toUpperCase(),
        m.mbps && +m.mbps.toFixed(2) + " Mbps overall",
        mins
          ? Math.floor(mins / 60) + "h " + (mins % 60) + "m"
          : m.duration && Math.round(m.duration) + "s",
        fmt(v.size, 2),
      ]),
    ]);
    add("Audio", m.audio.map(trackLine));
    add("Embedded", m.embedded.map(trackLine));
  } else
    add("Inspection", [
      v.failed
        ? "FFprobe couldn’t read this file."
        : state.progress.probe
          ? "Waiting for inspection…"
          : "Install FFprobe to inspect this file.",
    ]);
  add(
    "External",
    v.subtitles.map((s) => s.label),
  );
  add("Folder", [v.source]);
  return `<dl class="inspector">${groups.join("")}</dl>`;
}
function fileList(files, heading) {
  const title = heading
    ? `<div class="heading"><h2>Local streams</h2><small>${count(files.length, "file")} / ${fmt(files.reduce((n, f) => n + f.size, 0))}</small></div>`
    : "";
  return (
    title +
    `<div class="files">${files
      .map((v) => {
        const m = v.media,
          audio = m?.audio.find((a) => a.default) || m?.audio[0];
        const info = joinInfo([
          v.ext.toUpperCase(),
          m ? m.codec : v.quality ? "Resolution from filename" : "Unverified",
          m?.range,
          m?.mbps && m.mbps.toFixed(1) + " Mbps",
          audio && [audio.codec, audio.layout].join(" "),
          v.subtitles.length && count(v.subtitles.length, "external subtitle"),
        ]);
        return `<div class="fileBlock"><details id="media-${v.id}">
    <summary class="line" title="Inspect media and tracks">
      <span class="quality ${v.rank >= 2160 ? "high" : ""}">${esc(v.quality || v.ext.toUpperCase())}</span>
      <div class="spec"><h3 title="${esc(v.name)}">${esc(v.name)}</h3><small>${esc(info)}</small></div>
      <span class="size">${fmt(v.size, 2)}</span>${icon("down", 16)}
    </summary>${fileInfo(v)}</details>${ib("reveal:" + v.id, "reveal", "Show in File Explorer")}</div>`;
      })
      .join("")}</div>`
  );
}
let healthTab = "",
  fromHealth = false;
const references = new Map();
function referenceFor(group) {
  const chosen = references.get(group[0].key);
  return group.find((v) => v.key === chosen) || group[0];
}
function gapSummary(gaps) {
  const ranges = [];
  for (const id of gaps) {
    const [season, e] = id.split("E"),
      last = ranges.at(-1);
    if (last && last.season === season && last.end + 1 === Number(e)) last.end++;
    else ranges.push({ season, start: id, first: Number(e), end: Number(e) });
  }
  return ranges.map((r) => r.start + (r.first !== r.end ? "–E" + pad(r.end) : "")).join(", ");
}
function healthPage() {
  const p = state.progress,
    files = state.movies.flatMap((x) => x.versions);
  const fileMap = new Map(files.map((v) => [v.id, v]));
  const gaps = state.movies.filter((x) => x.gaps?.length);
  const unmatched = state.config.online ? state.movies.filter((x) => !x.ids.length) : [];
  const failed = files.filter((v) => v.failed);
  const groups = state.candidates;
  const tabs = [
    ["gaps", "Missing episodes", "film", gaps.reduce((n, m) => n + m.gaps.length, 0)],
    ["copies", "Possible duplicates", "copy", groups.length],
    ["unmatched", "Unmatched titles", "search", unmatched.length],
    ["failed", "Inspection issues", "alert", failed.length],
  ];
  const current = tabs.find((x) => x[0] === healthTab) || tabs.find((x) => x[3]) || tabs[0];
  const [key, title] = current;
  const subtitle = {
    gaps: "Released episodes in seasons you own. Without release dates, Cineso checks for gaps up to your last episode.",
    copies:
      "Compare a file with the reference to check whether the contents are identical. Your files stay untouched.",
    unmatched: state.config.online
      ? "Use an IMDb or TMDB ID to match a movie or an entire series."
      : "Turn on online matching in Settings to look up your titles.",
    failed:
      "Files that FFprobe couldn’t read. Check that each file is complete and accessible. Cineso retries after 10 minutes.",
  }[key];
  const list = [];
  function entry(m, line, action, label) {
    return `<div class="finding">${poster(m.meta)}<div><h3>${esc(m.meta.name)}</h3><p>${esc(line)}</p></div><button data-do="${action}" data-id="${m.id}">${label} ${icon("chevron", 14)}</button></div>`;
  }
  if (key === "gaps")
    for (const m of gaps) list.push(entry(m, gapSummary(m.gaps), "pick", "View series"));
  if (key === "unmatched")
    for (const m of unmatched) list.push(entry(m, m.versions[0].name, "match", "Match"));
  if (key === "failed")
    for (const v of failed)
      list.push(
        `<div class="finding">${icon("film", 22)}<div><h3>${esc(v.name)}</h3><p>${esc(v.source)}</p></div>${ib("reveal:" + v.id, "reveal", "Show in File Explorer")}</div>`,
      );
  if (key === "copies")
    groups.forEach((group, i) => {
      const base = referenceFor(group);
      const choose =
        group.length < 3
          ? ""
          : '<label class="referenceSelect">Reference file<select aria-label="Reference file" data-reference="' +
            i +
            '" ' +
            (state.comparison ? "disabled" : "") +
            ">" +
            group
              .map(
                (v, j) =>
                  '<option value="' +
                  j +
                  '" ' +
                  (v === base ? "selected" : "") +
                  ">" +
                  esc(fileMap.get(v.id).source + " / " + v.path) +
                  "</option>",
              )
              .join("") +
            "</select></label>";
      const items = group.map((item, j) => {
        const v = fileMap.get(item.id),
          id = base.key + ":" + item.key;
        const result = state.results[id] ?? state.results[item.key + ":" + base.key],
          working = state.comparison === id;
        const button =
          item.key === base.key
            ? "<small>Reference</small>"
            : working
              ? btn("cancelCompare", "Cancel", "close")
              : result === true
                ? `<strong>${icon("check", 14)} Identical</strong>`
                : result === false
                  ? "<small>Different</small>"
                  : btn("compare:" + i + ":" + j, "Compare", null, "", !!state.comparison);
        return `<div class="finding"><div><h3>${esc(item.path)}</h3><p>${esc(v.source)}</p></div>${button}${ib("reveal:" + v.id, "reveal", "Show in File Explorer")}</div>`;
      });
      list.push(
        `<section class="compareSet"><h3>${count(group.length, "file")} at ${fmt(fileMap.get(base.id).size, 2)} each</h3>${choose}${items.join("")}</section>`,
      );
    });
  const total = files.filter((v) => v.media).length;
  const msg = !files.length
    ? "No files indexed yet"
    : p.pending
      ? count(p.pending, "file") + " waiting for inspection"
      : total + " of " + count(files.length, "file") + " inspected";
  return `<div class="healthGrid"><div class="checks">${tabs.map(([id, t, i, n]) => `<button data-do="check:${id}" aria-pressed="${id === key}">${icon(i)}${t}<span>${n}</span></button>`).join("")}
  <div class="probeStatus"><h3>${msg}</h3><p>${p.probe ? "FFprobe detected" : "Place ffprobe.exe beside Cineso and rescan to read media details."}</p></div></div>
  <section class="checksBody"><h2>${title}</h2><p>${subtitle}</p>
  ${list.length ? list.join("") : key === "unmatched" && !state.config.online ? btn("settings", "Settings", "settings") : `<div class="clearList">${icon(p.busy ? "refresh" : !files.length ? "folder" : "check", 22)}${p.busy ? "Checking files…" : !files.length ? "No files to check" : key === "failed" && !p.probe ? "FFprobe unavailable" : "No " + title.toLowerCase() + " found"}</div>`}</section></div>`;
}

function rows() {
  return state.config.rows
    .filter((r) => r.enabled)
    .map((r) => ({ ...r, titles: rowTitles(r) }))
    .filter((r) => r.titles.length);
}
function scenes() {
  return [...new Set(rows().flatMap((r) => r.titles))]
    .filter((x) => x.meta.background)
    .sort((a, b) => (parseInt(b.meta.releaseInfo) || 0) - (parseInt(a.meta.releaseInfo) || 0));
}
function episodeView(x) {
  const videos = x.meta.videos;
  const seasons = Array.from(new Set(videos.map((v) => v.season)));
  if (!seasons.includes(season)) season = seasons.find((n) => n > 0) ?? seasons[0];
  const episodes = videos.filter((v) => v.season === season);
  return `<div class="heading epTitle"><h2>Episodes</h2><select id="season" aria-label="Season">${seasons.map((n) => `<option value="${n}" ${n === season ? "selected" : ""}>${n ? "Season " + n : "Specials"}</option>`).join("")}</select></div>
 <div class="episodes">${episodes
   .map((v) => {
     const files = x.versions.filter((f) =>
       f.episodes.some(([s, e]) => s === v.season && e === v.episode),
     );
     const expanded = episode === v.episode;
     return `<div class="episode"><button class="epRow" aria-expanded="${expanded}" data-do="episode" data-id="${v.episode}">
    <div class="still">${icon("film", 26)}${img(v.thumbnail || x.meta.background, "cover")}</div>
    <div class="blurb"><small>${season ? "S" + pad(season) + "  E" + pad(v.episode) : "Special " + pad(v.episode)}${v.runtime ? " / " + esc(v.runtime) : ""}</small>
    <h3>${esc(v.title)}</h3>${v.overview ? "<p>" + esc(v.overview) + "</p>" : ""}</div><small>${count(files.length, "stream")}</small>${icon("chevron")}</button>
    ${expanded ? fileList(files, false) : ""}
   </div>`;
   })
   .join("")}</div>`;
}
function titleView(movie) {
  return `<div class="actionbar">${btn("back", fromHealth ? "Health" : filter ? "Results" : listing ? "Back to titles" : "Library", "back", "quiet")}
 ${state.config.online ? `<button class="quiet" data-do="match" data-id="${movie.id}">${icon(movie.ids?.length ? "check" : "search", 15)}${movie.ids?.length ? "Edit match" : "Match title"}</button>` : ""}</div>
 ${banner(movie)}
 ${movie.meta.type === "series" ? episodeView(movie) : fileList(movie.versions, true)}`;
}
function library() {
  const s = state,
    p = s.progress;
  if (!s.config.folder)
    return empty(
      "folder",
      "Build your library",
      "Select a folder on this PC or a Windows network share.",
      btn("organize", "Choose folders", "folder", "primary"),
    );
  if (!p.valid && !s.movies.length)
    return p.busy
      ? empty("refresh", "Reading your folders", "Looking for videos and saved matches…")
      : empty(
          "folder",
          "Folders unavailable",
          "Check your network and folder access.",
          btn("organize", "Review folders", "folder"),
        );
  if (!s.movies.length)
    return empty(
      "film",
      "No videos yet",
      "New files appear here automatically.",
      btn("organize", "Manage folders", "folder"),
    );
  const focused = s.movies.find((x) => x.id === selected);
  if (focused) return titleView(focused);
  if (filter || listing) {
    const needle = filter.toLowerCase().trim().split(/\s+/);
    let found =
      listing === "missing"
        ? s.movies.filter((x) => !x.ids.length)
        : listing && listing !== "all"
          ? rows().find((r) => r.id === listing)?.titles || []
          : s.movies;
    found = found.filter((m) => {
      const hay = [
        m.meta.name,
        m.meta.releaseInfo,
        ...m.versions.map((v) => v.name),
        ...(m.meta.videos || []).map((v) => v.title),
      ]
        .join(" ")
        .toLowerCase();
      return needle.every((word) => hay.includes(word));
    });
    return (
      `<div class="actionbar">${btn("clear", "Library", "back", "quiet")}<small>${count(found.length, "title")}</small></div>` +
      (found.length
        ? cards(found, true)
        : empty(
            "search",
            "No matching titles",
            "Try a title, year or episode filename.",
            btn("clear", "Clear search"),
          ))
    );
  }
  const all = scenes(),
    featured = all.find((x) => x.id === scene) || all[0];
  const shelves = rows();
  const missing = s.movies.filter((x) => !x.ids.length).length;
  return (
    (featured ? banner(featured, all) : "") +
    shelves
      .map(
        (r) =>
          `<section class="shelf"><div class="heading"><button class="rowName" data-do="list" data-id="${r.id}">${esc(r.name)} ${icon("chevron", 15)}</button><small>${count(r.titles.length, "title")}</small></div>${cards(r.titles)}</section>`,
      )
      .join("") +
    `<div class="indexBar">${btn("all", "All titles (" + s.movies.length + ")", "library", "quiet")}${s.config.online && missing ? btn("missing", "Needs matching (" + missing + ")", "search", "quiet") : ""}<span>${p.busy ? "Scanning…" : p.watching ? "Watching folders" : "Periodic scan"}</span>${ib("refresh", "refresh", "Rescan folders", p.busy ? "quiet busy" : "quiet")}</div>`
  );
}
function saveBar() {
  return (
    '<footer class="sticky"><p id="pending"></p>' +
    btn("revert", "Discard", null, "quiet", !dirty()) +
    btn("save", "Save changes", null, "primary", !dirty()) +
    "</footer>"
  );
}
function folderChanged() {
  return JSON.stringify(sources(draft)) !== JSON.stringify(sources(state.config));
}
function selectRow(i, name, label, choices) {
  const value = draft.rows[i][name];
  return `<label>${label}<select id="${name}-${i}" data-row="${i}" data-prop="${name}">${choices.map(([v, t]) => `<option value="${esc(v)}" ${value === v ? "selected" : ""}>${esc(t)}</option>`).join("")}</select></label>`;
}
function previewCount(row) {
  if (folderChanged()) return "After save";
  return count(rowTitles(row).length, "title");
}
function organize() {
  const folders = sources(draft);
  const locked = state.sharing;
  return `<div class="heading"><h2>Media folders</h2>${btn("browse", "Add folder", "plus", "", locked)}</div>
 <div class="panel roots">${folders.map((f, i) => `<div class="setting">${icon("folder", 20)}<div><h3>${esc(f)}</h3></div>${locked ? "" : ib("removeFolder:" + i, "close", "Remove folder")}</div>`).join("")}
 ${locked ? '<div class="simple"><p>Stop sharing to change folders. You can still edit rows.</p></div>' : `<div class="field"><label for="networkPath">Local path or Windows share</label><div class="flex"><input id="networkPath" placeholder="\\\\NAS\\Movies" value="${esc(pathInput)}">${btn("addPath", "Add path", "plus")}</div><p>All videos in these folders and their subfolders are available through the same private link.</p></div>`}</div>
 <div class="heading"><h2>Library rows</h2>${btn("addRow", "Add row", "plus")}</div>
 <p>Arrange the shelves here and in the Nuvio add-on. Hiding a row keeps the files searchable.</p>
 <div class="presets"><span>Smart rows</span>${collections
   .slice(1)
   .map(([k, t]) => btn("preset:" + k, t, "plus", "quiet"))
   .join("")}</div>
 <div class="panel editors">${draft.rows
   .map(
     (r, i) => `<div class="rowEditor">
 <div class="flex">${ib("up:" + i, "up", "Move row up") + ib("down:" + i, "down", "Move row down")}
 <input id="row-${i}" data-row="${i}" data-prop="name" maxlength="60" aria-label="Row name" value="${esc(r.name)}">
 <small id="preview-${i}" class="previewCount">${previewCount(r)}</small><button role="switch" aria-label="Show row" class="switch" data-do="showRow:${i}" aria-checked="${r.enabled}"></button>
 ${ib("removeRow:" + i, "close", "Delete row")}</div>
 <div class="rowFields">${selectRow(i, "kind", "Content", [
   ["movie", "Movies"],
   ["series", "TV shows"],
 ])}
 ${selectRow(i, "source", "Folder", [["", "All folders"], ...folders.map((f) => [f, f])])}
 ${selectRow(i, "rule", "Collection", collections)}
 ${selectRow(i, "sort", "Order", [
   ["title", "Title A–Z"],
   ["recent", "Last modified"],
   ["added", "Date added"],
   ["year", "Release year"],
   ["quality", "Resolution"],
 ])}</div></div>`,
   )
   .join("")}</div>
 <p class="footnote">Nuvio may cache its rows. Refresh the add-on or re-add the same link if changes do not appear.</p>${saveBar()}`;
}
function addFolder(value) {
  const f = value.trim().replace(/^"|"$/g, "");
  if (!f || state.sharing) return;
  if (sources(draft).some((x) => x.toLowerCase() === f.toLowerCase()))
    return toast("That folder is already listed");
  if (!draft.folder) draft.folder = f;
  else draft.extra.push(f);
  pathInput = "";
  render();
}
let pathInput = "";

function status() {
  return (
    '<div class="status"><i class="dot"></i>' + (state.sharing ? "Sharing" : "Not sharing") + "</div>"
  );
}
function connect() {
  const c = state.config,
    local = c.ip === "127.0.0.1";
  return (
    '<div class="panel connect ' +
    (state.sharing ? "on" : "") +
    '"><div>' +
    status() +
    "<h2>" +
    esc(c.ip) +
    ":" +
    c.port +
    "</h2></div>" +
    btn("copy", "Copy add-on link", "copy", "primary", !state.sharing) +
    "</div>" +
    (local
      ? '<div class="notice">' +
        icon("alert") +
        "This address only works on this PC. Select a home network address in Settings to connect a TV.</div>"
      : "") +
    '<h2 class="group">Connect to Nuvio</h2><div class="panel">' +
    [
      [
        "Start sharing on this PC",
        "Keep the PC awake and connect both devices to the same trusted network.",
      ],
      [
        "Add Cineso by URL",
        "Copy the private link above. In Nuvio’s add-on manager, install an add-on by URL and paste the link.",
      ],
      [
        "Choose a local stream",
        "Open a movie or choose a specific episode in Nuvio search. Select a Cineso stream.",
      ],
    ]
      .map(
        ([a, b], i) =>
          '<div class="simple"><span class="step">' +
          (i + 1) +
          "</span><div><h3>" +
          a +
          "</h3><p>" +
          b +
          "</p></div></div>",
      )
      .join("") +
    "</div>" +
    '<div class="simple">' +
    icon("lock", 20) +
    "<div><h3>Keep your link private</h3><p>Anyone on this network with the link can play these files over unencrypted HTTP. Never forward this port to the internet.</p></div>" +
    btn("rotate", "Reset link", null, "", state.sharing) +
    "</div>" +
    '<p class="footnote">To keep your existing link, stop sharing in the older app first. Refresh the add-on in Nuvio after changing rows.</p>'
  );
}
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
      ${u.ready && state.sharing ? "<p>Sharing is active. The update will wait until the next full launch.</p>" : ""}</div>
      ${button}</div>
    ${sw("auto_update", "Automatic updates", "Download signed updates in the background. Cineso never restarts while sharing.", "bolt", busy)}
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
      "Send titles to Nuvio Catalog for search, posters and TMDB details.",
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
          (ip === "127.0.0.1" ? " (this PC only)" : state.ips.includes(ip) ? "" : " (unavailable)") +
          "</option>",
      )
      .join("") +
    '</select></div><div class="field"><label for="port">Port</label><input id="port" type="number" min="1024" max="65535" value="' +
    esc(c.port) +
    '"' +
    off +
    "></div></div>" +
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
    updatePanel() +
    '<p class="footnote">Closing the window keeps Cineso running. Right-click the tray icon to quit.</p><p class="footnote">Cineso is independent of Nuvio and TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.</p>' +
    '<footer class="sticky"><p id="pending"></p>' +
    btn("revert", "Discard", null, "quiet", !dirty()) +
    btn("save", "Save changes", null, "primary", !dirty()) +
    "</footer>"
  );
}
function pending() {
  if (!$("#pending")) return;
  $("#pending").textContent = folderChanged()
    ? "These folders will use the current private link."
    : draft.ip !== state.config.ip || draft.port !== state.config.port
      ? "Update your add-on link after saving."
      : dirty()
        ? "Unsaved changes"
        : "";
  for (const b of document.querySelectorAll("footer.sticky button")) b.disabled = !dirty() || waiting;
}

function render() {
  const opened = [...document.querySelectorAll("details[open]")].map((x) => x.id);
  const s = state,
    c = s.config,
    focus = document.activeElement,
    oldId = focus.id,
    pos = focus.selectionStart,
    action = focus.dataset.do,
    key = focus.dataset.key,
    scrolls = [...document.querySelectorAll(".strip")].map((x) => x.scrollLeft);
  document.body.dataset.page = page;
  $("nav").innerHTML = Object.entries(pages)
    .map(([k, t]) => `<button data-do="${k}" ${page === k ? 'aria-current="page"' : ""}>${t}</button>`)
    .join("");
  $("#server").className = s.sharing ? "on" : "";
  $("#server").innerHTML =
    (searchOpen && page === "library"
      ? `<label class="search">${icon("search", 16)}<input type="search" id="search" placeholder="Find a title" aria-label="Search library" value="${esc(filter)}">${ib("closeSearch", "close", "Close search")}</label>`
      : ib("search", "search", "Search library (Ctrl+F)")) +
    `<button class="sharing" title="${s.sharing ? "Stop sharing" : "Start sharing"}" aria-label="${s.sharing ? "Stop sharing" : "Start sharing"}" data-do="toggle" ${!s.sharing && !s.progress.valid ? "disabled" : ""}>${s.sharing ? '<i class="dot"></i>Sharing ' + icon("stop", 12, true) : icon("play", 13, true) + "Start sharing"}</button>`;
  const warning = s.error || s.progress.warning;
  $("#alert").innerHTML = warning
    ? icon("alert") +
      "<span>" +
      esc(warning) +
      "</span>" +
      (s.error ? ib("dismiss", "close", "Dismiss") : "")
    : "";
  $("header").innerHTML =
    page === "library"
      ? ""
      : page === "settings"
        ? head("Settings", "Matching, connection and Windows preferences.")
        : page === "organize"
          ? head("Organize", "Choose your folders and arrange the rows on your home screen.")
          : page === "health"
            ? head(
                "Library health",
                count(s.movies.length, "title") + " in your library",
                btn("refresh", s.progress.busy ? "Scanning…" : "Rescan", "refresh", "", s.progress.busy),
              )
            : head("Connect", "Play your local files in Nuvio.");
  $("#content").innerHTML =
    page === "library"
      ? library()
      : page === "organize"
        ? organize()
        : page === "settings"
          ? settings()
          : page === "health"
            ? healthPage()
            : connect();
  for (const id of opened) {
    const el = document.getElementById(id);
    if (el) el.open = true;
  }
  pending();
  document.querySelectorAll(".strip").forEach((x, i) => (x.scrollLeft = scrolls[i] || 0));
  const el = oldId
    ? document.getElementById(oldId)
    : action
      ? [...document.querySelectorAll("[data-do]")].find(
          (b) => b.dataset.do === action && b.dataset.key === key && b.dataset.id === focus.dataset.id,
        )
      : null;
  if (el) {
    el.focus({ preventScroll: true });
    if (pos != null) el.setSelectionRange(pos, pos);
  }
}
function editAction(a, b) {
  if (a === "previous" || a === "next") {
    const all = scenes(),
      pos = Math.max(
        0,
        all.findIndex((x) => x.id === scene),
      );
    scene = all[(pos + (a === "next" ? 1 : -1) + all.length) % all.length].id;
    render();
    return true;
  }
  if (a === "search") {
    if (dirty()) {
      toast("Save or discard changes first");
      return true;
    }
    fromHealth = false;
    page = "library";
    $("main").scrollTop = 0;
    searchOpen = true;
    listing = "all";
    selected = "";
    render();
    $("#search").focus();
    return true;
  }
  if (a === "closeSearch" || a === "clear") {
    filter = "";
    listing = "";
    selected = "";
    searchOpen = false;
    render();
    return true;
  }
  if (a === "list" || a === "all" || a === "missing") {
    listing = b.dataset.id || a;
    render();
    $("main").scrollTop = 0;
    return true;
  }
  if (a === "episode") {
    episode = episode === Number(b.dataset.id) ? null : Number(b.dataset.id);
    render();
    document
      .querySelector(".epRow[aria-expanded=true]")
      ?.parentElement.scrollIntoView({ block: "nearest" });
    return true;
  }
  if (a === "addPath") {
    addFolder(pathInput);
    return true;
  }
  if (a.startsWith("check:")) {
    healthTab = a.slice(6);
    render();
    return true;
  }
  if (a.startsWith("compare:")) {
    const [, i, j] = a.split(":"),
      g = state.candidates[i];
    post("compare", [referenceFor(g).id, g[j].id]);
    return true;
  }
  if (a === "addRow" || a.startsWith("preset:")) {
    const rule = a.split(":")[1] || "";
    const name =
      rule === "new" ? "Recently added" : rule ? collections.find((x) => x[0] === rule)[1] : "New row";
    draft.rows.push({
      id: "r" + crypto.getRandomValues(new Uint32Array(2)).join("-"),
      name,
      rule,
      kind: rule === "anime" ? "series" : "movie",
      source: "",
      sort: rule === "new" ? "added" : "title",
      enabled: true,
    });
    render();
    const input = $("#row-" + (draft.rows.length - 1));
    input.focus();
    input.select();
    input.scrollIntoView({ block: "center" });
    return true;
  }
  const [op, idx] = a.split(":"),
    i = Number(idx),
    list = draft.rows;
  if (op === "removeFolder") {
    const paths = sources(draft),
      f = paths.splice(i, 1)[0];
    if (!paths.length && state.config.folder) return toast("Add a replacement folder first");
    draft.folder = paths.shift() || "";
    draft.extra = paths;
    draft.rows = draft.rows.filter((r) => r.source !== f);
  } else if (op === "showRow") {
    list[i].enabled = !list[i].enabled;
  } else if (op === "removeRow") {
    if (list.length === 1) return toast("Keep at least one row");
    list.splice(i, 1);
  } else if (op === "up" || op === "down") {
    const dest = i + (op === "up" ? -1 : 1);
    if (list[dest]) [list[i], list[dest]] = [list[dest], list[i]];
  } else return false;
  render();
  return true;
}

window.receive = (type, msg) => {
  if (type === "toast") return toast(msg);
  if (type === "folder") {
    if (page === "organize" && !state.sharing) {
      addFolder(msg);
    }
    return;
  }
  if (type === "saved") {
    waiting = false;
    applied = true;
    return;
  }
  if (type !== "state") return;
  if (!state) {
    page = msg.config.folder ? "library" : "organize";
    draft = structuredClone(msg.config);
  }
  if (applied) {
    draft = structuredClone(msg.config);
    toast(page === "organize" ? "Library saved" : "Settings saved");
    if (!state.config.folder && draft.folder) page = "library";
    applied = false;
  }
  if (msg.error) {
    waiting = false;
    $("main").scrollTop = 0;
  }
  state = msg;
  render();
};
document.addEventListener(
  "error",
  (e) => {
    if (e.target.tagName === "IMG") e.target.remove();
  },
  true,
);
document.addEventListener("input", (e) => {
  const t = e.target;
  if (t.id === "search") {
    selected = "";
    filter = t.value;
    $("#content").innerHTML = library();
  }
  if (t.dataset.reference !== undefined) {
    const group = state.candidates[t.dataset.reference];
    references.set(group[0].key, group[t.value].key);
    render();
    return;
  }
  if (t.dataset.row !== undefined) {
    const row = draft.rows[Number(t.dataset.row)];
    row[t.dataset.prop] = t.value;
    if (t.dataset.prop !== "name") $("#preview-" + t.dataset.row).textContent = previewCount(row);
    pending();
  }
  if (t.id === "networkPath") pathInput = t.value;
  if (t.id === "season") {
    season = Number(t.value);
    episode = null;
    render();
  }
  if (["ip", "port", "update_repo"].includes(t.id)) {
    draft[t.id] = t.id === "port" ? Number(t.value) : t.value;
    pending();
  }
});
document.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b || b.disabled) return;
  const a = b.dataset.do;
  if (Object.hasOwn(pages, a)) return go(a);
  if (editAction(a, b)) return;
  if (a === "checkUpdates" || a === "restartUpdate") {
    if (dirty()) return toast("Save or discard changes first");
    if (a === "restartUpdate") {
      if (state.sharing) return toast("Updates wait until sharing is off");
      return ask(
        "Restart Cineso?",
        "Install the verified update and reopen Cineso. Your library and link will stay the same.",
        "Restart",
        () => post(a),
      );
    }
    return post(a);
  }
  if (a === "switch") {
    const k = b.dataset.key;
    draft[k] = !draft[k];
    if (!draft.startup) draft.auto_share = false;
    render();
    return;
  }
  if (a === "pick") {
    fromHealth = page === "health";
    if (fromHealth) {
      page = "library";
      searchOpen = false;
      listing = "";
      filter = "";
    }
    shelfScroll = $("main").scrollTop;
    season = null;
    episode = null;
    selected = b.dataset.id;
    render();
    $("main").scrollTop = 0;
    $("[data-do=back]")?.focus({ preventScroll: true });
    return;
  }
  if (a === "back") {
    if (fromHealth) {
      page = "health";
      fromHealth = false;
    }
    const last = selected;
    selected = "";
    render();
    $("main").scrollTop = shelfScroll;
    document.querySelector('.tile[data-id="' + last + '"]')?.focus({ preventScroll: true });
    return;
  }
  if (a === "automatic") {
    $("dialog").close();
    post("match", { local: $("#manual").dataset.local, id: "" });
    return;
  }
  if (a === "match") {
    const movie = state.movies.find((x) => x.id === b.dataset.id);
    return ask(
      movie.meta.type === "series" ? "Match TV show" : "Match movie",
      "Enter the IMDb or TMDB ID for the full title. For TV shows, use the series ID.",
      "Match",
      () => {
        const id = $("#manual").value.trim();
        if (!id) return toast("Enter a title ID");
        post("match", { local: movie.id, id });
        toast("Looking up title…");
      },
      movie,
    );
  }
  if (a === "clear") {
    filter = "";
    selected = "";
    render();
    return;
  }
  if (a === "revert") {
    draft = structuredClone(state.config);
    render();
    return;
  }
  if (a === "confirm" || a === "cancel") {
    $("dialog").close();
    if (a === "confirm") confirmFn?.();
    return;
  }
  if (a === "rotate")
    return ask(
      "Reset private link?",
      "The current link will stop working. Add Cineso again with the new link.",
      "Reset link",
      () => post("save", { ...state.config, rotate: true }),
    );
  if (a === "save") {
    if (!Number.isInteger(draft.port) || draft.port < 1024 || draft.port > 65535)
      return toast("Choose a port from 1024 to 65535");
    const commit = () => {
      waiting = true;
      pending();
      post("save", draft);
    };
    if (page === "organize" && !draft.folder) return toast("Choose a folder first");
    if (!draft.rows.some((r) => r.enabled)) return toast("Keep at least one visible row");
    if (draft.rows.some((r) => !r.name.trim())) return toast("Give every row a name");
    if (state.config.folder && folderChanged())
      return ask(
        "Change shared folders?",
        "Anyone with your existing link can play videos in the selected folders. Removing a folder also removes its custom rows. Your files stay in place.",
        "Save folders",
        commit,
      );
    return commit();
  }
  if (a === "toggle" && !state.sharing && dirty())
    return toast("Save or discard settings before starting");
  if (a.startsWith("reveal:")) return post("reveal", a.slice(7));
  post(a);
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.id === "networkPath") addFolder(pathInput);
  if (e.key === "Escape" && searchOpen && !selected) editAction("closeSearch");
  if (e.key === "Enter" && e.target.id === "manual") $("#confirm").click();
  if (e.key === "Escape" && selected && !$("dialog").open && e.target.id !== "search")
    $("[data-do=back]")?.click();
  if (e.ctrlKey && e.key.toLowerCase() === "f" && page === "library") {
    e.preventDefault();
    if (!$("#search")) editAction("search");
    $("#search")?.select();
  }
});
post("ready");
