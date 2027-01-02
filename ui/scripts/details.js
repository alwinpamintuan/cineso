function creditList(x) {
  const m = x.meta,
    cast = m.app_extras?.cast;
  const roles =
    Array.isArray(cast) && cast.length
      ? cast.filter((c) => c?.name)
      : words(m.cast).map((name) => ({ name }));
  const director = words(m.director).join(", ");
  return `<div class="credits">${director ? `<p>Directed by <b>${esc(director)}</b></p>` : ""}${
    roles.length
      ? `<h2>Cast</h2><div class="faces">${roles
          .slice(0, 28)
          .map(
            (c) =>
              `<button data-do="actor" data-id="${esc(c.name)}"><span>${esc(c.name[0])}${img(c.photo, "cover")}</span><b>${esc(c.name)}</b><small>${esc(c.character)}</small></button>`,
          )
          .join("")}</div>`
      : ""
  }</div>`;
}
function actor(name) {
  const films = state.movies.filter(
    (m) =>
      words(m.meta.cast).includes(name) || m.meta.app_extras?.cast?.some?.((p) => p.name === name),
  );
  showPanel(name, `<p>In your library</p>${cards(films, true)}`);
}
function artworkPanel(x) {
  const images = [
    ["Poster", x.meta.poster],
    ["Backdrop", x.meta.background],
    ["Logo", x.meta.logo],
  ];
  for (const v of x.meta.videos || [])
    if (v.seasonPoster && !images.some(([, p]) => p === v.seasonPoster))
      images.push(["Season " + v.season, v.seasonPoster]);
  for (const v of (x.meta.videos || []).filter((v) => v.thumbnail).slice(0, 15))
    images.push([v.title, v.thumbnail]);
  showPanel(
    "Artwork Studio",
    `<div class="artIntro"><p>Choose local artwork in the editor, or restore the automatic images.</p>${btn("openArt:" + x.id, "Edit artwork", "settings", "primary")}</div><div class="artGrid">${images
      .filter(([, src]) => src)
      .map(
        ([name, src]) =>
          `<figure>${img(src, "cover")}<figcaption>${esc(name)}</figcaption></figure>`,
      )
      .join("")}</div>`,
  );
}
function detailActions(x) {
  const source = x.meta.trailers?.find?.(
    (t) => t.type === "Trailer" && /^[\w-]{11}$/.test(t.source),
  )?.source;
  return `<div class="detailActions">${source && state.config.online ? btn("trailer:" + source, "Trailer", "play", "glass") : ""}${btn("artwork:" + x.id, "Artwork Studio", "picture", "glass")}${x.meta.type === "movie" && x.versions.length > 1 ? btn("variants:" + x.id, "Compare versions", "library", "glass") : ""}</div>`;
}
function compareVersions(x) {
  const rows = [
    ["Edition", (v) => v.edition || v.name],
    ["Quality", (v) => joinInfo([v.quality, v.media?.range])],
    [
      "Video",
      (v) =>
        v.media &&
        joinInfo([
          v.media.codec,
          v.media.bits && v.media.bits + " bit",
          v.media.fps && +v.media.fps.toFixed(2) + " fps",
        ]),
    ],
    ["Bitrate", (v) => v.media?.mbps && v.media.mbps.toFixed(1) + " Mbps"],
    ["Audio", (v) => v.media?.audio.map(trackLine).join(", ")],
    [
      "Subtitles",
      (v) =>
        [...(v.media?.embedded || []), ...v.subtitles]
          .map((s) => s.language || s.lang || s.label)
          .join(", "),
    ],
    ["Size", (v) => fmt(v.size, 2)],
  ];
  showPanel(
    "Compare versions",
    `<div class="compareWrap"><table>${rows.map(([label, fn]) => `<tr><th>${label}</th>${x.versions.map((v) => `<td>${esc(fn(v) || "—")}</td>`).join("")}</tr>`).join("")}<tr><th>Local player</th>${x.versions.map((v) => `<td>${btn("pc:" + v.id, "Play", "play")}</td>`).join("")}</tr></table></div>`,
  );
}
function seasonRail(x, seasons) {
  const eps = x.meta.videos,
    now = calendar();
  const gaps = x.gaps || [];
  const upcoming = (x.schedule || [])
    .filter(
      (v) =>
        v.released?.slice?.(0, 10) > now &&
        !eps.some((e) => e.season === v.season && e.episode === v.episode),
    )
    .sort((a, b) => a.released.localeCompare(b.released))
    .slice(0, 5);
  return `<div class="seasons">${seasons
    .map((n) => {
      const seasonEpisodes = eps.filter((v) => v.season === n);
      const missing = gaps.filter((g) => g.startsWith("S" + pad(n) + "E")).length;
      return `<button data-do="chooseSeason:${n}" aria-pressed="${n === season}">${img(seasonEpisodes.find((v) => v.seasonPoster)?.seasonPoster || x.meta.poster, "cover")}<span>${n ? "Season " + n : "Specials"}<small>${count(seasonEpisodes.length, "episode")}${n ? (missing ? " / " + missing + " missing" : " / No known gaps") : ""}</small></span></button>`;
    })
    .join("")}</div>
 ${gaps.length ? `<p class="gaps">Missing episodes / ${esc(gaps.join(", "))}</p>` : ""}
 ${upcoming.length ? `<details class="upcoming"><summary>Upcoming / ${esc(upcoming[0].released.slice(0, 10))}</summary>${upcoming.map((v) => `<p>${esc(joinInfo(["S" + pad(v.season) + "E" + pad(v.episode), v.title, v.released.slice(0, 10)]))}</p>`).join("")}</details>` : ""}`;
}
function fileTools(v) {
  const m = v.media;
  return `<div class="fileTools"><span>${esc(joinInfo([m?.bits && m.bits + " bit", m?.fps && +m.fps.toFixed(2) + " fps", m?.audio?.[0]?.language, count((m?.embedded.length || 0) + v.subtitles.length, "subtitle")]))}</span>${btn("checkFile:" + v.id, "Test stream", "wifi", "quiet")}${btn("pc:" + v.id, "Play on PC", "play", "quiet")}</div>`;
}
function livePeers(live, inline = false) {
  const peers = Object.entries(live.peers || {});
  if (!peers.length) return "";
  return `<div id="livePeers">${peers
    .map(([ip, p]) => {
      const streams = live.sessions.filter((s) => s.ip === ip);
      const rates = p.rates || [],
        peak = Math.max(...rates, 0.1),
        current = rates.at(-1) || 0;
      const chart = rates
        .map((n, i) => `M${60 - rates.length + i} 24v-${Math.max(0.3, (n / peak) * 24)}`)
        .join("");
      return `<div class="peerPulse"><div><b>${esc(friendlyName(ip))}</b><p>${esc(p.stage)} / ${esc(lastSeen(live.devices[ip]))}</p></div>${!inline || streams.length ? `<svg viewBox="0 0 60 24" preserveAspectRatio="none" aria-label="Last minute"><path d="${chart}" stroke="var(--ok)" stroke-width=".75"/></svg><div><b>${esc(rate(current))}</b><p>Peak ${esc(rate(p.peak))}</p></div>` : ""}${p.stage === "Checking streams" && !streams.length ? "<small>Nuvio requested stream options. If video is playing elsewhere, check which provider was selected.</small>" : ""}</div>`;
    })
    .join("")}</div>`;
}
function updatePeers() {
  const live = currentLive();
  contactUpdate();
  const target = $("#peerPanel");
  if (target) target.innerHTML = livePeers(live, activityTab === "live");
}
