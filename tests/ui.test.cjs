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

test("activity groups open transfers and escapes all local text", () => {
  const s = {
    ip: "192.168.1.5",
    title: "Film <title>",
    file: "sample<script>.mkv",
    media: "HEVC & HDR",
    poster: "javascript:bad",
    bytes: 55555,
    size: 100000,
    transfers: 2,
    mbps: 18,
    duration: 3901,
    peak: 23,
    quality: "1080p",
    quiet: 0,
  };
  const { run } = desktop({
    sharing: true,
    awake: true,
    names: { [s.ip]: "TV <lounge>" },
    live: {
      sessions: [s, { ...s, ip: "192.168.1.6", transfers: 1 }],
      rates: [1, 36],
      mbps: 36,
      total: 111110,
    },
  });
  const view = run("activityPage()");
  assert.match(view, /2 streams/);
  assert.match(view, /3 open transfers/);
  assert.match(view, /36.0 Mbps/);
  assert.match(view, /1:05:01/);
  assert.match(view, /TV &lt;lounge&gt;/);
  assert.match(view, /Keeping PC awake/);
  assert.doesNotMatch(view, /<script>|javascript:bad|<title>|<lounge>/);
  assert.equal(run("sessionSpeed({transfers:0,quiet:30})"), "Last data 30s ago");
});

test("activity distinguishes idle sharing, disabled sharing and paused local history", () => {
  const { run } = desktop({
    sharing: true,
    config: { keep_history: false },
    progress: { valid: true },
  });
  assert.match(run("activityPage()"), /Ready for playback/);
  assert.match(run("state.sharing=false; activityPage()"), /Start sharing/);
  assert.match(run("activityTab='history'; activityPage()"), /History is paused/);
  assert.match(run("activityTab='devices'; activityPage()"), /No devices yet/);
  assert.match(run("updatePanel()"), /Install while idle/);
});

test("personal folders stay outside shared rows and render escaped titles by date", () => {
  const source = "D:/Private <video>";
  const v = { source, name: "2020-02-14.mp4", id: "cp_a", episodes: [] };
  const m = {
    id: v.id,
    meta: {
      name: "<video>",
      date: "2020-02-14",
      order: "2020",
      personal: "memories",
      favorite: true,
      type: "movie",
      poster: "art:" + "a".repeat(64),
    },
    versions: [v],
  };
  const { run } = desktop({
    movies: [],
    personal: [m],
    config: { folder: "D:/Movies", extra: [source], sources: { [source]: { kind: "memories" } } },
    progress: { ffmpeg: true },
  });
  assert.equal(run("personalPaths(state.config).length"), 1);
  assert.ok(run('onThisDay(clips()[0],"2026-02-14")'));
  assert.ok(!run('onThisDay(clips()[0],"2020-02-14")'));
  const body = run("memories()");
  assert.match(body, /&lt;video&gt;/);
  assert.match(body, /http:\/\/cineso\.localhost\/a{64}/);
  assert.doesNotMatch(body, /<video>/);
  assert.doesNotMatch(run("personalLinks()"), /personalCopy:/);
  assert.ok(!run("img('art:../movie')"));
  assert.match(run("memoryTab='favorite';memories()"), /momentOpen/);
  assert.doesNotMatch(run("memoryTab='reel';memories()"), /momentOpen/);
});
test("a new source requires a type and personal search starts switched off", () => {
  const { run } = desktop({
    config: { folder: "D:/test", extra: [], sources: { "D:/test": { kind: "" } } },
  });
  assert.match(run("roots(sources(draft),false)"), /Choose type/);
  const personal = run('draft.sources["D:/test"].kind="films"; roots(sources(draft),false)');
  assert.match(personal, /Only on this PC/);
  assert.doesNotMatch(personal, / checked/);
  assert.doesNotMatch(personal, /Main add-on link/);
});

test("dragging and arrow controls move a single row without wrapping", () => {
  const rows = ["Movies", "Friday", "TV"];
  const { run } = desktop({ config: { rows } });
  run("moveShelf(draft.rows,0,2)");
  assert.deepEqual(rows, ["Friday", "TV", "Movies"]);
  run("moveShelf(draft.rows,1,0);moveShelf(draft.rows,0,-1);moveShelf(draft.rows,2,3)");
  assert.deepEqual(rows, ["TV", "Friday", "Movies"]);
});

