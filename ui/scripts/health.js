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
