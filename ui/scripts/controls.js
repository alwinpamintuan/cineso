let sheetType = "";
function showPanel(heading, body, kind = "") {
  const d = $("#sheet");
  sheetType = kind;
  d.innerHTML = `<div class="sheetHead"><h2 id="sheetHeading">${esc(heading)}</h2>${ib("closeSheet", "close", "Close")}</div><div class="sheetBody">${body}</div>`;
  if (!d.open) d.showModal();
  d.querySelector(".sheetBody").scrollTop = 0;
}
function hidePanel() {
  const d = $("#sheet");
  if (d.open) d.close();
  d.replaceChildren();
  sheetType = "";
  waitingQR = "";
}
function desktopChrome() {
  desktopAppearance();
  const c = state.config;
  $("nav").innerHTML = Object.entries(pages)
    .filter(([k]) => k !== "memories" || personalPaths(c).length)
    .map(
      ([k, v]) =>
        `<button data-do="${k}" aria-label="${v}" title="${v}" ${page === k ? 'aria-current="page"' : ""}>${icon(k, 19)}<span>${v}</span></button>`,
    )
    .join("");
  $("#railToggle").innerHTML = cinemaMode
    ? ib("cinema", "expand", "Exit Cinema Mode (Esc)")
    : ib("fold", "menu", prefs.folded ? "Expand sidebar" : "Collapse sidebar");
  $("#utility").innerHTML =
    ib("palette", "command", "Command palette (Ctrl+K)") +
    ib("cinema", "expand", cinemaMode ? "Exit Cinema Mode (Esc)" : "Cinema Mode (F11)");
}
function palette() {
  showPanel(
    "Go to",
    `<input id="findCommand" placeholder="Find a title, page or action" aria-label="Search commands and titles" autocomplete="off"><div id="commands"></div>`,
    "palette",
  );
  listCommands("");
  $("#findCommand").focus();
}
function listCommands(text) {
  const actions = [
    ...Object.entries(pages).filter(
      ([k]) => k !== "memories" || personalPaths(state.config).length,
    ),
    ["surprise", "Surprise me"],
    ["customHome", "Customize Home"],
    ["cinema", "Cinema Mode"],
    ["refresh", "Rescan library"],
    ["setupOpen", "Setup guide"],
    ["toolsOpen", "Media tools"],
    ["networkOpen", "Network diagnostics"],
  ];
  const found = text.trim().toLowerCase();
  $("#commands").innerHTML =
    actions
      .filter(([, name]) => name.toLowerCase().includes(found))
      .map(([key, name]) => btn(key, name, paths[key] ? key : "chevron", "quiet"))
      .join("") +
      state.movies
        .filter((m) => m.meta.name.toLowerCase().includes(found))
        .slice(0, 25)
        .map((m) => pickButton(m, joinInfo([m.meta.name, m.meta.releaseInfo]), "quiet", "film"))
        .join("") || "<p>No matches.</p>";
}
function viewMode(on) {
  cinemaMode = on;
  post("window", on ? "cinema" : "normal");
  desktopChrome();
  markActivity();
  if (on) {
    const first = $("main button:not(:disabled)") || $("nav button");
    first?.focus();
  }
}
function arrows(key) {
  const nodes = [
    ...document.querySelectorAll(
      (document.querySelector("dialog[open]") ? "dialog[open] " : "") +
        ":is(button,select,input,summary):not(:disabled)",
    ),
  ].filter((b) => b.getClientRects().length);
  const current = document.activeElement;
  if (!nodes.includes(current)) {
    nodes[0]?.focus();
    return;
  }
  const center = (b) => {
    let r = b.getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  };
  const [x, y] = center(current),
    horizontal = ["ArrowLeft", "ArrowRight"].includes(key),
    direction = ["ArrowLeft", "ArrowUp"].includes(key) ? -1 : 1;
  let score = Infinity,
    target;
  for (const el of nodes) {
    const [i, j] = center(el),
      dx = i - x,
      dy = j - y,
      along = (horizontal ? dx : dy) * direction,
      across = Math.abs(horizontal ? dy : dx);
    if (along < 4) continue;
    const cost = along + across * 3;
    if (cost < score) {
      score = cost;
      target = el;
    }
  }
  if (target) {
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}
function controllerKey(key) {
  if (!cinemaMode) return;
  const active = document.activeElement;
  if (key === "Escape") return escapeCinema();
  if (active?.tagName === "SELECT" && ["ArrowLeft", "ArrowRight"].includes(key)) {
    active.selectedIndex = Math.max(
      0,
      Math.min(active.length - 1, active.selectedIndex + (key === "ArrowLeft" ? -1 : 1)),
    );
    active.dispatchEvent(new Event("input", { bubbles: true }));
    active.dispatchEvent(new Event("change", { bubbles: true }));
    return;
  }
  if (key === "Enter") {
    active?.click();
    return;
  }
  arrows(key);
}
function escapeCinema() {
  const d = $("dialog[open]");
  if (d) {
    d.close();
    return;
  }
  if (selected && page === "library") return $("[data-do=back]")?.click();
  if (page === "memories" && memoryID) return $("[data-do=memBack]")?.click();
  viewMode(false);
}
document.addEventListener(
  "keydown",
  (e) => {
    const dialog = $("dialog[open]");
    if (e.key === "F11" && !dialog) {
      e.preventDefault();
      viewMode(!cinemaMode);
      return;
    }
    if (e.ctrlKey && e.key.toLowerCase() === "k" && !dialog) {
      e.preventDefault();
      palette();
      return;
    }
    if (e.target.id === "findCommand") {
      if (e.key === "Enter") $("#commands button")?.click();
      if (e.key === "ArrowDown") $("#commands button")?.focus();
      if (e.key !== "Escape") {
        e.stopImmediatePropagation();
        if (["Enter", "ArrowDown"].includes(e.key)) e.preventDefault();
      }
      return;
    }
    if (cinemaMode && e.key === "Escape" && !dialog) {
      e.stopImmediatePropagation();
      e.preventDefault();
      escapeCinema();
      return;
    }
    if (
      (cinemaMode || sheetType === "palette") &&
      e.key.startsWith("Arrow") &&
      !["INPUT", "SELECT", "TEXTAREA"].includes(e.target.tagName)
    ) {
      e.preventDefault();
      arrows(e.key);
    }
  },
  true,
);
document.addEventListener(
  "close",
  (e) => {
    if (e.target.id === "sheet" && !e.target.open) {
      sheetType = "";
      waitingQR = "";
      e.target.replaceChildren();
    }
  },
  true,
);
document.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  const op =
    e.target.dataset.resize || (e.target.closest("#dragArea") && e.detail !== 2 ? "drag" : "");
  if (op && !cinemaMode) {
    e.preventDefault();
    post("window", op);
  }
});
document.addEventListener("dblclick", (e) => {
  if (e.target.closest("#dragArea") && !cinemaMode) post("window", "max");
});
document.addEventListener("input", (e) => {
  if (e.target.id === "findCommand") listCommands(e.target.value);
});
document.addEventListener("change", (e) => {
  const t = e.target;
  if (t.id === "theme" || t.id === "player") {
    storePrefs({ [t.id]: t.value });
    desktopAppearance();
  }
  if (t.dataset.pref) {
    storePrefs({ [t.dataset.pref]: t.checked });
    desktopAppearance();
  }
  if (t.dataset.home) {
    const hidden = new Set(prefs.hidden || ["today"]);
    t.checked ? hidden.delete(t.dataset.home) : hidden.add(t.dataset.home);
    storePrefs({ hidden: [...hidden] });
    if (page === "home") render();
  }
});
function cinemaAction(a, b) {
  const [op, key] = a.split(":"),
    dialog = $("#sheet");
  if (dialog.open && (sheetType === "palette" || ["pick", "openArt", "pc"].includes(op)))
    hidePanel();
  if (Object.hasOwn(pages, a)) return false;
  switch (op) {
    case "window":
      post("window", key);
      break;
    case "fold":
      storePrefs({ folded: !prefs.folded });
      render();
      break;
    case "cinema":
      viewMode(!cinemaMode);
      break;
    case "closeSheet":
      hidePanel();
      break;
    case "palette":
      palette();
      break;
    case "customHome":
      customHome();
      break;
    case "orderUp":
    case "orderDown": {
      const order = homeOrder();
      moveShelf(order, +key, +key + (op === "orderUp" ? -1 : 1));
      storePrefs({ order });
      customHome();
      if (page === "home") render();
      break;
    }
    case "surprise":
      surprise();
      break;
    case "roll":
      roll();
      break;
    case "rail": {
      const strip = b.closest(".shelf").querySelector(".strip");
      strip.scrollBy({
        left: (key === "left" ? -1 : 1) * strip.clientWidth * 0.85,
        behavior:
          prefs.still || matchMedia("(prefers-reduced-motion: reduce)").matches
            ? "instant"
            : "smooth",
      });
      break;
    }
    case "feature": {
      const list = features(),
        index = Math.max(
          0,
          list.findIndex((x) => x.id === shownFeature),
        );
      shownFeature = list[(index + list.length + (key === "next" ? 1 : -1)) % list.length]?.id;
      render();
      break;
    }
    case "actor":
      actor(b.dataset.id);
      break;
    case "artwork":
      artworkPanel(studioItem(key));
      break;
    case "openArt":
      post("editNote", { id: key });
      break;
    case "variants":
      compareVersions(studioItem(key));
      break;
    case "chooseSeason":
      season = +key;
      episode = null;
      render();
      document
        .querySelector('.seasons [aria-pressed="true"]')
        ?.scrollIntoView({ block: "nearest", inline: "nearest" });
      break;
    case "pc":
      task("play", key, { player: prefs.player || "default" });
      break;
    case "trailer":
      task(op, key);
      break;
    case "checkFile":
      showPanel(
        "Stream diagnostics",
        '<p id="fileResult">Checking file access and byte ranges…</p><p>Checks this PC. Network speed and player compatibility can vary on the TV.</p>',
      );
      fileTicket = task("file", key);
      break;
    case "qr":
      showQR(key == null ? "" : personalPaths(state.config)[Number(key)]);
      break;
    case "networkOpen":
      showPanel("Network diagnostics", diagnostics());
      task("network");
      break;
    case "network":
      $("#netReport").textContent = "Checking the PC address and port…";
      task("network");
      break;
    case "toolsOpen":
      showPanel("Media tools", toolBox());
      break;
    case "install":
    case "repair":
    case "test":
    case "detect": {
      const run = () => {
        toolsPending = true;
        task(op);
        if ($("#mediaTools")) $("#mediaTools").outerHTML = toolBox();
      };
      if (op === "install" || op === "repair")
        ask(
          op === "install" ? "Install FFmpeg and FFprobe?" : "Reinstall the WinGet package?",
          "Windows Package Manager will download Gyan.FFmpeg for your account and check the package hash. Continuing accepts its source and package agreements. Existing tools beside Cineso take priority.",
          op === "install" ? "Install" : "Repair",
          run,
        );
      else run();
      break;
    }
    case "setupOpen":
      setupStep = 1;
      go("setup");
      break;
    case "walk":
      walk(key);
      break;
    case "wizardSave":
      advanceOnSave = false;
      saveDraft();
      break;
    default:
      return false;
  }
  return true;
}
document.addEventListener(
  "load",
  (e) => {
    const im = e.target;
    if (im.tagName !== "IMG" || !im.classList.contains("wall")) return;
    try {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 8;
      const ctx = canvas.getContext("2d");
      ctx.drawImage(im, 0, 0, 8, 8);
      const data = ctx.getImageData(0, 0, 8, 8).data;
      let best = -1,
        rgb = "";
      for (let i = 0; i < data.length; i += 4) {
        const c = [data[i], data[i + 1], data[i + 2]],
          score = Math.max(...c) - Math.min(...c);
        if (score > best) {
          best = score;
          rgb = c.join(" ");
        }
      }
      if (rgb) {
        im.closest(".bigscreen").style.setProperty("--tint", rgb);
        document.body.style.setProperty("--ambient", rgb);
      }
    } catch {
      /* A remote image can disallow pixel access. The neutral backdrop remains. */
    }
  },
  true,
);
