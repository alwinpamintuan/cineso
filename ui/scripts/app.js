// Render the active page and apply snapshots sent by the Rust host.
function pending() {
  if (!$("#pending")) return;
  $("#pending").textContent = folderChanged()
    ? "Check library types and access before saving."
    : draft.ip !== state.config.ip || draft.port !== state.config.port
      ? "Update your add-on link after saving."
      : dirty()
        ? "Unsaved changes"
        : "";
  for (const b of document.querySelectorAll("footer.sticky button"))
    b.disabled = !dirty() || waiting;
}

let previousArt;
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
  desktopChrome();
  markActivity();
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
    page === "stats"
      ? head("Library statistics", "Files, runtime and formats")
      : ["home", "setup", "library"].includes(page)
        ? ""
        : page === "memories"
          ? head(
              "Memories",
              "Personal films and family videos",
              btn("organize", "Manage folders", "folder"),
            )
          : page === "activity"
            ? head("Activity", "Streams from this PC", activityTabs())
            : page === "settings"
              ? head("Settings", "Matching, connection and Windows preferences.")
              : page === "organize"
                ? head("Organize", "Choose your folders and arrange the rows on your home screen.")
                : page === "health"
                  ? head(
                      "Library health",
                      count(s.movies.length, "title") + " in your library",
                      btn(
                        "refresh",
                        s.progress.busy ? "Scanning…" : "Rescan",
                        "refresh",
                        "",
                        s.progress.busy,
                      ),
                    )
                  : head("Connect", "Play your local files in Nuvio.");
  $("#content").innerHTML =
    page === "home"
      ? homePage()
      : page === "setup"
        ? setup()
        : page === "stats"
          ? stats()
          : page === "library"
            ? library()
            : page === "memories"
              ? memories()
              : page === "activity"
                ? activityPage()
                : page === "organize"
                  ? organize()
                  : page === "settings"
                    ? settings()
                    : page === "health"
                      ? healthPage()
                      : connect();
  const big = $(".bigscreen"),
    artKey = big?.querySelector(".wall")?.src;
  if (big && artKey !== previousArt) big.classList.add("enterArt");
  previousArt = artKey;
  contactUpdate();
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
          (b) =>
            b.dataset.do === action && b.dataset.key === key && b.dataset.id === focus.dataset.id,
        )
      : null;
  if (el) {
    el.focus({ preventScroll: true });
    if (pos != null && el.setSelectionRange) el.setSelectionRange(pos, pos);
  }
}

window.receive = (type, msg) => {
  if (type === "controller") return controllerKey(msg);
  if (type === "cinema") return receiveTask(msg);
  if (type === "navigate" && state && Object.hasOwn(pages, msg)) {
    post("navigated");
    go(msg);
    return;
  }
  if (type === "collection") return replySet(msg);
  if (type === "studio") return studioReply(msg);
  if (type === "restored") {
    page = "organize";
    waiting = false;
    applied = true;
    return;
  }
  if (type === "activity") return updateActivity(msg);
  if (type === "toast") return toast(msg);
  if (type === "folder") {
    if (["organize", "setup"].includes(page) && !state.sharing) {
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
    prefs = msg.desktop || {};
    page = msg.config.folder ? "home" : prefs.guided ? "organize" : "setup";
    draft = structuredClone(msg.config);
  }
  if (applied) {
    draftResults.clear();
    draft = structuredClone(msg.config);
    toast(page === "organize" ? "Library saved" : "Settings saved");
    if (page === "setup" && advanceOnSave) setupStep++;
    else if (page !== "setup" && !state.config.folder && draft.folder) page = "home";
    advanceOnSave = false;
    applied = false;
  }
  if (msg.error) {
    waiting = false;
    $("main").scrollTop = 0;
  }
  if (
    !state &&
    personalPaths(msg.config).length === sources(msg.config).length &&
    msg.config.folder
  )
    page = "memories";
  if (page === "memories" && !personalPaths(msg.config).length) page = "library";
  if (msg.error && $("#studio").open) messageStudio(msg.error);
  if (!msg.sharing && waitingQR) hidePanel();
  state = msg;
  render();
};
