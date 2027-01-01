// Edit a copy. Only the existing Save changes action publishes the new order and membership.
let composer = null,
  collectionSerial = 0,
  previewDelay;
const collectionFields = [
  ["quality", "Resolution"],
  ["range", "Video range"],
  ["audio", "Audio format"],
  ["language", "Audio language"],
  ["subtitles", "Subtitle language"],
  ["genre", "Genre"],
  ["minutes", "Runtime in minutes"],
  ["year", "Release year"],
  ["added", "Added to library"],
  ["modified", "File modified"],
  ["recorded", "Recorded"],
  ["episodes", "Episode gaps"],
];
const collectionValues = {
  quality: [
    ["2160", "4K"],
    ["1080", "1080p"],
    ["720", "720p"],
    ["480", "480p"],
    ["4320", "8K"],
  ],
  range: [
    ["HDR", "Any HDR"],
    ["Dolby Vision", "Dolby Vision"],
    ["HDR (PQ)", "HDR (PQ)"],
    ["HDR10+", "HDR10+"],
    ["HLG", "HLG"],
    ["SDR", "SDR"],
  ],
  episodes: [
    ["complete", "No known gaps"],
    ["missing", "Has missing episodes"],
  ],
};
const comparisons = [
  ["min", "At least"],
  ["max", "At most"],
  ["eq", "Exactly"],
  ["under", "Under"],
];
const languages = [
  "English",
  "Japanese",
  "Filipino",
  "Tagalog",
  "Korean",
  "French",
  "Spanish",
  "German",
  "Chinese",
  "Italian",
  "Portuguese",
  "Hindi",
  "Thai",
];
const dateFields = ["added", "modified", "recorded"];
function makeCondition(field) {
  let value =
    collectionValues[field]?.[0]?.[0] ||
    {
      audio: "Atmos",
      language: "English",
      subtitles: "English",
      genre: "Drama",
      minutes: "90",
      year: "2020",
    }[field] ||
    "30";
  const op = dateFields.includes(field)
    ? "days"
    : field === "minutes"
      ? "under"
      : ["quality", "year"].includes(field)
        ? "min"
        : "eq";
  return { field, op, value };
}
function newShelf() {
  return {
    id: "c" + crypto.getRandomValues(new Uint32Array(2)).join("-"),
    name: "",
    kind: "movie",
    source: "",
    rule: "",
    sort: "title",
    enabled: true,
    collection: { mode: "smart", personal: false, any: false, art: "", filters: [], picks: [] },
  };
}
function openComposer(index = -1, imported = null, scope = "") {
  const row = imported || (index >= 0 ? structuredClone(draft.rows[index]) : newShelf());
  if (!isCollection(row)) row.collection = newShelf().collection;
  if (imported) row.enabled = true;
  composer = {
    index,
    row,
    scope,
    imported: !!imported,
    serial: ++collectionSerial,
    ids: [],
    query: "",
    limit: 80,
  };
  paintEditor();
  $("#collectionDialog").showModal();
  $("#setName").focus();
  $("#setName").select();
}
function availableTitles(row) {
  if (personalRow(row) && !row.source) return [];
  const pool = personalRow(row) ? clips() : state.movies;
  const seen = new Set();
  return pool.filter((m) => {
    if (
      m.meta.type !== row.kind ||
      (row.source && !m.versions.some((v) => v.source === row.source))
    )
      return false;
    const id = m.catalogId || m.id;
    if (seen.has(id)) return false;
    seen.add(id);
    return true;
  });
}
function ruleEditor(r, i) {
  const fields = collectionFields.filter(
    ([field]) =>
      (field !== "episodes" || (composer.row.kind === "series" && !personalRow(composer.row))) &&
      (field !== "recorded" || personalRow(composer.row)),
  );
  const ops = dateFields.includes(r.field)
    ? [
        ["days", "Last N days"],
        ["from", "On or after"],
        ["until", "On or before"],
      ]
    : ["minutes", "year", "quality"].includes(r.field)
      ? comparisons
      : null;
  const type = dateFields.includes(r.field) && r.op !== "days" ? "date" : ops ? "number" : "text";
  const options = collectionValues[r.field];
  return `<div class="condition" data-condition="${i}">
 <select aria-label="Rule ${i + 1} field" data-filter="field">${choiceOptions(fields, r.field)}</select>
 ${ops ? `<select aria-label="Rule ${i + 1} condition" data-filter="op">${choiceOptions(ops, r.op)}</select>` : ""}
 ${
   options
     ? `<select data-filter="value" aria-label="Rule ${i + 1} value">${choiceOptions(options, r.value)}</select>`
     : `<input type="${type}" ${type === "number" ? 'min="1" step="1"' : ""} list="options-${r.field}" placeholder="${type === "text" ? "Enter a value" : "Value"}" aria-label="Rule ${i + 1} value" data-filter="value" value="${esc(r.value)}" maxlength="80">`
 }
 ${ib("delRule:" + i, "close", "Remove rule " + (i + 1))}</div>`;
}
function dataLists() {
  const genres = [
    ...new Set([
      "Action",
      "Adventure",
      "Animation",
      "Comedy",
      "Drama",
      "Family",
      "Science Fiction",
      "Thriller",
      ...state.movies.flatMap((x) => x.meta.genres || []),
    ]),
  ].sort();
  const options = {
    genre: genres,
    language: languages,
    subtitles: languages,
    audio: ["Atmos", "TrueHD", "E-AC-3", "AC-3", "DTS", "DTS-HD MA", "AAC", "FLAC", "5.1", "7.1"],
  };
  return Object.entries(options)
    .map(
      ([field, values]) =>
        `<datalist id="options-${field}">${values.map((v) => `<option value="${esc(v)}"></option>`).join("")}</datalist>`,
    )
    .join("");
}
function paintEditor() {
  const { row: r, index, scope, imported } = composer,
    c = r.collection,
    picks = c.mode === "picks";
  const paths = sources(state.config);
  const folders = paths.filter(
    (p) => !scope || (scope === "personal") === personalPaths(state.config).includes(p),
  );
  const options = folders.map((p) => [
    p,
    (personalPaths(state.config).includes(p) ? "Personal / " : "") + p,
  ]);
  if (scope === "personal" || scope === "folder") options.unshift(["", "Choose a folder"]);
  else options.unshift(["", "All movies and TV folders"]);
  const label = index >= 0 ? "Edit collection" : imported ? "Import collection" : "New collection";
  const order = picks ? [["manual", "My order"], ...rowOrder] : rowOrder;
  const reset = !!c.picks.length;
  const dialog = $("#collectionDialog");
  dialog.innerHTML = `<div class="setHead"><div>${icon("library", 20)}<h2 id="setHeading">${label}</h2></div>${ib("closeSet", "close", "Close collection editor")}</div>
 <div class="builder">
 <section class="setForm">
 <div class="setIdentity"><button data-do="setArt" id="setArt" title="Choose a JPG or PNG" aria-label="Choose collection artwork">${img(c.art, "cover") || icon("plus", 22)}<span>${c.art ? "Change" : "Artwork"}</span></button>
 <div><label>Collection name<input id="setName" maxlength="60" value="${esc(r.name)}" placeholder="Friday night films"></label>
 <div class="setModes">${["smart", "picks"].map((key) => `<button aria-pressed="${key === c.mode}" data-do="setMode:${key}">${key === "smart" ? "Smart" : "Hand-picked"}</button>`).join("")}</div></div></div>
 ${c.art ? btn("unsetArt", "Remove artwork", null, "quiet") : ""}
 <div class="setPair"><label>Content<select id="setKind" ${reset ? "disabled" : ""}>${choiceOptions(
   personalRow(r)
     ? [
         ["movie", "Videos"],
         ["series", "Albums"],
       ]
     : [
         ["movie", "Movies"],
         ["series", "TV shows"],
       ],
   r.kind,
 )}</select></label>
 <label>Order<select id="setSort">${choiceOptions(order, r.sort)}</select></label></div>
 <label>Folder<select id="setSource" ${(reset && !!r.source) || (reset && !scope) ? "disabled" : ""}>${choiceOptions(options, r.source)}</select></label>
 <p class="scopeHint">${icon(c.personal ? "lock" : "folder", 14)}${esc(scope && scope !== "library" && !r.source ? "Select the local folder for this definition." : c.personal ? "Only in this personal library. Sharing stays unchanged." : "Visible on the main add-on when the row is enabled.")}</p>
 ${
   picks
     ? `<div class="ruleTitle"><h3>Selected titles</h3>${btn("clearPicks", "Clear", null, "quiet", !c.picks.length)}</div><div id="myPicks"></div>`
     : `<div class="ruleTitle"><h3>Rules</h3><select aria-label="Combine conditions" id="setJoin">${choiceOptions(
         [
           ["all", "Match all"],
           ["any", "Match any"],
         ],
         c.any ? "any" : "all",
       )}</select></div>
 ${r.rule ? `<p class="baseRule">Also require ${esc(collections.find((x) => x[0] === r.rule)?.[1])}${ib("dropPreset", "close", "Remove preset")}</p>` : ""}
 ${!c.filters.length && !r.rule && !personalRow(r) ? `<div class="setStarters"><small>Try a collection</small>${btn("example:short", "Under 90 minutes", null, "quiet")}${btn("example:cinema", "4K HDR with Atmos", null, "quiet")}${btn("example:shows", "Shows without gaps", null, "quiet")}</div>` : ""}
 <div id="conditions">${c.filters.map(ruleEditor).join("")}</div>${btn("addRule", "Add rule", "plus", "quiet", c.filters.length >= 16)}
 <p class="rulesHint">${c.filters.some((x) => x.field === "episodes") ? "Checks regular seasons present in the selected folder. Future episodes and specials are skipped." : "File rules use a single copy. Unknown details won’t match a rule that needs them."}</p>${dataLists()}`
 }
 </section>
 <section class="setPreview"><div class="ruleTitle"><h3>${picks ? "Choose titles" : "Live preview"}</h3><span id="setCount"></span></div>
 ${picks ? `<input id="setFind" type="search" aria-label="Search available titles" placeholder="Find a title or year" value="${esc(composer.query)}">` : ""}
 <div id="setItems"></div></section></div>
 <div class="setFoot"><small id="setMessage" role="status"></small>${btn("closeSet", "Cancel", null, "quiet")}<button id="applySet" class="primary" data-do="applySet" disabled>${icon("check", 16)}${index >= 0 ? "Apply changes" : "Add collection"}</button></div>`;
  if (picks) drawPicks();
  queuePreview();
}
function thumbItem(m) {
  return `<span class="setPoster">${icon("film", 16)}${img(m.meta.poster || m.meta.background, "cover")}</span>
 <span class="setName"><b>${esc(m.meta.name)}</b><small>${esc([m.meta.releaseInfo, m.versions[0]?.quality].filter(Boolean).join(" / "))}</small></span>`;
}
function drawPicks() {
  const r = composer.row,
    ids = r.collection.picks,
    all = availableTitles(r);
  const byId = new Map();
  for (const m of all)
    for (const id of [m.id, m.catalogId, ...(m.ids || [])].filter(Boolean)) byId.set(id, m);
  const chosen = new Set(ids.map((id) => byId.get(id)).filter(Boolean));
  const query = composer.query.trim().toLowerCase();
  const matches = all.filter((m) =>
    [m.meta.name, m.meta.releaseInfo].join(" ").toLowerCase().includes(query),
  );
  $("#setItems").innerHTML =
    matches
      .slice(0, composer.limit)
      .map(
        (m) =>
          `<button class="chooseFilm" data-do="pickFilm" data-id="${esc(m.catalogId || m.id)}" aria-pressed="${chosen.has(m)}">${thumbItem(m)}${icon(chosen.has(m) ? "check" : "plus", 16)}</button>`,
      )
      .join("") +
      (matches.length > composer.limit ? btn("moreFilms", "Show more", null, "quiet") : "") ||
    "<p>No titles found in this folder.</p>";
  $("#myPicks").innerHTML =
    ids
      .map(
        (id, i) =>
          `<div class="chosenFilm"><span>${i + 1}</span><b>${esc(byId.get(id)?.meta.name || "Unavailable title")}</b>${r.sort === "manual" ? ib("movePick:" + i, "up", "Move title up") + ib("lowerPick:" + i, "down", "Move title down") : ""}${ib("deletePick:" + i, "close", "Remove title")}</div>`,
      )
      .join("") || "<p>Use the list to add titles in your preferred order.</p>";
  $("#setKind").disabled = !!ids.length;
  $("#setSource").disabled = !!ids.length && (!composer.scope || !!r.source);
  $('[data-do="clearPicks"]').disabled = !ids.length;
  $("#setCount").textContent = ids.length + " selected";
}
function disableSet(text) {
  $("#setMessage").textContent = text;
  $("#applySet").disabled = true;
}
function setReady() {
  const r = composer.row;
  if (!r.name.trim()) return disableSet("Give this collection a name.");
  if (!composer.ready) return;
  $("#applySet").disabled = false;
  $("#setMessage").textContent = "Select Save changes in Organize to publish.";
}
function queuePreview() {
  clearTimeout(previewDelay);
  const { row: r, scope } = composer;
  const request = ++collectionSerial;
  composer.request = request;
  composer.ready = false;
  $("#applySet").disabled = true;
  const manual = r.collection.mode === "picks";
  if (!manual) {
    $("#setCount").textContent = "";
    $("#setItems").innerHTML = "";
  }
  if (["folder", "personal"].includes(scope) && !r.source)
    return disableSet("Choose a folder to finish importing.");
  if (manual && !r.collection.picks.length) return disableSet("Choose one or more titles.");
  if (r.collection.filters.some((f) => !f.value.trim())) return disableSet("Complete each rule.");
  $("#setMessage").textContent = "Checking titles…";
  previewDelay = setTimeout(() => post("collectionPreview", { row: r, request }), 120);
}
function replySet(msg) {
  const { op, request, data } = msg;
  if (!data) return;
  if (op === "collectionExport" || op === "collectionImport") {
    if (data.error || data.notice) return toast(data.error || data.notice);
    if (data.imported && page === "organize" && !folderChanged() && !$("#collectionDialog").open)
      return openComposer(-1, data.imported, data.scope);
    return;
  }
  if (!composer || !$("#collectionDialog").open) return;
  if (op === "collectionImage") {
    if (request !== composer.serial) return;
    if (data.error) return ($("#setMessage").textContent = data.error);
    composer.row.collection.art = data.art;
    paintEditor();
    return;
  }
  if (request !== composer.request) return;
  if (data.error) return disableSet(data.error);
  composer.ids = data.ids;
  if (composer.row.collection.mode === "smart") {
    const items = membersFor(composer.row, data.ids);
    $("#setCount").textContent = count(data.ids.length, "title");
    $("#setItems").innerHTML =
      items
        .slice(0, 60)
        .map((m) => `<div class="chooseFilm">${thumbItem(m)}</div>`)
        .join("") + (items.length > 60 ? "<p>Showing the first 60 matches.</p>" : "") ||
      "<p>No matches yet. Try changing a rule or add more titles later.</p>";
  }
  composer.ready = true;
  setReady();
}

