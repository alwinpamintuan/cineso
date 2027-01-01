// Row order is shared by the desktop and the matching add-on manifest.
const qualityPreferences = [
  ["best", "Highest resolution"],
  ["uhd", "Up to 4K"],
  ["hd", "Up to 1080p"],
  ["compact", "Up to 720p"],
  ["smallest", "Smallest file"],
  ["hdr", "HDR first"],
  ["sdr", "SDR first"],
];
function preferenceSetting() {
  return `<div class="setting prefStream">${icon("screen", 20)}<div><h3>Preferred stream</h3><p>Order versions in Cineso and the add-on. All copies remain available. Players can apply their own sorting.</p></div><select id="preference" aria-label="Preferred stream">${choiceOptions(qualityPreferences, draft.preference || "best")}</select></div>`;
}
const isCollection = (r) => !!r?.collection?.mode;
const personalRow = (r) => !!r?.collection?.personal;
const choiceOptions = (pairs, current) =>
  pairs
    .map(
      ([value, label]) =>
        `<option value="${esc(value)}" ${current === value ? "selected" : ""}>${esc(label)}</option>`,
    )
    .join("");
const rowOrder = [
  ["title", "Title A–Z"],
  ["recent", "Last modified"],
  ["added", "Date added"],
  ["year", "Release year"],
  ["quality", "Resolution"],
];
let draftResults = new Map(),
  memoryShelf = "";
function membersFor(row, ids) {
  const data = personalRow(row)
    ? clips().filter((m) => m.versions[0].source === row.source)
    : state.movies;
  const index = new Map(data.map((m) => [m.id, m]));
  return (ids || []).map((id) => index.get(id)).filter(Boolean);
}
const definitionKey = (row) =>
  JSON.stringify([row.collection, row.sort, row.kind, row.rule, row.source]);