test("collection choices respect the folder and saved order, including private shelves", () => {
  const item = (id, catalogId, source) => ({
    id,
    catalogId,
    meta: { type: "movie" },
    versions: [{ source }],
  });
  const rows = [
    { id: "cinema", kind: "movie", enabled: true, source: "", collection: { mode: "picks" } },
    {
      id: "album",
      kind: "movie",
      enabled: true,
      source: "home",
      collection: { mode: "smart", personal: true },
    },
  ];
  const { run } = desktop({
    config: { rows },
    movies: [
      item("first", "tt1", "disk"),
      item("alias", "tt1", "share"),
      item("second", "tt2", "disk"),
    ],
    personal: [item("local", "local", "home"), item("other", "other", "private")],
    rowMembers: {
      cinema: ["second", "missing", "local", "first"],
      album: ["other", "local", "first"],
    },
  });
  assert.equal(run("availableTitles(draft.rows[0]).map(x=>x.id).join()"), "first,second");
  assert.equal(run("availableTitles({...draft.rows[0],source:'share'})[0].id"), "alias");
  assert.equal(run("availableTitles({...draft.rows[1],source:''}).length"), 0);
  assert.equal(run("rows().map(r=>r.id).join()"), "cinema");
  assert.equal(run("rows()[0].titles.map(x=>x.id).join()"), "second,first");
  assert.equal(run("rowTitles(draft.rows[1]).map(x=>x.id).join()"), "local");
});

test("quick starts use strict runtime, HDR, audio and episode conditions", () => {
  const { run } = desktop();
  assert.equal(
    run(
      '["minutes","quality","range","audio","episodes"].map(makeCondition).map(r=>r.op+"="+r.value).join()',
    ),
    "under=90,min=2160,eq=HDR,eq=Atmos,eq=complete",
  );
  assert.doesNotMatch(run('choiceOptions([["a","<Film>"]],"a")'), /<Film>/);
});

test("Home respects shelf choices and keeps personal anniversaries opt-in", () => {
  const { run } = desktop({ movies: [], personal: [] });
  assert.equal(run("enabledShelf('today')"), false);
  assert.equal(
    run("prefs.order=['tonight','added','tonight','bad'];homeOrder().slice(0,2).join()"),
    "tonight,added",
  );
  assert.equal(run("homeOrder().length"), 7);
  assert.equal(run("prefs.hidden=['added'];enabledShelf('added')"), false);
});
test("home history resolves stable IDs and recommends related local titles", () => {
  const movie = (id, name, genre) => ({
    id,
    meta: { name, genres: [genre] },
    versions: [{ added: 5 }],
  });
  const movies = [
    movie("a", "Year One", "Drama"),
    movie("b", "Second", "Drama"),
    movie("c", "Third", "Action"),
  ];
  const { run } = desktop({
    movies,
    history: [
      { title_id: "private", title: "Second" },
      { title_id: "a", title: "Old name" },
      { title: "Year One" },
    ],
  });
  assert.equal(run("recentMovies().map(x=>x.id).join()"), "a");
  assert.equal(run("similar(state.movies,recentMovies()[0]).map(x=>x.id).join()"), "b");
});
test("a provider lookup has its own display without a playing session", () => {
  const { run } = desktop({
    sharing: true,
    live: {
      peers: { tv: { stage: "Checking streams", rates: [0], peak: 0 } },
      sessions: [],
      devices: { tv: 3 },
      rates: [0],
      mbps: 0,
      total: 0,
    },
  });
  const body = run("nowPlaying(currentLive())");
  assert.match(body, /Checking streams/);
  assert.match(body, /provider/);
  assert.doesNotMatch(body, /Now playing/);
});
test("season rail escapes future titles and labels known gaps", () => {
  const { run } = desktop();
  const body = run(
    'seasonRail({meta:{videos:[{season:1,episode:1}]},gaps:["S01E02"],schedule:[{season:1,episode:3,released:"2099-05-01",title:"<future>"}]},[1])',
  );
  assert.match(body, /S01E02/);
  assert.match(body, /1 missing/);
  assert.match(body, /&lt;future&gt;/);
});

test("bundled scripts preserve the WebView2 IPC namespace", () => {
  const bridge = { webview: { postMessage() {} } };
  const context = vm.createContext({
    chrome: bridge,
    document: { addEventListener() {} },
    ipc: { postMessage() {} },
  });
  vm.runInContext("window=globalThis", context);
  vm.runInContext(scripts, context);
  assert.equal(context.chrome, bridge);
});
