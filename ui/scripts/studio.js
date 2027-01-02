let editing, captureTimer;
const studioItem = (id) => memoryItem(id) || state.movies.find((m) => m.id === id);
function openStudio(m, view, note = {}) {
  editing = { id: m.id, view, note, ms: 0 };
  const d = $("#studio");
  const title = view === "match" ? "Match Studio" : "Edit details";
  d.innerHTML = `<div class="studioTop"><div><h2 id="studioTitle">${title}</h2><small>${esc(m.meta.name)}</small></div>${ib("closeStudio", "close", "Close editor")}</div>
    <div class="studioBody">${view === "match" ? matchBody(m) : editorBody(m, note)}</div>
    <div class="studioEnd"><p id="studioMessage" role="status"></p>${view === "match" ? `${m.manual ? btn("autoMatch", "Use automatic", null, "quiet") : ""}${btn("lockMatch", "Lock match", "lock", "primary")}` : btn("commitNote", "Save details", "check", "primary")}</div>`;
  if (!d.open) d.showModal();
  if (view === "match") $("#matchQuery").select();
}
function matchBody(m) {
  return `<section class="matchTop">${poster(m.meta)}
    <div><h3>${m.manual ? "Locked match" : m.ids?.length ? "Automatic match" : "Unmatched"}</h3>
      <p>${esc(m.versions[0].name)}</p>
      <label>IMDb or TMDB ID<input id="matchID" value="${esc(m.ids?.find((id) => id.startsWith("tt")) || m.ids?.[0])}" placeholder="tt0133093 or tmdb:603" maxlength="24"></label>
    </div></section>
    <label>Find a ${m.meta.type === "series" ? "TV show" : "movie"}</label>
    <div class="flex"><input type="search" aria-label="Find title" id="matchQuery" value="${esc(m.meta.name)}" maxlength="180">${btn("findMatch", "Search", "search")}</div>
    <div id="results"><p>Search the catalog to compare titles, years and posters. A locked choice survives rescans.</p></div>`;
}
function editorBody(x, n) {
  const m = x.meta,
    duration = x.versions[0].media?.duration || 0;
  const field = (k, label, placeholder, limit = 180, type = "text") =>
    `<label>${label}<input type="${type}" autocomplete="off" maxlength="${limit}" data-note="${k}" placeholder="${esc(placeholder)}" value="${esc(n[k])}"></label>`;
  return `<div class="studioColumns"><section class="editFields">
    ${field("title", "Title", m.name)}
    ${m.personal ? (!m.album ? `<div class="pair">${field("date", "Recorded / " + (m.date || ""), m.date, 10, "date")}${field("location", "Location", "Optional")}</div>${field("group", "Album", m.group || "Add to an album")}` : "") : `<div class="pair">${field("year", "Year", m.releaseInfo, 4)}${field("group", "Franchise", "Optional")}</div>`}
    <label>Description<textarea data-note="description" maxlength="5000" rows="4" placeholder="${esc(m.description || "Add a short description")}">${esc(n.description)}</textarea></label>
    ${m.personal ? `<label class="checkOpt"><input type="checkbox" data-note="favorite" ${n.favorite ? "checked" : ""}>Favorite</label>` : ""}
    <p>Empty fields use the original details. Edits stay on this PC.</p>
    <div class="flex">${btn("importNote", "Import JSON", null, "quiet")}${btn("exportNote", "Export JSON", null, "quiet")}</div></section>
    <section class="coverStudio"><h3>Cover Studio</h3>
      <div class="stillFrame" id="framePreview">${icon("film", 35)}${img(n.cover || m.poster || m.background, "cover")}</div>
      ${
        state.progress.ffmpeg
          ? `<label class="frameLabel">${m.album ? "First clip" : "Choose a frame"}<output id="frameAt">0.0 s</output></label>
      <div class="flex"><input id="scrub" aria-label="Frame time in seconds" type="${duration ? "range" : "number"}" step="0.1" min="0" max="${Math.max(0.1, duration ? duration - 0.1 : 604800)}" value="0">${btn("capture", "Preview", "film", "quiet")}</div>
      <div class="flex">${btn("useCover", "Use as cover", null, "", true)}${btn("useBackdrop", "Use as backdrop", null, "", true)}</div>`
          : "<p>Install FFmpeg to choose a frame.</p>"
      }
      <div class="flex">${btn("coverFile", "Choose cover", "folder", "quiet")}${btn("backFile", "Backdrop", "folder", "quiet")}</div>
      ${m.personal ? "" : btn("logoFile", "Choose title logo", "picture", "quiet")}
      ${btn("resetArt", "Use automatic artwork", "refresh", "quiet")}
    </section></div>`;
}
function messageStudio(text) {
  if ($("#studio").open) $("#studioMessage").textContent = text;
  else toast(text);
}
function readNote() {
  const n = { ...editing.note };
  for (const t of document.querySelectorAll("[data-note]")) {
    const value = t.type === "checkbox" ? t.checked : t.value.trim();
    if (value !== "" || t.dataset.note in n) n[t.dataset.note] = value;
  }
  return n;
}
function studioReply(msg) {
  if (!msg) return;
  if (msg.failure) return messageStudio(msg.failure);
  if (msg.notice) messageStudio(msg.notice);
  if (msg.note) {
    const m = studioItem(msg.id);
    if (m) openStudio(m, "note", msg.note);
    return;
  }
  if (!editing || msg.id !== editing.id || !$("#studio").open) return;
  const m = studioItem(editing.id);
  if (msg.saved) {
    $("#studio").close();
    toast(msg.notice);
    return;
  }
  if (msg.imported && m) {
    openStudio(m, "note", msg.imported);
    messageStudio("Review the imported details before saving.");
    return;
  }
  if (msg.choices && $("#results") && $("#matchQuery").value.trim() === msg.query) {
    $("#results").innerHTML = msg.choices
      .map(
        (x) =>
          `<button class="candidate" data-do="candidate" data-id="${esc(x.id)}" aria-pressed="false">${poster(x)}<b>${esc(x.name)}</b><small>${esc(x.year || "Year unknown")}</small></button>`,
      )
      .join("");
    messageStudio(
      msg.choices.length
        ? "Choose a poster to set the ID."
        : "No results. Try another title or enter the ID.",
    );
  }
  if (msg.image && $("#framePreview")) {
    if (msg.capture && msg.ms !== editing.ms) return;
    if (!msg.capture) editing.note[msg.field] = msg.image;
    editing.preview = msg.image;
    $("#framePreview").innerHTML = img(msg.image, "cover");
    for (const button of document.querySelectorAll('[data-do="useCover"],[data-do="useBackdrop"]'))
      button.disabled = false;
    messageStudio(
      msg.capture ? "Frame ready. Choose how to use it." : "Artwork selected. Save to apply.",
    );
  }
}
function requestFrame() {
  if (!$("#studio").open || !$("#scrub")) return;
  editing.ms = Math.max(0, Math.round(Number($("#scrub").value) * 1000));
  post("frame", { id: editing.id, ms: editing.ms });
  messageStudio("Reading frame…");
}
document.addEventListener("input", (e) => {
  if (e.target.id !== "scrub") return;
  editing.ms = Math.round(Number(e.target.value) * 1000);
  $("#frameAt").textContent = Number(e.target.value).toFixed(1) + " s";
  clearTimeout(captureTimer);
  captureTimer = setTimeout(requestFrame, 360);
});
function studioAction(a, b) {
  if (a.startsWith("note:")) {
    post("editNote", { id: a.slice(5) });
    return true;
  }
  if (a === "match") {
    openStudio(studioItem(b.dataset.id), "match");
    return true;
  }
  if (!$("#studio").open) return false;
  const id = editing.id;
  switch (a) {
    case "closeStudio":
      clearTimeout(captureTimer);
      $("#studio").close();
      break;
    case "commitNote":
      post("saveNote", { id, note: readNote() });
      break;
    case "importNote":
      post(a, { id });
      break;
    case "exportNote": {
      const n = readNote(),
        m = studioItem(id).meta;
      n.title ||= m.name;
      n.group ||= m.group || "";
      n.date ||= m.date || "";
      n.description ||= m.description || "";
      if (!n.cover && m.poster?.startsWith("art:")) n.cover = m.poster;
      post(a, { id, note: n });
      break;
    }
    case "capture":
      clearTimeout(captureTimer);
      requestFrame();
      break;
    case "useCover":
    case "useBackdrop":
      editing.note[a === "useCover" ? "cover" : "background"] = editing.preview;
      messageStudio(
        a === "useCover" ? "Cover selected. Save to apply." : "Backdrop selected. Save to apply.",
      );
      break;
    case "resetArt":
      editing.note.cover = editing.note.background = editing.note.logo = "";
      messageStudio("Save to restore automatic artwork.");
      break;
    case "logoFile":
    case "coverFile":
    case "backFile":
      post("cover", {
        id,
        field: a === "logoFile" ? "logo" : a === "backFile" ? "background" : "cover",
      });
      break;
    case "findMatch":
      if (!$("#matchQuery").value.trim()) {
        messageStudio("Enter a name to search.");
        break;
      }
      messageStudio("Searching…");
      post("choices", { id, name: $("#matchQuery").value.trim() });
      break;
    case "candidate":
      for (const el of document.querySelectorAll(".candidate"))
        el.setAttribute("aria-pressed", String(el === b));
      $("#matchID").value = b.dataset.id;
      messageStudio("Ready to lock " + b.dataset.id);
      break;
    case "lockMatch":
    case "autoMatch": {
      const target = a === "autoMatch" ? "" : $("#matchID").value.trim();
      if (a === "lockMatch" && !target) {
        messageStudio("Choose a poster or enter an ID.");
        break;
      }
      post("match", { local: id, id: target });
      $("#studio").close();
      toast("Updating match…");
      break;
    }
    default:
      return false;
  }
  return true;
}
