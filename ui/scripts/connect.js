function status() {
  return (
    '<div class="status"><i class="dot"></i>' +
    (state.sharing ? "Sharing" : "Not sharing") +
    "</div>"
  );
}
function connect() {
  const c = state.config,
    local = c.ip === "127.0.0.1";
  return (
    '<div class="panel connect ' +
    (state.sharing ? "on" : "") +
    '"><div>' +
    status() +
    "<h2>" +
    esc(c.ip) +
    ":" +
    c.port +
    "</h2></div>" +
    btn("qr", "QR code", "qr", "", !state.sharing) +
    btn("copy", "Copy add-on link", "copy", "primary", !state.sharing) +
    "</div>" +
    personalLinks() +
    diagnostics() +
    (local
      ? '<div class="notice">' +
        icon("alert") +
        "This address only works on this PC. Select a home network address in Settings to connect a TV.</div>"
      : "") +
    '<h2 class="group">Connect to Nuvio</h2><div class="panel">' +
    [
      [
        "Start sharing on this PC",
        "Keep the PC awake and connect both devices to the same trusted network.",
      ],
      [
        "Add Cineso by URL",
        "Copy the private link above. In Nuvio’s add-on manager, install an add-on by URL and paste the link.",
      ],
      [
        "Choose a local stream",
        "Open a movie or choose a specific episode in Nuvio search. Select a Cineso stream.",
      ],
    ]
      .map(
        ([a, b], i) =>
          '<div class="simple"><span class="step">' +
          (i + 1) +
          "</span><div><h3>" +
          a +
          "</h3><p>" +
          b +
          "</p></div></div>",
      )
      .join("") +
    "</div>" +
    '<div class="simple">' +
    icon("lock", 20) +
    "<div><h3>Keep your link private</h3><p>Anyone on this network with the link can play these files over unencrypted HTTP. Never forward this port to the internet.</p></div>" +
    btn("rotate", "Reset link", null, "", state.sharing) +
    "</div>" +
    '<p class="footnote">To keep your existing link, stop sharing in the older app first. Refresh the add-on in Nuvio after changing rows.</p>'
  );
}
