// Home only draws from the main library. Personal anniversaries are a separate opt-in.
const homeRows = {
  spot: "Spotlight",
  recent: "Recently streamed",
  added: "Recently added",
  tonight: "Tonight’s pick",
  sets: "Your collections",
  discover: "Rediscover",
  today: "On this day",
};
const themes = { midnight: "Midnight", graphite: "Graphite", oled: "OLED black", art: "Artwork" };
let prefs = {},
  cinemaMode = false,
  homeReturn = false,
  shownFeature = "",
  homeOffset = 0;
function storePrefs(changes) {
  Object.assign(prefs, changes);
  post("desktop", prefs);
}
function desktopAppearance() {
  document.body.dataset.theme = Object.hasOwn(themes, prefs.theme) ? prefs.theme : "midnight";
  document.body.classList.toggle("folded", !!prefs.folded);
  document.body.classList.toggle("cinema", cinemaMode);
  document.body.classList.toggle("still", !!prefs.still);
}
function homeOrder() {
  const input = Array.isArray(prefs.order) ? prefs.order : [];
  return [...new Set([...input, ...Object.keys(homeRows)])].filter((k) =>
    Object.hasOwn(homeRows, k),
  );
}
function enabledShelf(k) {
  return !(prefs.hidden || ["today"]).includes(k);
}
const words = (x) =>
  Array.isArray(x)
    ? x.map((n) => (typeof n === "string" ? n : n?.name)).filter(Boolean)
    : typeof x === "string"
      ? x.split(/,\s*/).filter(Boolean)
      : [];
function recentMovies() {
  const byId = new Map(state.movies.map((m) => [m.id, m]));
  const found = new Set();
  for (const r of [...(state.live?.sessions || []), ...(state.history || [])]) {
    const m = r.title_id ? byId.get(r.title_id) : state.movies.find((m) => m.meta.name === r.title);
    if (m) found.add(m);
  }
  return [...found].slice(0, 20);
}
function similar(list, seed) {
  const genres = new Set(words(seed?.meta.genres)),
    people = new Set(words(seed?.meta.cast).slice(0, 6));
  return list
    .filter((m) => m !== seed)
    .map((m) => ({
      m,
      score:
        words(m.meta.genres).filter((g) => genres.has(g)).length * 3 +
        words(m.meta.cast).filter((p) => people.has(p)).length * 2 +
        (seed?.meta.group && seed.meta.group === m.meta.group ? 10 : 0),
    }))
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.m);
}
const addedTime = (m) => Math.max(0, ...m.versions.map((v) => v.added || v.modified || 0));
const runMins = (m) =>
  m.versions.find((v) => v.media?.duration)?.media.duration / 60 || parseInt(m.meta.runtime) || 0;
function filmShelf(label, items, extra = "") {
  if (!items.length) return "";
  return `<section class="shelf"><div class="heading"><h2>${esc(label)}</h2>${extra}<div class="stepStrip">${ib("rail:left", "back", "Scroll left") + ib("rail:right", "chevron", "Scroll right")}</div></div>${cards(items)}</section>`;
}
function pickButton(m, text, cls = "primary", glyph = "play") {
  return `<button class="${cls}" data-do="pick" data-id="${esc(m.id)}">${icon(glyph, 16, glyph === "play")}${esc(text)}</button>`;
}
function spotlight(list) {
  const x = list.find((m) => m.id === shownFeature) || list[0];
  if (!x) return "";
  const m = x.meta,
    pos = list.indexOf(x);
  return `<article class="bigscreen spotlight marquee">${img(m.background || m.poster, "wall")}
 <div class="stage"><div class="story"><h1 class="screenTitle">${img(m.logo, "wordmark")}<span>${esc(m.name)}</span></h1>
 ${details(m)}${m.description && m.description !== m.name ? `<p>${esc(m.description)}</p>` : ""}
 <div class="heroButtons">${pickButton(x, m.type === "series" ? "Browse episodes" : "View streams")}${btn("surprise", "Surprise me", "shuffle", "glass")}</div>
 </div></div>${list.length > 1 ? `<div class="reelSteps">${ib("feature:prev", "back", "Previous feature")}<span>${pad(pos + 1)}<em>/</em>${pad(list.length)}</span>${ib("feature:next", "chevron", "Next feature")}</div>` : ""}</article>`;
}
const features = () =>
  [...state.movies]
    .sort(
      (a, b) =>
        Number(!!b.meta.background) - Number(!!a.meta.background) || addedTime(b) - addedTime(a),
    )
    .slice(0, 9);
