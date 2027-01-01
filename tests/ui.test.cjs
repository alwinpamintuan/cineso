const assert = require("node:assert/strict");
const { readdirSync, readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const vm = require("node:vm");

const root = join(__dirname, "..", "ui");
const read = (file) => readFileSync(join(root, file), "utf8");
const assets = read("bundle.txt").trim().split(/\s+/);
const scripts = assets
  .filter((file) => file.endsWith(".js"))
  .map(read)
  .join("\n");

function desktop(data = {}) {
  const messages = [];
  const window = { ipc: { postMessage: (s) => messages.push(JSON.parse(s)) } };
  const context = vm.createContext({
    document: { addEventListener() {} },
    window,
    fixture: { config: {}, progress: {}, ...data },
  });
  const run = (source) => vm.runInContext(source, context);
  run(scripts);
  run("state = fixture; draft = { ...state.config }");
  return { run, window, messages };
}

test("the embedded UI includes every script and stylesheet once", () => {
  const files = ["scripts", "styles"].flatMap((dir) =>
    readdirSync(join(root, dir))
      .filter((file) => /\.(js|css)$/.test(file))
      .map((file) => dir + "/" + file),
  );
  assert.deepEqual([...assets].sort(), files.sort());
  const template = read("index.html");
  for (const marker of ["/*STYLE*/", "<!--MARK-->", "/*APP*/"]) {
    assert.equal(template.split(marker).length, 2);
  }
});

test("the UI starts with a single request for the desktop state", () => {
  const { window, messages } = desktop();
  assert.equal(typeof window.receive, "function");
  assert.deepEqual(messages, [{ action: "ready" }]);
});

test("a smart row ranks only matching files and keeps all versions of a title", () => {
  const version = (source, rank) => ({ source, rank, rules: ["hdr4k"] });
  const movies = [
    { meta: { name: "A", type: "movie" }, versions: [version("NAS", 1), version("PC", 3)] },
    { meta: { name: "B", type: "movie" }, versions: [version("NAS", 2)] },
    { meta: { name: "C", type: "series" }, versions: [version("NAS", 4)] },
    { meta: { name: "D", type: "movie" }, versions: [{ source: "NAS", rank: 5, rules: [] }] },
  ];
  const { run } = desktop({ movies });
  const row = run('rowTitles({kind: "movie", source: "NAS", rule: "hdr4k", sort: "quality"})');
  assert.deepEqual(
    Array.from(row, (m) => m.meta.name),
    ["B", "A"],
  );
  assert.equal(row[1].versions.length, 2);
});

test("expanding an episode lists both local versions and escapes filenames", () => {
  const file = (id, quality, season) => ({
    id,
    quality,
    episodes: [[season, 1]],
    name: "<private>.mkv",
    size: 1024,
    ext: "mkv",
    subtitles: [],
  });
  const show = {
    meta: { videos: [1, 2].map((season) => ({ season, episode: 1, title: "First" })) },
    versions: [file("a", "1080p", 1), file("b", "2160p", 1), file("c", "720p", 2)],
  };
  const { run } = desktop({ show });
  const html = run("episode = 1; episodeView(state.show)");
  assert.match(html, /2 streams/);
  assert.match(html, /1080p/);
  assert.match(html, /2160p/);
  assert.match(html, /&lt;private&gt;/);
  assert.doesNotMatch(html, /720p|<private>/);
});

test("the restart action stays hidden while sharing", () => {
  const { run } = desktop({ sharing: true, update: { ready: "1.2.3" } });
  assert.doesNotMatch(run("updatePanel()"), /restartUpdate/);
  assert.match(run("state.sharing = false; updatePanel()"), /restartUpdate/);
});
