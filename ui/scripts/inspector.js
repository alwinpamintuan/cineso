const joinInfo = (values) => values.filter(Boolean).join("  /  ");
function trackLine(t) {
  return joinInfo([
    t.language,
    t.codec,
    t.layout,
    t.label,
    t.default && "Default",
    t.forced && "Forced",
  ]);
}
function fileInfo(v) {
  const m = v.media;
  const groups = [];
  function add(name, items) {
    if (items.length)
      groups.push(`<dt>${name}</dt><dd>${items.map((x) => `<div>${esc(x)}</div>`).join("")}</dd>`);
  }
  if (m) {
    const mins = Math.floor(m.duration / 60);
    add("Video", [
      joinInfo([
        m.width + "×" + m.height,
        m.codec,
        m.profile,
        m.bits && m.bits + "-bit",
        m.range,
        m.fps && +m.fps.toFixed(3) + " fps",
      ]),
    ]);
    add("File", [
      joinInfo([
        v.ext.toUpperCase(),
        m.mbps && +m.mbps.toFixed(2) + " Mbps overall",
        mins
          ? Math.floor(mins / 60) + "h " + (mins % 60) + "m"
          : m.duration && Math.round(m.duration) + "s",
        fmt(v.size, 2),
      ]),
    ]);
    add("Audio", m.audio.map(trackLine));
    add("Embedded", m.embedded.map(trackLine));
  } else
    add("Inspection", [
      v.failed
        ? "FFprobe couldn’t read this file."
        : state.progress.probe
          ? "Waiting for inspection…"
          : "Install FFprobe to inspect this file.",
    ]);
  add(
    "External",
    v.subtitles.map((s) => s.label),
  );
  add("Filename", [v.name]);
  add("Folder", [v.source]);
  return `<dl class="inspector">${groups.join("")}</dl>`;
}
function fileList(files, heading) {
  const title = heading
    ? `<div class="heading"><h2>Local streams</h2><small>${count(files.length, "file")} / ${fmt(files.reduce((n, f) => n + f.size, 0))}</small></div>`
    : "";
  return (
    title +
    `<div class="files">${files
      .map((v) => {
        const m = v.media,
          audio = m?.audio.find((a) => a.default) || m?.audio[0];
        const label =
          joinInfo([
            v.edition,
            m?.range,
            audio && [audio.codec, audio.layout].filter(Boolean).join(" "),
          ]) || v.name;
        const info = joinInfo([
          v.ext.toUpperCase(),
          m ? m.codec : v.quality ? "Resolution from filename" : "Unverified",
          m?.mbps && m.mbps.toFixed(1) + " Mbps",
          label !== v.name && v.name,
        ]);
        return `<section class="version"><div class="fileBlock"><details id="media-${v.id}">
    <summary class="line" title="Inspect media and tracks">
      <span class="quality ${v.rank >= 2160 ? "high" : ""}">${esc(v.quality || v.ext.toUpperCase())}</span>
      <div class="spec"><h3 title="${esc(v.name)}">${esc(label)}</h3><small>${esc(info)}</small></div>
      <span class="size">${fmt(v.size, 2)}</span>${icon("down", 16)}
    </summary>${fileInfo(v)}</details>${ib("reveal:" + v.id, "reveal", "Show in File Explorer")}</div>${fileTools(v)}</section>`;
      })
      .join("")}</div>`
  );
}
