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
  home: "Home",
  library: "Library",
  memories: "Memories",
  activity: "Activity",
  organize: "Organize",
  health: "Health",
  connect: "Connect",
  stats: "Statistics",
  settings: "Settings",
};
const dirty = () => JSON.stringify(draft) !== JSON.stringify(state.config);

let scene = "",
  season = null,
  episode = null,
  searchOpen = false,
  listing = "",
  shelfScroll = 0;
const sources = (c) => [c.folder, ...c.extra].filter(Boolean);
const typeName = (k) => (k === "series" ? "TV shows" : "Movies");
const pad = (n) => String(n).padStart(2, "0");

function go(p) {
  if (dirty() && p !== page)
    return ask("Discard changes?", "Your saved settings will stay in use.", "Discard", () => {
      draft = structuredClone(state.config);
      go(p);
    });
  homeReturn = false;
  if (p !== "library") {
    selected = "";
    listing = "";
    searchOpen = false;
    filter = "";
  }
  if (p === "library") {
    listing = "";
    searchOpen = false;
    selected = "";
    filter = "";
  }
  if (p === "memories") {
    memoryID = memoryParent = "";
  }
  fromHealth = false;
  page = p;
  $("main").scrollTop = 0;
  render();
}
