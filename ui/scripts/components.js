"use strict";
const $ = (s) => document.querySelector(s);
const esc = (x) =>
  String(x ?? "").replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
const paths = {
  home: "M3 10 12 3l9 7v11h-6v-7H9v7H3z",
  activity: "M2 12h5l3-9 4 18 3-9h5",
  memories: "M3 5h18v14H3zM3 16l6-6 5 5 3-3 4 4M16 8h.2",
  health: "M12 3l8 3v6c0 4-3 7-8 10-5-3-8-6-8-10V6zM9 12l2 2 4-5",
  organize: "M3 6h6l2 2h10v12H3zM5 3h6l2 2h6",
  stats: "M4 20V9m8 11V3m8 17V12",
  picture: "M3 4h18v16H3zM3 17l6-7 5 5 3-3 4 4M16 8h.1",
  menu: "M3 4h18v16H3zM9 4v16",
  shuffle: "M3 6h3c5 0 6 12 12 12h3m-3-3 3 3-3 3M3 18h3c2 0 3-2 4-3m4-6c1-2 2-3 4-3h3m-3-3 3 3-3 3",
  command: "M9 9V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z",
  expand: "M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5",
  qr: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h3v3h4v4h-3m-4-1v1m7-7v.2",

  screen: "M4 4h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2M8 21h8M12 18v3",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l4 2",
  back: "M15 6l-6 6 6 6",
  up: "M6 15l6-6 6 6",
  down: "M6 9l6 6 6-6",
  plus: "M12 4v16M4 12h16",
  library: "M3 4v16M8 4v16M13 6l5-1.5L22 19l-5 1.5z",
  connect:
    "M8 18H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-3M8 21l4-6 4 6z",
  settings:
    "M9.5 4l1-2h3l1 2 2.5 1.5 2.3-.1 1.6 2.8-1.4 2v3.6l1.4 2-1.6 2.8-2.3-.1-2.5 1.5-1 2h-3l-1-2L7 18.5l-2.3.1-1.6-2.8 1.4-2v-3.6l-1.4-2 1.6-2.8 2.3.1z M15.2 12a3.2 3.2 0 1 1-6.4 0 3.2 3.2 0 1 1 6.4 0",
  play: "M6 4l14 8-14 8z",
  stop: "M5 5h14v14H5z",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6",
  refresh: "M20 10a8 8 0 0 0-14-3L3 10m0-6v6h6m-5 4a8 8 0 0 0 14 3l3-3m0 6v-6h-6",
  folder: "M3 7V5a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 9h18",
  reveal: "M12 6h-1L9 4H4a1 1 0 0 0-1 1v13a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-6M16 3h5v5m0-5-9 9",
  star: "M12 2.4l3 6.2 6.9 1-5 4.9 1.2 6.9L12 18l-6.1 3.4L7.1 14.5 2 9.6l7-1z",
  film: "M3 4h18v16H3zM7 4v16M17 4v16M3 9h4m-4 6h4m10-6h4m-4 6h4M7 12h10",
  copy: "M8 8h12v13H8zM4 16H3V3h12v1",
  close: "M6 6l12 12M6 18 18 6",
  check: "M4 12l5 5L20 6",
  lock: "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 4v3",
  bolt: "M14 2 4 14h7l-1 8 10-12h-7z",
  wifi: "M2 8a15 15 0 0 1 20 0M5 12a10 10 0 0 1 14 0m-11 4a6 6 0 0 1 8 0m-4 4h.1",
  chevron: "M9 6l6 6-6 6",
  alert: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6m0 3v.2",
};
function icon(name, size = 18, fill = false) {
  return (
    '<svg aria-hidden="true" width="' +
    size +
    '" height="' +
    size +
    '" viewBox="0 0 24 24" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.75" fill="' +
    (fill ? "currentColor" : "none") +
    '"><path d="' +
    paths[name] +
    '"/></svg>'
  );
}
function btn(action, label, ico, cls = "", disabled = false) {
  return (
    '<button data-do="' +
    action +
    '" class="' +
    cls +
    '" ' +
    (disabled ? "disabled" : "") +
    ">" +
    (ico ? icon(ico, 16, ["play", "stop"].includes(ico)) : "") +
    esc(label) +
    "</button>"
  );
}
function ib(action, ico, title, cls = "quiet") {
  return (
    '<button class="icon ' +
    cls +
    '" data-do="' +
    action +
    '" aria-label="' +
    esc(title) +
    '" title="' +
    esc(title) +
    '">' +
    icon(ico) +
    "</button>"
  );
}

const fmt = (n, precision = 1) =>
  n >= 1e9
    ? (n / 1e9).toFixed(precision) + " GB"
    : n >= 1e6
      ? (n / 1e6).toFixed(1) + " MB"
      : Math.ceil(n / 1024) + " KB";
const count = (n, s) => n + " " + s + (n === 1 ? "" : "s");
function toast(msg) {
  $("#toast").textContent = msg;
  clearTimeout(timer);
  timer = setTimeout(() => ($("#toast").textContent = ""), 2500);
}
function ask(title, body, label, fn, movie = null) {
  $("#deviceName").hidden = true;
  $("#manual").hidden = !movie;
  $("#manual").value = movie?.ids?.find((x) => x.startsWith("tt")) || movie?.ids?.[0] || "";
  $("[data-do=automatic]").hidden = !movie?.manual;
  $("#manual").dataset.local = movie?.id || "";
  $("#question").textContent = title;
  $("#explain").textContent = body;
  $("#confirm").textContent = label;
  confirmFn = fn;
  $("dialog").showModal();
  if (movie) $("#manual").select();
}
function head(title, sub, tools = "") {
  return "<div><h1>" + title + "</h1><p>" + esc(sub) + "</p></div>" + tools;
}
function img(url, cls = "") {
  if (typeof url !== "string") return "";
  if (/^art:[0-9a-f]{64}$/.test(url)) url = "http://cineso.localhost/" + url.slice(4);
  else if (!url.startsWith("https://image.tmdb.org/t/p/")) return "";
  return (
    "<img " +
    (cls === "wall" && url.startsWith("http://cineso.localhost/")
      ? 'crossorigin="anonymous" '
      : "") +
    (cls === "cover" ? 'loading="lazy" ' : "") +
    'alt="" referrerpolicy="no-referrer" class="' +
    cls +
    '" src="' +
    esc(url) +
    '">'
  );
}
function poster(m) {
  return '<div class="poster">' + icon("film", 38) + img(m.poster, "cover") + "</div>";
}
function empty(ico, title, desc, action = "") {
  return (
    '<div class="empty">' +
    icon(ico, 42) +
    "<h2>" +
    title +
    "</h2><p>" +
    esc(desc) +
    "</p>" +
    action +
    "</div>"
  );
}