document.addEventListener("input", (event) => {
  const t = event.target;
  if (!composer || !t.closest("#collectionDialog")) return;
  const r = composer.row,
    c = r.collection;
  if (t.id === "setName") {
    r.name = t.value;
    setReady();
    return;
  }
  if (t.id === "setFind") {
    composer.query = t.value;
    composer.limit = 80;
    drawPicks();
    return;
  }
  if (t.id === "setSource" || t.id === "setKind") {
    const previous = r.source,
      personal = c.personal;
    composer.priorPicks = null;
    composer.priorSmart = null;
    if (t.id === "setKind") r.kind = t.value;
    else {
      r.source = t.value;
      c.personal = personalPaths(state.config).includes(r.source) || composer.scope === "personal";
    }
    if (c.personal !== personal || (personal && previous !== r.source)) {
      c.art = "";
      composer.serial = ++collectionSerial;
    }
    c.filters = c.filters.filter(
      (f) =>
        (f.field !== "episodes" || (r.kind === "series" && !c.personal)) &&
        (f.field !== "recorded" || c.personal),
    );
    composer.query = "";
    paintEditor();
    return;
  }
  if (t.id === "setSort") {
    r.sort = t.value;
    if (c.mode === "picks") drawPicks();
  } else if (t.id === "setJoin") c.any = t.value === "any";
  else if (t.dataset.filter) {
    const i = Number(t.closest(".condition").dataset.condition);
    const f = c.filters[i];
    if (t.dataset.filter === "field") {
      c.filters[i] = makeCondition(t.value);
      paintEditor();
      return;
    }
    if (t.dataset.filter === "op" && dateFields.includes(f.field)) {
      if (t.value === "days") f.value = "30";
      else if (f.op === "days") f.value = calendar();
      f.op = t.value;
      paintEditor();
      return;
    }
    f[t.dataset.filter] = t.value;
  } else return;
  queuePreview();
});
function collectionAction(a, b) {
  const [op, key] = a.split(":"),
    idx = Number(key);
  if (op === "compose" || op === "readSet") {
    if (folderChanged()) {
      toast("Save your folders before editing collections.");
      return true;
    }
    if (!state.config.folder) {
      toast("Choose a folder first.");
      return true;
    }
    if (op === "compose") openComposer(key === undefined ? -1 : idx);
    else post("collectionImport", {});
    return true;
  }
  if (op === "writeSet") {
    post("collectionExport", { row: draft.rows[idx] });
    return true;
  }
  if (op === "privateShelf") {
    memoryShelf = b.dataset.id || "";
    render();
    $("main").scrollTop = 0;
    return true;
  }
  if (!composer || !$("#collectionDialog").open) return false;
  const r = composer.row,
    c = r.collection;
  if (op === "applySet" || op === "closeSet") {
    if (op === "applySet") {
      if (!composer.ready || !r.name.trim()) return true;
      r.name = r.name.trim();
      const n = composer.index < 0 ? draft.rows.length : composer.index;
      draft.rows[n] = r;
      draftResults.set(r.id, { definition: definitionKey(r), ids: composer.ids });
      $("#collectionDialog").close();
      render();
      $("#row-" + n).scrollIntoView({ block: "center" });
      $("#row-" + n).focus({ preventScroll: true });
    } else $("#collectionDialog").close();
    composer = null;
    clearTimeout(previewDelay);
    return true;
  }
  if (op === "example") {
    const recipe = {
      short: ["Under 90 minutes", "movie", ["minutes"]],
      cinema: ["4K HDR with Atmos", "movie", ["quality", "range", "audio"]],
      shows: ["Shows without gaps", "series", ["episodes"]],
    }[key];
    if (!r.name.trim()) r.name = recipe[0];
    r.kind = recipe[1];
    c.filters = recipe[2].map(makeCondition);
    c.any = false;
    paintEditor();
    $(".condition select").focus();
    return true;
  }
  if (op === "setArt") {
    post("collectionImage", { request: composer.serial });
    return true;
  }
  if (op === "unsetArt") c.art = "";
  else if (op === "setMode") {
    if (c.mode === key) return true;
    if (key === "picks") {
      composer.priorSmart = { filters: c.filters, rule: r.rule, sort: r.sort };
      r.rule = "";
      r.sort = "manual";
      c.filters = [];
      c.picks = composer.priorPicks || [];
    } else {
      composer.priorPicks = c.picks;
      c.picks = [];
      r.rule = composer.priorSmart?.rule || "";
      r.sort = composer.priorSmart?.sort || "title";
      c.filters = composer.priorSmart?.filters || [];
    }
    c.mode = key;
  } else if (op === "addRule") {
    const newField =
      ["quality", "range", "audio", "language", "genre", "minutes", "year", "added"].find(
        (f) => !c.filters.some((x) => x.field === f),
      ) || "quality";
    c.filters.push(makeCondition(newField));
  } else if (op === "delRule") c.filters.splice(idx, 1);
  else if (op === "dropPreset") r.rule = "";
  else if (op === "moreFilms") {
    composer.limit += 80;
    drawPicks();
    return true;
  } else if (["movePick", "lowerPick", "deletePick", "pickFilm", "clearPicks"].includes(op)) {
    const pane = $("#setItems"),
      y = pane.scrollTop;
    if (op === "clearPicks") c.picks = [];
    if (op === "pickFilm") {
      const x = availableTitles(r).find((m) => (m.catalogId || m.id) === b.dataset.id);
      if (!x) return true;
      const n = c.picks.findIndex((id) => [x.id, x.catalogId, ...(x.ids || [])].includes(id));
      if (n < 0) c.picks.push(b.dataset.id);
      else c.picks.splice(n, 1);
    }
    if (op === "deletePick") c.picks.splice(idx, 1);
    if (op === "movePick" || op === "lowerPick")
      moveShelf(c.picks, idx, idx + (op === "movePick" ? -1 : 1));
    drawPicks();
    pane.scrollTop = y;
    queuePreview();
    return true;
  } else return false;
  const scroll = $(".setForm").scrollTop;
  paintEditor();
  $(".setForm").scrollTop = scroll;
  if (op === "addRule") $(".condition:last-child select").focus();
  return true;
}
