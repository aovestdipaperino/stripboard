// Shared helpers for the board and the task dashboard.

/** Strip colours an agent's number field is printed in: [paper, ink]. */
const STRIP_TINTS = [
  ["#9dbff0", "#153d73"], // blue
  ["#f0a6b8", "#6e1f36"], // pink
  ["#9fd8ae", "#1b5230"], // green
  ["#c3b1ea", "#3f2a73"], // lilac
  ["#8fd3cf", "#164f4b"], // teal
  ["#c9d18a", "#454c12"], // olive
];

/** Sets the strip colour of `agent` on `node` (CSS custom properties --tint / --tint-ink). */
function tintFor(node, agent) {
  if (!agent) return node;
  let h = 0;
  for (const c of agent) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const [paper, ink] = STRIP_TINTS[h % STRIP_TINTS.length];
  node.style.setProperty("--tint", paper);
  node.style.setProperty("--tint-ink", ink);
  return node;
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

const ICONS = {
  x: "M4 4l8 8M12 4l-8 8",
  undo: "M5.5 3.5L2.5 6.5l3 3M2.5 6.5H10a3.5 3.5 0 010 7H7",
  back: "M10 3L5 8l5 5",
  trash: "M2.5 4.5h11M6 4.5V3h4v1.5M4 4.5l.7 9h6.6l.7-9",
};

function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

/** Short relative age: "now", "4m", "2h", "3d". */
function ago(iso) {
  const s = Math.max(0, (Date.now() - new Date(iso)) / 1000);
  if (s < 60) return "now";
  if (s < 3600) return Math.floor(s / 60) + "m";
  if (s < 86400) return Math.floor(s / 3600) + "h";
  return Math.floor(s / 86400) + "d";
}

const STATUS_LABEL = { todo: "TO-DO", in_progress: "IN-PROGRESS", done: "DONE" };

/** Subscribes to server changes; keeps the live indicator honest. */
function connectLive(onChange) {
  const live = document.getElementById("live");
  const es = new EventSource("/api/stream");
  es.onopen = () => { live.textContent = "Live"; live.classList.add("on"); onChange(); };
  es.addEventListener("changed", onChange);
  es.onerror = () => { live.textContent = "Reconnecting"; live.classList.remove("on"); };
}
