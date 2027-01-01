function saveBar() {
  return (
    '<footer class="sticky"><p id="pending"></p>' +
    btn("revert", "Discard", null, "quiet", !dirty()) +
    btn("save", "Save changes", null, "primary", !dirty()) +
    "</footer>"
  );
}
function folderChanged() {
  return (
    JSON.stringify(draft.sources) !== JSON.stringify(state.config.sources) ||
    JSON.stringify(sources(draft)) !== JSON.stringify(sources(state.config))
  );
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
 <div class="panel roots">${roots(folders, locked)}
 ${locked ? '<div class="simple"><p>Stop sharing to change folders. You can still edit rows.</p></div>' : `<div class="field"><label for="networkPath">Local path or Windows share</label><div class="flex"><input id="networkPath" placeholder="\\\\NAS\\Movies" value="${esc(pathInput)}">${btn("addPath", "Add path", "plus")}</div><p>Choose a library type before saving. Personal films, Memories and Other videos use separate links and skip online matching.</p></div>`}</div>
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
 ${selectRow(i, "source", "Folder", [["", "All folders"], ...folders.filter((f) => !personalPaths(draft).includes(f)).map((f) => [f, f])])}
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
  draft.sources ??= {};
  draft.sources[f] = { kind: "", share: false, search: false, history: false, seasons: [] };
  pathInput = "";
  render();
}
let pathInput = "";
