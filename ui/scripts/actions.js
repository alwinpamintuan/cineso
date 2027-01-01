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
      rule === "new"
        ? "Recently added"
        : rule
          ? collections.find((x) => x[0] === rule)[1]
          : "New row";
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
    if (draft.sources) delete draft.sources[f];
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
