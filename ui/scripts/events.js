// Attach handlers after all screens have loaded, then request the first snapshot.
document.addEventListener(
  "error",
  (e) => {
    const img = e.target;
    if (img.tagName !== "IMG") return;
    if (img.hasAttribute("crossorigin")) {
      const src = img.src;
      img.removeAttribute("crossorigin");
      img.src = src;
    } else img.remove();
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
function saveDraft() {
  const untyped = Object.values(draft.sources || {}).some((s) => !s.kind);
  if (untyped) return toast("Choose a library type for every folder");
  if (!Number.isInteger(draft.port) || draft.port < 1024 || draft.port > 65535)
    return toast("Choose a port from 1024 to 65535");
  const commit = () => {
    waiting = true;
    pending();
    post("save", draft);
  };
  if (["organize", "setup"].includes(page) && !draft.folder) return toast("Choose a folder first");
  if (!draft.rows.some((r) => r.enabled && !personalRow(r)))
    return toast("Keep at least one main row visible");
  if (draft.rows.some((r) => !r.name.trim())) return toast("Give every row a name");
  if (
    (state.config.folder || personalPaths(draft).some((p) => draft.sources[p].share)) &&
    folderChanged()
  )
    return ask(
      "Change shared folders?",
      "Movies, TV shows and anime use your main link and may use online matching. Anyone with a personal link can access its entire folder. Check the selected library types before saving.",
      "Save folders",
      commit,
    );
  return commit();
}

document.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b || b.disabled) return;
  const a = b.dataset.do;
  if (!a || cinemaAction(a, b)) return;
  if (Object.hasOwn(pages, a)) return go(a);
  if (
    collectionAction(a, b) ||
    studioAction(a, b) ||
    memoryAction(a, b) ||
    activityAction(a, b) ||
    editAction(a, b)
  )
    return;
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
    if (dirty() && page !== "library")
      return ask("Discard changes?", "Your saved settings will stay in use.", "Discard", () => {
        draft = structuredClone(state.config);
        b.click();
      });
    if (page === "home") {
      homeReturn = true;
      homeOffset = $("main").scrollTop;
    }
    if (page !== "health") page = "library";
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
    if (homeReturn) {
      homeReturn = false;
      page = "home";
      selected = "";
      render();
      $("main").scrollTop = homeOffset;
      return;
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
  if (a === "clear") {
    filter = "";
    selected = "";
    render();
    return;
  }
  if (a === "revert") {
    draftResults.clear();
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
    advanceOnSave = false;
    return saveDraft();
  }
  if (a === "toggle" && state.sharing && currentLive().sessions.length)
    return ask("Stop sharing?", "This will disconnect every active stream.", "Stop sharing", () =>
      post("toggle"),
    );
  if (a === "toggle" && !state.sharing && dirty())
    return toast("Save or discard settings before starting");
  if (a.startsWith("reveal:")) return post("reveal", a.slice(7));
  post(a);
});
document.addEventListener("keydown", (e) => {
  if ($("#collectionDialog").open || $("#sheet").open) return;
  if ($("#studio").open) {
    if (e.key === "Enter" && e.target.id === "matchQuery") {
      e.preventDefault();
      $('[data-do="findMatch"]').click();
    }
    return;
  }
  if (e.key === "Enter" && e.target.id === "networkPath") addFolder(pathInput);
  if (e.key === "Escape" && searchOpen && !selected) editAction("closeSearch");
  if (e.key === "Enter" && ["manual", "deviceName"].includes(e.target.id)) {
    e.preventDefault();
    $("#confirm").click();
    return;
  }
  if (e.key === "Escape" && selected && !$("dialog").open && e.target.id !== "search")
    $("[data-do=back]")?.click();
  if (e.ctrlKey && e.key.toLowerCase() === "f" && page === "library") {
    e.preventDefault();
    if (!$("#search")) editAction("search");
    $("#search")?.select();
  }
});
post("ready");