function homePage() {
  if (!state.movies.length && state.progress.busy)
    return '<div class="skeleton" role="status" aria-label="Reading library"><span></span><i></i><i></i><i></i><i></i><i></i></div>';
  const recent = recentMovies(),
    all = state.movies,
    latest = all.slice().sort((a, b) => addedTime(b) - addedTime(a));
  const suggested = recent[0] ? similar(all, recent[0]).filter((m) => !recent.includes(m)) : [];
  const choices = suggested.length ? suggested : all.filter((m) => !recent.includes(m));
  const tonight = choices[Math.floor(Date.now() / 86400000) % choices.length] || all[0];
  const output = homeOrder()
    .filter(enabledShelf)
    .map((k) => {
      if (k === "spot") return spotlight(features());
      if (k === "recent") return filmShelf(homeRows[k], recent);
      if (k === "added") return filmShelf(homeRows[k], latest.slice(0, 24));
      if (k === "sets") return collectionTiles(rows().filter(isCollection));
      if (k === "today") {
        const memories = clips().filter((m) => !m.meta.album && onThisDay(m));
        return memories.length
          ? `<section class="todayHome"><h2>On this day</h2>${memoryGrid(memories.slice(0, 6))}</section>`
          : "";
      }
      if (k === "tonight" && tonight)
        return `<section class="tonight">${img(tonight.meta.background || tonight.meta.poster, "cover")}<div><h2>Tonight’s pick</h2><h3>${esc(tonight.meta.name)}</h3>${details(tonight.meta)}<p>${suggested.length ? "Because you streamed " + esc(recent[0].meta.name) : "A daily pick from this library"}</p>${pickButton(tonight, "See details", "glass", "chevron")}</div></section>`;
      if (k === "discover")
        return filmShelf(
          "Rediscover",
          latest
            .reverse()
            .filter((m) => !recent.includes(m) && m !== tonight)
            .slice(0, 16),
        );
      return "";
    })
    .join("");
  return (
    (output ||
      (!all.length
        ? library()
        : empty(
            "library",
            "Make Home yours",
            "Choose the sections you want here.",
            btn("customHome", "Customize Home", "settings"),
          ))) +
    `<div class="indexBar">${btn("customHome", "Customize Home", "settings", "quiet")}${btn("surprise", "Surprise me", "shuffle", "quiet", !all.length)}${btn("stats", "Library statistics", "stats", "quiet")}</div>`
  );
}
function customHome() {
  showPanel(
    "Customize Home",
    `<p>Move or hide sections. Changes apply to this PC immediately.</p>${homeOrder()
      .map(
        (k, i) =>
          `<div class="homeEdit"><label><input type="checkbox" data-home="${k}" ${enabledShelf(k) ? "checked" : ""}>${homeRows[k]}${k === "today" ? " (personal videos)" : ""}</label>${ib("orderUp:" + i, "up", "Move up") + ib("orderDown:" + i, "down", "Move down")}</div>`,
      )
      .join("")}`,
  );
}
function surprise() {
  const genres = [...new Set(state.movies.flatMap((m) => words(m.meta.genres)))].sort();
  showPanel(
    "Surprise me",
    `<p>Pick a movie from this library.</p><div class="pickFilters"><label>Genre<select id="rollGenre">${choiceOptions([["", "Any genre"], ...genres.map((g) => [g, g])], "")}</select></label>
 <label>Runtime<select id="rollTime">${choiceOptions(
   [
     ["", "Any length"],
     ["90", "Under 90 minutes"],
     ["120", "Under 2 hours"],
     ["150", "Under 2½ hours"],
   ],
   "",
 )}</select></label></div>${btn("roll", "Pick a movie", "shuffle", "primary")}<div id="rollResult" aria-live="polite"></div>`,
  );
}
let lastRoll;
function roll() {
  const genre = $("#rollGenre").value,
    limit = Number($("#rollTime").value);
  const list = state.movies.filter(
    (m) =>
      m.meta.type === "movie" &&
      (!genre || words(m.meta.genres).includes(genre)) &&
      (!limit || (runMins(m) > 0 && runMins(m) < limit)),
  );
  const eligible = list.length > 1 ? list.filter((m) => m !== lastRoll) : list;
  const m = (lastRoll = eligible[Math.floor(Math.random() * eligible.length)]);
  $("#rollResult").innerHTML = m
    ? `${poster(m.meta)}<div><h2>${esc(m.meta.name)}</h2>${details(m.meta)}${pickButton(m, "View streams")}</div>`
    : "<p>No movies match. Try another genre or length.</p>";
}
function stats() {
  const files = state.movies.flatMap((m) => m.versions),
    seconds = files.reduce((n, v) => n + (v.media?.duration || 0), 0);
  const bars = (name, list) => {
    const groups = new Map();
    for (const value of list) {
      const key = value || "Unknown";
      groups.set(key, (groups.get(key) || 0) + 1);
    }
    return `<h3>${name}</h3>${[...groups.entries()]
      .sort((a, b) => b[1] - a[1])
      .map(
        ([k, v]) =>
          `<div class="barStat"><span>${esc(k)}</span><meter min="0" max="${list.length}" value="${v}"></meter><b>${v}</b></div>`,
      )
      .join("")}`;
  };
  return `<div class="stats"><h2>${count(state.movies.length, "title")} across ${count(files.length, "file")}</h2><p>${fmt(
    files.reduce((n, v) => n + v.size, 0),
    2,
  )} on disk / ${Math.floor(seconds / 3600)}h ${Math.floor(seconds / 60) % 60}m of measured runtime</p><p>Includes all versions in the main library. Personal folders stay separate.</p>${bars(
    "Resolution",
    files.map((v) => v.quality),
  )}${bars(
    "Video codecs",
    files.map((v) => v.media?.codec),
  )}${bars(
    "Genres",
    state.movies.flatMap((m) => words(m.meta.genres)),
  )}</div>`;
}
