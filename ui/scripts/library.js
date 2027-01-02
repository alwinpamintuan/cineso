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
 <h1 class="screenTitle">${img(m.logo, "wordmark")}<span>${esc(m.name)}</span></h1>
 ${details(m)}${description}${all ? "" : detailActions(movie)}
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
  if (isCollection(row)) return collectionTitles(row);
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

function rows() {
  return state.config.rows
    .filter((r) => r.enabled && !personalRow(r))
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
 ${seasonRail(x, seasons)}<div class="episodes">${episodes
   .map((v) => {
     const files = x.versions.filter((f) =>
       f.episodes.some(([s, e]) => s === v.season && e === v.episode),
     );
     const expanded = episode === v.episode;
     return `<div class="episode"><button class="epRow" aria-expanded="${expanded}" data-do="episode" data-id="${v.episode}">
    <div class="still">${icon("film", 26)}${img(v.thumbnail || x.meta.background, "cover")}</div>
    <div class="blurb"><small>${season ? "S" + pad(season) + "  E" + pad(v.episode) : "Special " + pad(v.episode)}${v.runtime ? " / " + esc(v.runtime) : ""}</small>
    <h3>${esc(v.title)}</h3>${v.released ? `<small>${esc(v.released.slice(0, 10))}</small>` : ""}${v.overview ? "<p>" + esc(v.overview) + "</p>" : ""}</div><small>${count(files.length, "stream")}</small>${icon("chevron")}</button>
    ${expanded ? fileList(files, false) : ""}
   </div>`;
   })
   .join("")}</div>`;
}
function titleView(movie) {
  return `<div class="actionbar">${btn("back", homeReturn ? "Home" : fromHealth ? "Health" : filter ? "Results" : listing ? "Back to titles" : "Library", "back", "quiet")}
 <div class="flex">${btn("note:" + movie.id, "Edit details", "settings", "quiet")} ${state.config.online ? `<button class="quiet" data-do="match" data-id="${movie.id}">${icon(movie.ids?.length ? "check" : "search", 15)}${movie.ids?.length ? "Match Studio" : "Match title"}</button>` : ""}</div></div>
 ${banner(movie)}
 ${movie.meta.group ? '<section class="shelf"><h2>' + esc(movie.meta.group) + "</h2>" + cards(state.movies.filter((m) => m.meta.group === movie.meta.group)) + "</section>" : ""}
 ${movie.meta.type === "series" ? episodeView(movie) : fileList(movie.versions, true)}
 ${creditList(movie)}${filmShelf("More like this", similar(state.movies, movie).slice(0, 12))}`;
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
  if (!s.movies.length && personalPaths(s.config).length)
    return empty(
      "film",
      "Your personal library",
      "Personal videos are in Memories.",
      btn("memories", "Open Memories", "film", "primary"),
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
      collectionHeading(
        s.config.rows.find((r) => r.id === listing && !personalRow(r)),
        found.length,
      ) +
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
    collectionTiles(shelves.filter(isCollection)) +
    shelves
      .map(
        (r) =>
          `<section class="shelf"><div class="heading"><button class="rowName" data-do="list" data-id="${r.id}">${esc(r.name)} ${icon("chevron", 15)}</button><small>${count(r.titles.length, "title")}</small></div>${cards(r.titles)}</section>`,
      )
      .join("") +
    `<div class="indexBar">${btn("all", "All titles (" + s.movies.length + ")", "library", "quiet")}${s.config.online && missing ? btn("missing", "Needs matching (" + missing + ")", "search", "quiet") : ""}<span>${p.busy ? "Scanning…" : p.watching ? "Watching folders" : "Periodic scan"}</span>${ib("refresh", "refresh", "Rescan folders", p.busy ? "quiet busy" : "quiet")}</div>`
  );
}