function collectionTitles(row) {
  const draftRow = draftResults.get(row.id);
  const ids =
    draftRow && definitionKey(row) === draftRow.definition
      ? draftRow.ids
      : state.rowMembers?.[row.id];
  return membersFor(row, ids);
}
function collectionTiles(list, privateView = false) {
  if (!list.length) return "";
  return `<section class="shelf collectionStrip"><div class="heading"><h2>Collections</h2><small>${list.length}</small></div>
 <div class="collectionRail">${list
   .map((r) => {
     const titles = r.titles || collectionTitles(r),
       first = (titles.find((m) => m.meta.background || m.meta.poster) || titles[0])?.meta;
     const art = r.collection.art || first?.background || first?.poster;
     return `<button class="cinemaCard" data-do="${privateView ? "privateShelf" : "list"}" data-id="${esc(r.id)}">${img(art, "cover")}<span><small>${r.collection.mode === "picks" ? "Hand-picked" : "Smart collection"}</small><b>${esc(r.name)}</b><small>${count(titles.length, "title")}</small></span></button>`;
   })
   .join("")}</div></section>`;
}
function collectionHeading(row, total) {
  if (!isCollection(row)) return "";
  return `<section class="collectionFeature ${row.collection.art ? "artwork" : ""}">${img(row.collection.art, "cover")}<div><small>${row.collection.mode === "smart" ? "Smart collection" : "Hand-picked"} / ${count(total, "title")}</small><h1>${esc(row.name)}</h1></div></section>`;
}
function privateCollections() {
  const list = state.config.rows.filter(
    (r) => r.enabled && personalRow(r) && (!memoryPath || r.source === memoryPath),
  );
  const current = list.find((r) => r.id === memoryShelf);
  if (!current)
    return (
      collectionTiles(list, true) ||
      empty(
        "library",
        "No collections here",
        "Create one in Organize and choose a personal folder.",
        btn("organize", "Organize", "folder"),
      )
    );
  const items = collectionTitles(current);
  return `<div class="actionbar">${btn("privateShelf", "Collections", "back", "quiet")}</div>${collectionHeading(current, items.length)}${items.length ? memoryGrid(items) : empty("film", "No matching videos", "Edit this collection in Organize.")}`;
}
function collectionSummary(r, i) {
  const c = r.collection,
    labels = [
      c.mode === "picks" ? count(c.picks.length, "pick") : count(c.filters.length, "rule"),
      personalRow(r) ? (r.kind === "series" ? "Albums" : "Videos") : typeName(r.kind),
      r.source ? leaf(r.source) : "Main library",
    ];
  return `<div class="summaryRow">${c.art ? img(c.art, "miniArt") : icon(personalRow(r) ? "lock" : "library", 16)}<span>${esc(labels.join(" / "))}</span>${btn("compose:" + i, "Edit collection", "settings", "quiet")}${ib("writeSet:" + i, "reveal", "Export collection")}</div>`;
}
function collectionIntro() {
  return `<section class="collectionIntro"><div>${icon("library", 22)}<div><h2>Personal collections</h2><p>Build a shelf with rules or pick the titles yourself.</p></div></div><div>${btn("readSet", "Import", null, "quiet", folderChanged())}${btn("compose", "New collection", "plus", "primary", folderChanged())}</div></section>`;
}
function rowControls(r, i) {
  return `<div class="flex">
 <span class="grip" draggable="true" data-grab="${i}" title="Drag to reorder" aria-hidden="true"><svg width="14" height="21" fill="currentColor" viewBox="0 0 14 21">${[4, 10, 16].map((y) => `<circle cx="4" cy="${y}" r="1.5"/><circle cx="10" cy="${y}" r="1.5"/>`).join("")}</svg></span>
 ${ib("up:" + i, "up", "Move row up") + ib("down:" + i, "down", "Move row down")}
 <input id="row-${i}" data-row="${i}" data-prop="name" maxlength="60" aria-label="Row name" value="${esc(r.name)}">
 <small id="preview-${i}" class="previewCount">${previewCount(r)}</small>
 ${isCollection(r) ? "" : btn("compose:" + i, "Rules", null, "quiet ruleEdit", folderChanged())}
 <button role="switch" aria-label="Show row" class="switch" data-do="showRow:${i}" aria-checked="${r.enabled}"></button>
 ${ib("removeRow:" + i, "close", "Delete row")}</div>`;
}
function moveShelf(list, from, target) {
  if (!list[from] || !list[target] || from === target) return;
  const [moved] = list.splice(from, 1);
  list.splice(target, 0, moved);
}
let draggedRow = null;
function clearDrag() {
  draggedRow = null;
  for (const e of document.querySelectorAll(".isDragged,.destination"))
    e.classList.remove("isDragged", "destination");
}
document.addEventListener("dragstart", (e) => {
  const handle = e.target.closest("[data-grab]");
  if (!handle) return;
  draggedRow = +handle.dataset.grab;
  e.dataTransfer.effectAllowed = "move";
  e.dataTransfer.setData("text/plain", "Cineso row");
  handle.closest(".rowEditor").classList.add("isDragged");
});
document.addEventListener("dragover", (e) => {
  if (draggedRow === null) return;
  e.preventDefault();
  e.dataTransfer.dropEffect = "move";
  const dest = e.target.closest(".rowEditor");
  for (const el of document.querySelectorAll(".destination"))
    if (el !== dest) el.classList.remove("destination");
  if (dest && +dest.dataset.index !== draggedRow) dest.classList.add("destination");
  const main = $("main");
  if (e.clientY < main.getBoundingClientRect().top + 60) main.scrollTop -= 20;
  if (e.clientY > window.innerHeight - 90) main.scrollTop += 20;
});
document.addEventListener("drop", (e) => {
  if (draggedRow === null) return;
  e.preventDefault();
  const dest = e.target.closest(".rowEditor"),
    from = draggedRow;
  clearDrag();
  if (dest) {
    moveShelf(draft.rows, from, +dest.dataset.index);
    render();
  }
});
document.addEventListener("dragend", clearDrag);
document.addEventListener("input", (e) => {
  if (e.target.id === "preference") {
    draft.preference = e.target.value;
    pending();
  }
});
