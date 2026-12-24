"use strict";

const $ = (id) => document.getElementById(id);
const layouts = [["ruler", "Folder ruler"], ["map", "Block map"], ["columns", "Folder columns"]];
const views = ["overview", "browse", "findings", "trash", "deleted"];
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const state = {
  summary: null, dir: null, view: "browse", filter: "all", tier: "all", picked: new Set(),
  layout: "ruler",
  positions: new Map(), polling: false, marked: new Map(), findings: new Map(),
};

function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs || {})) {
    if (value === false || value == null) continue;
    if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
    else if (key === "class") el.className = value;
    else if (key === "checked") el.checked = value;
    else el.setAttribute(key, value === true ? "" : value);
  }
  for (const child of children.flat(Infinity)) {
    if (child == null || child === false) continue;
    el.append(child instanceof Node ? child : String(child));
  }
  return el;
}

function grow(el, percent) {
  el.style.width = `${Math.max(0, Math.min(100, percent))}%`;
}

function ago(seconds) {
  if (!seconds) return "never";
  const s = Math.max(0, Date.now() / 1000 - seconds);
  if (s < 90) return "just now";
  if (s < 5400) return `${Math.round(s / 60)} min ago`;
  if (s < 129600) return `${Math.round(s / 3600)} h ago`;
  return `${Math.round(s / 86400)} days ago`;
}

function toast(text, error) {
  const stack = $("toasts");
  const el = h("div", { class: error ? "toast error" : "toast", role: error ? "alert" : null }, text);
  const duration = error ? 8000 : 4500;
  const peek = h("span", { class: "toast-peek", "aria-hidden": true }, scanLogo.cloneNode(true));
  el.prepend(peek);
  stack.append(el);
  setTimeout(() => peek.classList.add("leaving"), duration - 360);
  setTimeout(() => {
    el.classList.add("out");
    setTimeout(() => el.remove(), 260);
  }, duration);
}

class Gone extends Error {}

async function api(path, body) {
  const headers = { Authorization: `Bearer ${state.token}` };
  const init = { headers, cache: "no-store", keepalive: path === "/api/delete/cancel" };
  if (body !== undefined) {
    init.method = "POST";
    headers["Content-Type"] = "application/json";
    init.body = JSON.stringify(body);
  }
  let response;
  try {
    response = await fetch(path, init);
  } catch {
    throw new Gone("omg web is not running. Start it again with omg web.");
  }
  const data = await response.json().catch(() => ({}));
  if (response.status === 401) {
    sessionStorage.removeItem("omg-token");
    gate("Signed out.");
    throw new Gone("signed out");
  }
  if (!response.ok) throw new Error(data.error || `Request failed (${response.status})`);
  return data;
}

async function act(path, body) {
  try {
    const data = await api(path, body);
    if (data.message) toast(data.message);
    await refresh();
    return data;
  } catch (error) {
    toast(error.message, true);
  }
}

function gate(text) {
  state.token = null;
  document.querySelector("footer").hidden = true;
  document.querySelector(".topbar").hidden = true;
  $("scanning").hidden = true;
  const main = $("main");
  main.className = "signed-out";
  main.replaceChildren(
    h("section", { class: "gate" },
      h("pre", { class: "mark", "aria-hidden": "true" }, "█▀█ █▀▄▀█ █▀▀\n█▄█ █ ▀ █ █▄█"),
      h("h1", {}, text),
      h("p", {}, "Run ", h("code", {}, "omg web"), " for a new link.")),
  );
}

async function signIn() {
  const hash = location.hash.slice(1);
  if (/^[0-9a-f]{64}$/.test(hash)) {
    history.replaceState(null, "", "#browse");
    const response = await fetch("/api/session", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ code: hash }),
    }).catch(() => null);
    const data = response ? await response.json().catch(() => ({})) : {};
    if (data.token) sessionStorage.setItem("omg-token", data.token);
    else return gate(data.error ? "This link was used." : "omg web is not running.");
  }
  state.token = sessionStorage.getItem("omg-token");
  if (!state.token) return gate("This page needs a fresh link.");
  // Reading a finished job consumes its status. Load the summary after that result.
  const scan = await api("/api/scan").catch(() => null);
  if (!state.token) return;
  await refresh();
  if (!state.token) return;
  if (scan?.message) toast(scan.message);
  if (scan && scan.running) poll();
  else if (scan && scan.other) toast("Another scan is running.");
  setTimeout(checkUpdate, 1500);
}

function button(text, onclick, extra) {
  return h("button", {
    type: "button",
    class: `button ${extra || ""}`.trim(),
    onclick: (event) => {
      event.stopPropagation();
      event.preventDefault();
      onclick(event);
    },
  }, text);
}

const UNITS = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
function bytesText(n) {
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) { n /= 1024; i++; }
  return `${n.toFixed(i ? 2 : 0)} ${UNITS[i]}`;
}


const paths = {
  folder: "M3 7V5a1.5 1.5 0 0 1 1.5-1.5h5L12 6h7.5A1.5 1.5 0 0 1 21 7.5V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 9h18",
  file: "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6M9 17h4",
  lock: "M5 10h14v11H5zM8 10V7a4 4 0 1 1 8 0v3M12 14v3",
  back: "m11 5-7 7 7 7M5 12h15",
  right: "m9 6 6 6-6 6",
  disk: "m3 13 3-8h12l3 8M3 12h18v8H3zM7 16h1m3 0h1",
  light: "M16 12a4 4 0 1 0-8 0 4 4 0 0 0 8 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5M19 19l-1.5-1.5M5 19l1.5-1.5M19 5l-1.5 1.5",
  dark: "M20.6 14.7A9 9 0 0 1 9.3 3.4a9 9 0 1 0 11.3 11.3Z",
  options: "M3 7h11m4 0h3M3 17h4m4 0h10M18 7a2 2 0 1 0-4 0 2 2 0 0 0 4 0M11 17a2 2 0 1 0-4 0 2 2 0 0 0 4 0",
  scan: "M4 9V5a1 1 0 0 1 1-1h4m6 0h4a1 1 0 0 1 1 1v4M4 15v4a1 1 0 0 0 1 1h4m6 0h4a1 1 0 0 0 1-1v-4M3 12h18",
  add: "M5 12h14M12 5v14",
  remove: "M5 12h14",
};

function icon(name) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", paths[name]);
  svg.append(path);
  return svg;
}

function iconButton(name, label, handler) {
  return h("button", { type: "button", class: "icon", title: label, "aria-label": label, onclick: handler }, icon(name));
}

function animate(el, frames, duration) {
  if (el && !reduced.matches) return el.animate(frames, { duration, easing: "cubic-bezier(.22,1,.36,1)" });
}

function plural(n, word) {
  return `${n.toLocaleString()} ${word}${n === 1 ? "" : "s"}`;
}

function label(text) {
  return text.replaceAll("_", " ");
}

function empty(title, hint) {
  return h("div", { class: "empty" }, h("h2", {}, title), hint ? h("p", {}, hint) : null);
}

function heading(title, note, ...actions) {
  return h("div", { class: "heading" },
    h("div", {}, h("h1", {}, title), note ? h("p", {}, note) : null),
    actions.some(Boolean) ? h("div", { class: "buttons" }, actions) : null);
}

function link(text, href) {
  return h("a", { class: "button small", href }, text, icon("right"));
}

function canDelete() {
  return state.summary?.delete_available;
}

function locked(item) {
  return item.tier === "protected" || item.mark === "locked" || item.excluded ||
    state.findings.get(item.p)?.tier === "protected";
}

function mark(item) {
  const saved = state.marked.get(item.p);
  if (!saved && locked(item)) return;
  return saved ? act("/api/trash/remove", { ids: [saved.id] }) : act("/api/trash/add", { p: item.p, bytes: item.bytes });
}

let refreshId = 0;
let routeId = 0;
let activeList;
let columnTimer;

async function refresh() {
  const request = ++refreshId;
  try {
    const s = await api("/api/summary");
    if (request !== refreshId || !state.token) return;
    if (state.summary?.root !== s.root) {
      state.positions.clear();
      state.dir = null;
    }
    state.summary = s;
    state.layout = s.web_layout;
    state.marked = new Map(s.marked.map((m) => [m.p, m]));
    state.findings = new Map(s.findings.map((f) => [f.p, f]));
    const valid = new Set(s.marked.map((m) => m.id));
    for (const id of state.picked) if (!valid.has(id)) state.picked.delete(id);
    for (const notice of s.notices) toast(notice);
    await route();
  } catch (error) {
    if (error instanceof Gone) gate(error.message);
    else toast(error.message, true);
  }
}

function go(p) {
  location.hash = p ? `browse/${p}` : "browse";
}

function renderShell() {
  const s = state.summary;
  for (const a of document.querySelectorAll("#tabs a")) {
    if (a.dataset.view === state.view) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
    if (a.dataset.view === "browse") a.href = state.dir?.p ? `#browse/${state.dir.p}` : "#browse";
  }
  $("n-findings").textContent = s.findings.length || "";
  $("n-trash").textContent = s.marked.length || "";
  $("disk").replaceChildren(icon("disk"), s.volume ? `${s.volume.free} free` : "Space unknown");
  $("disk").title = s.volume?.label || "";
  const auto = s.auto.on ? `Auto delete · ${s.auto.period}` : "Auto delete off";
  const status = $("status");
  status.replaceChildren(h("span", {}, s.scanned ? `Scanned ${ago(s.scanned)}` : "Not scanned yet"),
    ...(s.scanned ? [h("span", { class: "entries" }, s.entries.toLocaleString() + (s.entries === 1 ? " entry" : " entries"))] : []),
    canDelete() ? h("span", { class: s.auto.on ? "warn" : "auto", title: s.auto.next }, auto) : "Analysis only");
  status.title = s.root || "";
  const gap = s.unreadable ? `${s.unreadable.toLocaleString()} unreadable` : s.scan_state === "partial" ? "Partial scan" : "";
  if (gap) status.prepend(h("span", { class: "warn" }, gap));
  $("hints").textContent = ({ overview: "1–5  Views", browse: "↑ ↓  Select     Enter  Open     ←  Back",
    findings: "↑ ↓  Select     Space  Toggle list", trash: canDelete() ? "Space  Select     d  Review" : "Space  Select", deleted: "↑ ↓  Select" })[state.view];
}

async function route() {
  const s = state.summary;
  if (!s || !state.token) return;
  const request = ++routeId;
  const [name, p = ""] = location.hash.slice(1).split("/");
  const view = views.includes(name) ? name : "overview";
  if (view === "browse" && s.scanned && s.rollups) {
    if (!/^(?:[0-9a-f]{2})*$/.test(p)) return location.replace("#browse");
    $("main").setAttribute("aria-busy", "true");
    try {
      const dir = await api(`/api/dir?p=${p}`);
      if (request !== routeId || !state.token) return;
      state.dir = dir;
    } catch (error) {
      if (request !== routeId) return;
      if (error instanceof Gone) return gate(error.message);
      toast(error.message, true);
      if (p) return location.replace("#browse");
      state.dir = null;
    } finally {
      if (request === routeId) $("main").removeAttribute("aria-busy");
    }
  } else {
    $("main").removeAttribute("aria-busy");
    if (!s.scanned || !s.rollups) state.dir = null;
  }
  state.view = view;
  draw();
}

function remember() {
  if (!activeList) return;
  const { key, box, items, index } = activeList;
  if (items[index]) state.positions.set(key, { p: items[index].p, scroll: box.scrollTop });
  if (state.positions.size > 100) state.positions.delete(state.positions.keys().next().value);
}

function draw() {
  remember();
  const previous = activeList;
  const main = $("main");
  const focused = main.contains(document.activeElement);
  const oldY = main.scrollTop;
  const same = state.view === main.className;
  const focusedKey = document.activeElement.dataset.focus;
  activeList = null;
  clearTimeout(columnTimer);
  renderShell();
  const view = { overview, browse, findings, trash, deleted }[state.view]();
  main.className = state.view;
  if (previous?.dir && activeList?.dir && previous.key !== activeList.key && !reduced.matches) {
    previous.range = main.querySelector(".scale")?.getBoundingClientRect();
    previous.bar = previous.box.querySelector(".selected .track i")?.getBoundingClientRect();
  }
  main.replaceChildren(...view.flat().filter(Boolean));
  const crumbs = main.querySelector(".crumbs");
  if (crumbs) crumbs.scrollLeft = crumbs.scrollWidth;
  main.scrollTop = same ? oldY : 0;
  if (activeList) {
    const { key, box, items, index } = activeList;
    box.scrollTop = state.positions.get(key)?.scroll || 0;
    const moved = previous && previous.key !== key;
    selectItem(index, focused && !focusedKey, true);
    if (moved || previous?.layout !== state.layout) revealSelection();
    if (moved && state.view === "browse" && previous.dir) fold(previous);
    if (items[index] && moved) main.scrollTop = 0;
  }
  if (focusedKey) main.querySelector(`[data-focus="${CSS.escape(focusedKey)}"]`)?.focus({ preventScroll: true });
  if (!same) animate(main, [{ opacity: .6 }, { opacity: 1 }], 150);
}

function overview() {
  const s = state.summary;
  const v = s.volume;
  if (!s.scanned) return welcome();
  const used = h("i");
  if (v?.capacity) grow(used, 100 * v.used / v.capacity);
  const groups = new Map();
  for (const f of s.findings) {
    if (locked(f)) continue;
    groups.set(f.category, (groups.get(f.category) || 0) + f.bytes);
  }
  const grouped = [...groups].sort((a, b) => b[1] - a[1]);
  const allFindings = link("All findings", "#findings");
  allFindings.addEventListener("click", () => { state.filter = state.tier = "all"; });
  const panel = (title, action, contents, blank) => h("section", { class: "panel" },
    h("div", { class: "panel-title" }, h("h2", {}, title), action), contents.length ? contents : h("p", {}, blank));
  let activeRow;
  const activate = (row) => {
    if (activeRow === row) return;
    activeRow?.classList.remove("selected");
    row.classList.add("selected");
    activeRow = row;
  };
  const interactive = (row) => {
    row.addEventListener("focusin", () => activate(row));
    row.addEventListener("pointerenter", (event) => {
      if (event.pointerType === "mouse") activate(row);
    });
    if (!activeRow) activate(row);
    return row;
  };
  const line = (name, amount, pct, open, note) => {
    const fill = h("i");
    if (pct != null) grow(fill, pct);
    const row = h(open ? "button" : "div", { class: "summary-row", onclick: open },
      h("span", { class: "cut", title: name }, name),
      pct != null ? h("span", { class: "track" }, fill) : h("small", {}, note),
      h("b", {}, amount));
    return open ? interactive(row) : row;
  };
  return [
    heading("Overview", [s.root, s.indexed + " scanned", s.trend && `${s.trend} in 30 days`].filter(Boolean).join(" · "),
      link("Browse folders", "#browse")),
    h("section", { class: "capacity" },
      h("div", {}, icon("disk"), v?.label || "Volume unknown", h("b", {}, v ? v.free + " free" : "")),
      v?.capacity ? ruler(h("div", { class: "scale usage", role: "meter", "aria-label": "Disk space used",
        "aria-valuemin": 0, "aria-valuemax": v.capacity, "aria-valuenow": v.used, "aria-valuetext": v.label }, used), v.capacity) : null),
    h("div", { class: "overview-grid" },
      panel("Largest items", link("Browse", "#browse"),
        s.top.length ? [largestItems(s.top, interactive)] : [],
        s.rollups ? "No items found." : "Scan again to calculate folder sizes."),
      panel("Findings by category", allFindings,
        grouped.map(([category, bytes]) => line(label(category), bytesText(bytes), 100 * bytes / Math.max(1, grouped[0][1]),
          () => { state.filter = category; state.tier = "all"; location.hash = "findings"; })),
        "No unprotected findings."),
      panel("Growth since last scan", null, s.grew.map((g) => line(g.path, g.change, null, null, g.size)),
        "No growth recorded between scans."),
      panel("OMG Trash", link("Review list", "#trash"), [
        line(plural(s.marked.length, "item"), s.marked_size, null, null, "Estimated"),
        line("Freed by OMG", "≈ " + s.freed, null, () => { location.hash = "deleted"; }, "Deleted"),
        h("p", {}, s.auto.on ? s.auto.next : "Saving an item here leaves the original in place."),
      ])),
  ];
}

function welcome() {
  const scanned = state.summary.scanned;
  return [h("section", { class: "welcome" }, icon("scan"),
    h("h1", {}, scanned ? "Scan again for folder sizes" : "Scan your home folder"),
    h("p", {}, "Review storage on this computer. A scan does not delete files."),
    button(scanned ? "Rescan" : "Start scan", scan, "primary"))];
}

function openable(item) {
  return item.dir && !item.excluded;
}

function up() {
  const parent = state.dir?.crumbs.at(-2);
  if (parent) go(parent.p);
}

function browse() {
  const dir = state.dir;
  if (!state.summary.scanned || !state.summary.rollups) return welcome();
  if (!dir) return [empty("Folder unavailable", "Scan again to refresh the index.")];
  const back = iconButton("back", "Go up", up);
  back.disabled = !dir.p;
  const path = h("nav", { class: "path", "aria-label": "Folder path" }, back,
    h("div", { class: "crumbs" }, dir.crumbs.map((part, i) => i === dir.crumbs.length - 1
      ? h("h1", { class: "cut", title: dir.path }, !dir.p && part.name === "~" ? "Home" : part.name)
      : [button(part.name, () => go(part.p), "crumb"), h("span", { "aria-hidden": "true" }, "/")])));
  const total = dir.total;
  const amount = !total ? "Unknown" : total.incomplete ? (measured(total) ? "≥ " + total.size : "Unknown") : total.size;
  const title = h("div", { class: "heading" }, path, h("div", { class: "total" }, amount));
  if (!dir.children.length) return [title, empty(total?.incomplete ? "Folder could not be read" : "Empty folder")];
  return [title, ...explorer(dir.children, dir)];
}

function selectControl(name, values, selected, change) {
  const control = h("select", { "aria-label": name, "data-focus": name, onchange: (event) => change(event.target.value) },
    values.map(([value, text]) => h("option", { value }, text)));
  control.value = selected;
  return control;
}

function findings() {
  const s = state.summary;
  const counts = new Map();
  for (const f of s.findings) counts.set(f.category, (counts.get(f.category) || 0) + 1);
  if (!counts.has(state.filter)) state.filter = "all";
  const items = s.findings.filter((f) => (state.filter === "all" || f.category === state.filter) &&
    (state.tier === "all" || state.tier === f.tier));
  const amount = items.reduce((n, f) => n + (locked(f) ? 0 : f.bytes), 0);
  const title = heading("Findings", `${items.length.toLocaleString()} shown · ${bytesText(amount)} estimated excluding protected items`,
    selectControl("Category", [["all", "All categories"], ...[...counts].map(([key, n]) => [key, `${label(key)} (${n})`])],
      state.filter, (v) => { state.filter = v; draw(); }),
    selectControl("Tier", [["all", "All tiers"], ["review", "Review"], ["info", "Info"], ["protected", "Protected"]],
      state.tier, (v) => { state.tier = v; draw(); }));
  return items.length ? [title, ...explorer(items, null)] : [title, empty(s.findings.length ? "No matches" : "No findings", s.scanned ? "" : "Scan first.")];
}

function measured(item) {
  return !item.excluded && item.bytes > 0 && (!item.incomplete || item.files > 0 || item.dirs > 0);
}

function partsFor(items) {
  const parts = [];
  for (const [i, item] of items.entries()) {
    if (!measured(item)) continue;
    if (parts.length < 9) parts.push({ i, bytes: item.bytes, name: item.name, size: item.size });
    else {
      const other = parts[8];
      other.bytes += item.bytes;
      other.grouped = true;
      other.name = "Other items";
      other.size = bytesText(other.bytes);
    }
  }
  return parts;
}

function partition(tiles) {
  if (tiles.length === 1) return tiles[0].node;
  const total = tiles.reduce((n, t) => n + t.bytes, 0);
  let split = 1;
  let left = tiles[0].bytes;
  while (split < tiles.length - 1 && left + tiles[split].bytes / 2 < total / 2) left += tiles[split++].bytes;
  const box = h("div", { class: "partition" }, partition(tiles.slice(0, split)), partition(tiles.slice(split)));
  box.firstChild.style.flexGrow = left;
  box.lastChild.style.flexGrow = total - left;
  return box;
}

function graphic(items, map) {
  const parts = partsFor(items);
  if (!parts.length) return null;
  const total = parts.reduce((n, part) => n + part.bytes, 0);
  for (const [i, part] of parts.entries()) {
    const text = `${part.name} · ${part.size}`;
    part.node = h("button", { type: "button", class: "part", "aria-label": text, title: text, "data-index": part.i,
      onclick: (event) => {
        if (part.grouped) selectItem(part.i, true);
        else activateItem(part.i, event);
      } },
      map ? [h("strong", { class: "cut" }, part.name), h("small", {}, part.size)] : null);
    part.node.style.flexGrow = part.bytes;
    part.node.style.setProperty("--shade", `${90 - i * 8}%`);
  }
  const control = h("div", { class: map ? "block-map" : "scale", role: "group", "aria-label": "Sizes of items shown" },
    map ? partition(parts) : parts.map((part) => part.node));
  return map ? control : ruler(control, total);
}

function ruler(control, total) {
  const unit = Math.min(UNITS.length - 1, Math.floor(Math.log(total) / Math.log(1024)));
  return h("div", { class: "ruler" }, control, h("div", { class: "ticks" }),
    h("div", { class: "axis", "aria-hidden": "true" }, [0, 1, 2, 3, 4].map((i) =>
      h("span", {}, Number((total / 1024 ** unit * i / 4).toFixed(2)), i === 4 ? " " + UNITS[unit] : ""))));
}

function fold(previous) {
  if (state.layout !== "ruler" || reduced.matches) return;
  const next = activeList;
  const inward = previous.items[previous.index]?.p === next.dir.p;
  const outward = next.items[next.index]?.p === previous.dir.p;
  const target = inward ? $("main").querySelector(".scale") : next.box.querySelector(".selected .track i");
  const from = inward ? previous.bar : previous.range;
  if (!target || !from?.width || !(inward || outward)) return;
  const to = target.getBoundingClientRect();
  if (!to.width || !to.height) return;
  const transform = `translate(${from.x - to.x}px,${from.y - to.y}px) scale(${from.width / to.width},${from.height / to.height})`;
  animate(target, [{ transform, opacity: .5 }, { transform: "none", opacity: 1 }], 220);
}

function itemRow(item, max, showPath, attrs) {
  const fill = h("i");
  grow(fill, measured(item) ? 100 * item.bytes / max : 0);
  const badge = item.excluded ? "" : locked(item) ? "Protected" : item.mark === "warn" ? "Review" :
    state.marked.has(item.p) ? "In OMG Trash" : item.mark === "regenerable" ? "Rebuilds" : "";
  const choose = h("button", { type: "button", class: "choose", title: item.path, ...attrs },
    icon(item.dir ? "folder" : "file"),
    h("span", { class: "identity" }, h("span", { class: "item-name" },
      h("strong", { class: "cut" }, item.name), locked(item) ? icon("lock") : null,
      badge ? h("small", { class: item.mark === "warn" ? "warn" : "" }, badge) : null),
    showPath ? h("small", { class: "cut" }, item.path) : null),
    h("span", { class: "track", "aria-hidden": "true" }, fill), h("b", { class: "size" }, item.size),
    openable(item) ? h("span", { class: "icon" }, icon("right")) : null);
  return h("li", { class: "entry" }, choose);
}

function largestItems(items, interactive) {
  const max = Math.max(1, ...items.filter(measured).map((item) => item.bytes));
  const list = h("ul", { class: "largest" });
  for (const item of items) {
    const row = itemRow(item, max, false, {
      "data-focus": "top-" + item.p,
      onclick: () => {
        if (openable(item)) return go(item.p);
        state.positions.set("browse/", { p: item.p, scroll: 0 });
        go("");
      },
    });
    list.append(interactive(row));
  }
  return list;
}

function explorer(items, dir) {
  const key = dir ? `browse/${dir.p}` : `findings/${state.filter}/${state.tier}`;
  const previous = state.positions.get(key);
  const saved = items.findIndex((item) => item.p === previous?.p);
  const max = Math.max(1, ...items.filter(measured).map((item) => item.bytes));
  const box = h("div", { class: "listing" });
  const side = h("aside", { class: "inspector", "aria-label": "Item details" });
  const columns = dir && state.layout === "columns" ? h("section", { class: "column" }) : null;
  const range = dir && !columns ? graphic(items, state.layout === "map") : null;
  const count = dir ? `${items.length === 500 ? "First " : ""}${plural(items.length, "item")}${dir.total ? " · " + plural(dir.total.files, "file") : ""}` : "Finding";
  const header = h("div", { class: "labels" }, h("span", {}, count), h("span", {}, "Size ↓"));
  const entries = items.map((item, i) => itemRow(item, max, !dir, {
    "aria-pressed": "false",
    onfocus: () => selectItem(i, false),
    onclick: (event) => activateItem(i, event),
  }));
  box.append(header, h("ul", {}, entries));
  const work = h("div", { class: columns ? "work columns" : "work" },
    h("div", { class: "items" }, state.layout === "map" ? range : null, box), columns, side);
  activeList = { dir, key, items, box, entries, side, columns, range, layout: state.layout, index: Math.max(0, saved) };
  return [state.layout === "ruler" ? range : null, work];
}

function activateItem(i, event) {
  const item = activeList.items[i];
  selectItem(i, false);
  if (openable(item) && !event.shiftKey) go(item.p);
}

function revealSelection() {
  if (!activeList) return;
  const { box, entries, index } = activeList;
  const row = entries[index].getBoundingClientRect();
  const top = box.firstElementChild.getBoundingClientRect().bottom;
  const bottom = box.getBoundingClientRect().bottom;
  if (row.top < top) box.scrollTop += row.top - top;
  else if (row.bottom > bottom) box.scrollTop += row.bottom - bottom;
}

function selectItem(i, focus, instant = false) {
  const list = activeList;
  if (!list?.items[i]) return;
  const { items, entries, range, side, columns } = list;
  const item = items[i];
  const row = entries[i];
  const old = entries[list.index];
  if (old !== row || !side.firstChild) {
    old.classList.remove("selected");
    old.firstChild.setAttribute("aria-pressed", "false");
    row.classList.add("selected");
    row.firstChild.setAttribute("aria-pressed", "true");
    list.index = i;
    if (range) {
      const parts = [...range.querySelectorAll(".part")];
      for (const part of parts) {
        const active = +part.dataset.index === i || (part === parts.at(-1) && i > +part.dataset.index && measured(item));
        part.setAttribute("aria-pressed", String(active));
      }
    }
    side.replaceChildren(...details(item).filter(Boolean));
    side.scrollTop = 0;
    if (!instant) animate(side, [{ opacity: .65, transform: "translateY(2px)" }, { opacity: 1, transform: "none" }], 150);
    if (columns) previewColumn(item, columns);
  }
  if (focus) {
    row.firstChild.focus({ preventScroll: true });
    row.scrollIntoView({ block: "nearest" });
  }
}

function previewColumn(item, column) {
  clearTimeout(columnTimer);
  column.replaceChildren(h("h2", { class: "cut", title: item.path }, item.name));
  if (!openable(item)) {
    column.append(h("p", {}, item.excluded ? "Not scanned" : "No subfolders"));
    return;
  }
  const pending = h("p", {}, "Loading…");
  column.append(pending);
  columnTimer = setTimeout(async () => {
    try {
      const dir = await api(`/api/dir?p=${item.p}`);
      if (!pending.isConnected) return;
      if (!dir.children.length) {
        pending.textContent = dir.total?.incomplete ? "Folder could not be read" : "Empty folder";
        return;
      }
      pending.replaceWith(...dir.children.map((child) =>
        h("button", { type: "button", class: "child", title: child.path, onclick: () => {
          if (openable(child)) return go(child.p);
          state.positions.set(`browse/${item.p}`, { p: child.p, scroll: 0 });
          go(item.p);
        } }, icon(child.dir ? "folder" : "file"), h("span", { class: "cut" }, child.name), h("small", {}, child.size))));
    } catch (error) {
      pending.textContent = error.message;
    }
  }, 100);
}

function details(item) {
  const found = state.findings.get(item.p);
  const saved = state.marked.get(item.p);
  const kind = found ? label(found.category) : item.dir ? "Folder" : "File";
  const changed = found?.changed || item.newest;
  const inside = item.dir && !found ? state.summary.findings.filter((f) => f.p.startsWith(item.p + "2f")).slice(0, 4) : [];
  const action = button([icon(saved ? "remove" : "add"), saved ? "Remove from list" : "Add to OMG Trash"],
    () => mark(item), saved ? "" : "primary");
  action.dataset.focus = "mark";
  const isLocked = locked(item);
  return [
    h("div", { class: "info" }, item.dir ? h("span", { class: "folder-art", "aria-hidden": "true" }, h("i")) : icon("file"),
      h("div", {}, h("h2", {}, item.name), h("small", {}, kind))),
    h("div", { class: "location" }, item.path),
    h("div", { class: "facts" }, h("b", {}, item.size), changed > 0 ? h("span", {}, "Changed " + ago(changed)) : null),
    item.dir && item.files != null && !item.excluded ? h("p", {}, plural(item.files, "file"), item.incomplete ? " counted · Incomplete scan" : "") : null,
    item.why ? h("p", { class: item.mark === "warn" ? "warn" : "" }, item.why) : null,
    found ? h("p", {}, found.detail) : null,
    found && !isLocked ? h("p", {}, found.side_effects) : null,
    found && !isLocked ? h("details", {}, h("summary", {}, "Regeneration and warnings"),
      h("p", {}, found.regeneration), found.warnings.map((w) => h("p", {}, w))) : null,
    inside.length ? h("div", { class: "inside" }, h("h3", {}, "Findings inside"),
      inside.map((f) => h("button", { type: "button", title: f.path, onclick: () => {
        state.filter = state.tier = "all";
        state.positions.set("findings/all/all", { p: f.p, scroll: 0 });
        location.hash = "findings";
      } }, h("span", { class: "cut" }, f.name), h("small", {}, f.size)))) : null,
    h("div", { class: "inspector-actions" },
      isLocked ? h("strong", {}, icon("lock"), "Protected") : null,
      saved ? h("small", {}, saved.standing || "Saved for review · No files moved") : null,
      !isLocked || saved ? action : null,
      openable(item) ? button([icon("folder"), "Open folder"], () => go(item.p)) : null),
  ];
}

function confirm(title, text, yes, then) {
  dialog((done) => [
    h("h3", {}, title), h("p", {}, text),
    h("div", { class: "buttons" }, button("Cancel", () => done(false)), button(yes, () => done(true), "primary")),
  ]).then((ok) => ok && then());
}

function removeAll() {
  const ids = state.summary.marked.map((m) => m.id);
  confirm("Remove everything from OMG Trash?", "Only the saved list changes. All files stay in place.", "Remove all",
    () => act("/api/trash/remove", { ids }));
}

function togglePick(m, row) {
  if (state.picked.has(m.id)) state.picked.delete(m.id);
  else state.picked.add(m.id);
  row.classList.toggle("selected", state.picked.has(m.id));
  row.querySelector("input").checked = state.picked.has(m.id);
  $("selection").replaceChildren(...selection());
}

function selection() {
  const ids = [...state.picked];
  if (!ids.length) return [];
  return [
    h("b", {}, `${ids.length} selected`),
    button("Clear selection", () => {
      state.picked.clear();
      draw();
    }, "small ghost"),
    button("Remove from list", () => act("/api/trash/remove", { ids }), "small"),
    ...(canDelete() ? [button("Delete selected…", () => review({ ids }), "small danger")] : []),
  ];
}

function trash() {
  const s = state.summary;
  const ids = s.marked.map((m) => m.id);
  const title = heading("OMG Trash", ids.length ? `${plural(ids.length, "item")} · ${s.marked_size} estimated · Files are still in place.` : "",
    ids.length ? button("Remove all", removeAll) : null,
    ids.length && canDelete() ? button("Delete all…", () => review({ ids }), "danger") : null);
  const auto = s.auto.on ? h("p", { class: "notice" }, `Auto delete is on · ${s.auto.period}. ${s.auto.next}`) : null;
  if (!ids.length) return [title, auto, empty("Nothing saved", "Add items from Browse or Findings.")];
  const rows = s.marked.map((m) => {
    const box = h("input", { type: "checkbox", checked: state.picked.has(m.id), "data-focus": "check-" + m.id,
      "aria-label": "Select " + m.path, onchange: () => togglePick(m, row) });
    const row = h("li", { class: state.picked.has(m.id) ? "record selected" : "record" },
      h("label", {}, box,
        h("span", { class: "record-text" }, h("strong", {}, m.path),
          h("small", {}, [`Added ${ago(m.added)}${m.source === "auto" ? " by scan" : ""}`, m.standing].filter(Boolean).join(" · ")),
          m.warning ? h("small", { class: "warn" }, m.warning) : null)),
      h("b", { class: "size" }, m.size),
      h("div", { class: "buttons" },
        s.auto.on ? button(m.hold ? "Release" : "Keep", () => act("/api/trash/hold", { id: m.id, keep: !m.hold }), "small") : null,
        button("Remove", () => act("/api/trash/remove", { ids: [m.id] }), "small ghost")));
    return row;
  });
  return [title, auto, h("ul", { class: "records" }, rows), h("div", { id: "selection" }, selection())];
}

function deleted() {
  const s = state.summary;
  const title = heading("Deleted", `≈ ${s.freed} freed by OMG · History is kept for ${s.deleted_days} days.`,
    s.deleted.length ? button("Clear log", () => confirm("Clear the deleted log?", "This only clears the list.", "Clear log",
      () => act("/api/deleted/forget", {}))) : null);
  if (!s.deleted.length) return [title, empty("Nothing deleted yet", "Completed deletions will appear here.")];
  return [title, h("ul", { class: "records" }, s.deleted.map((d) => h("li", { class: "record" },
    h("span", { class: "record-text" }, h("strong", {}, d.path), h("small", {}, ago(d.at), d.source === "auto" ? " · Auto delete" : "")),
    h("b", { class: "size" }, d.size),
    button("Forget", () => act("/api/deleted/forget", { ids: [d.id] }), "small ghost"))))];
}

function dialog(build) {
  const el = $("dialog");
  if (el.open) return Promise.resolve(null);
  const form = $("dialog-body");
  return new Promise((resolve) => {
    let result = null;
    const done = (value) => { result = value; el.close(); };
    form.replaceChildren(...build(done).flat().filter(Boolean));
    form.querySelector("h3").id = "dialog-title";
    el.addEventListener("close", () => resolve(result), { once: true });
    el.showModal();
  });
}

function list(items) {
  return h("ul", {}, items.map(([a, b]) => h("li", {}, h("span", {}, a), h("span", {}, b || ""))));
}

const DELETE_NOTICE = "Deletion bypasses the system Trash or Recycle Bin and cannot be undone.";

async function review(body) {
  if (state.reviewing) return;
  state.reviewing = true;
  try {
    await reviewPlan(body);
  } finally {
    state.reviewing = false;
    state.pendingReview = null;
  }
}

async function reviewPlan(body) {
  let plan;
  try {
    plan = await api("/api/delete/prepare", body);
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
    return refresh();
  }
  for (;;) {
    state.pendingReview = plan.fingerprint;
    const individual = new Set(plan.individual);
    if (plan.keepable || individual.size) {
      const choice = await dialog((done) => [
        h("h3", {}, plan.whole_refused ? "Cannot delete this whole" : "Review protected folders"),
        plan.keepable ? h("p", {}, "Cache and build folders can be cleaned while keeping protected items in place.") : null,
        individual.size ? h("p", {}, "Choose a folder to review it separately. Its protected files require an extra confirmation.") : null,
        individual.size ? list(state.summary.marked.filter((item) => individual.has(item.id))
          .map((item) => [item.path, button("Review…", () => done(item.id), "small")])) : null,
        list(plan.skipped.map((s) => [s.path, s.why])),
        h("div", { class: "buttons" },
          button("Cancel", () => done(null), "ghost"),
          plan.count ? button(`Review ${plural(plan.count, "item")}…`, () => done("regular")) : null,
          plan.keepable ? button("Delete all but protected…", () => done("keep"), "primary") : null),
      ]);
      if (individual.has(choice)) {
        await cancel(plan, true);
        return reviewPlan({ ids: [choice] });
      }
      if (choice === "keep") {
        try {
          plan = await api("/api/delete/keeping", { fingerprint: plan.fingerprint });
        } catch (error) {
          toast(error.message, true);
          return refresh();
        }
        continue;
      }
      if (choice !== "regular") return cancel(plan);
    }
    if (plan.alone) {
      const choice = await dialog((done) => [
        h("h3", {}, "Protected files inside"),
        h("p", {}, "This folder holds key, credential or database files, so a bigger delete never takes it. If you no longer need them, you can delete the folder with them."),
        list(plan.skipped.slice(0, 1).map((s) => [s.path, ""])),
        h("p", { class: "warnline" }, plan.skipped[0].why),
        h("div", { class: "buttons" },
          button("Cancel", () => done(null), "ghost"),
          button("Delete it with the protected files…", () => done("alone"), "danger")),
      ]);
      if (choice !== "alone") return cancel(plan);
      try {
        plan = await api("/api/delete/alone", { fingerprint: plan.fingerprint });
      } catch (error) {
        toast(error.message, true);
        return refresh();
      }
      continue;
    }
    if (!plan.count) {
      toast(plan.skipped.length ? `Nothing to delete: ${plan.skipped[0].why}` : "Nothing to delete.", true);
      return cancel(plan, true);
    }
    const yes = await dialog((done) => [
      h("p", { class: "lead" }, `${plan.count} item(s) · ≈ ${plan.size}`),
      h("h3", {}, "Delete permanently?"),
      h("p", {}, DELETE_NOTICE),
      list(plan.items.map((i) => [i.warning ? [i.path, h("small", { class: "warnline" }, i.warning)] : i.path, i.size])),
      plan.kept ? h("p", {}, `Keeps ${plan.kept} protected item(s), e.g. ${plan.kept_example}`) : null,
      plan.with_protected ? h("p", { class: "warnline" }, `These ${plan.protected_count} protected file(s) inside go with it:`) : null,
      plan.with_protected ? list(plan.protected.map((p) => [p, ""])) : null,
      plan.skipped.length ? h("details", {}, h("summary", {}, `${plan.skipped.length} skipped`), list(plan.skipped.map((s) => [s.path, s.why]))) : null,
      h("div", { class: "buttons" },
        button("Cancel", () => done(false), "ghost"),
        button("Yes, delete permanently", () => done(true), "danger")),
    ]);
    if (!yes) return cancel(plan);
    state.pendingReview = null;
    toast("Deleting.");
    return act("/api/delete/confirm", { fingerprint: plan.fingerprint });
  }
}

async function cancel(plan, quiet) {
  try {
    const data = await api("/api/delete/cancel", { fingerprint: plan.fingerprint });
    if (!quiet) toast(data.message);
  } catch (error) {
    toast(error.message, true);
  }
  return refresh();
}

function theme() {
  return localStorage.getItem("omg-theme") || "light";
}

function applyTheme() {
  const value = theme();
  const dark = value === "dark" || (value === "auto" && systemDark.matches);
  $("theme").replaceChildren(icon(dark ? "light" : "dark"));
  $("theme").title = dark ? "Use light theme" : "Use dark theme";
  if (value === "auto") document.documentElement.removeAttribute("data-theme");
  else document.documentElement.dataset.theme = value;
  document.querySelector('link[rel="icon"]').href = value === "auto" ? "./icon.svg" : `./icon-${value}.svg`;
}

const THEMES = ["auto", "light", "dark"];
const cap = (text) => text[0].toUpperCase() + text.slice(1);
const PERIODS = [[1, "1 day"], [7, "7 days"], [30, "30 days"], [180, "6 months"]];

function toggle(text, hint, checked) {
  const input = h("input", { type: "checkbox", class: "switch", role: "switch", checked });
  return [h("label", { class: "field" }, h("span", {}, text, hint ? h("small", {}, hint) : null), input), input];
}

function segmented(options, value) {
  const group = h("div", { class: "segmented", role: "group" });
  group.value = String(value);
  for (const [v, text] of options) {
    group.append(h("button", {
      type: "button",
      "aria-pressed": String(String(v) === group.value),
      onclick: (event) => {
        event.preventDefault();
        group.value = String(v);
        for (const b of group.children) b.setAttribute("aria-pressed", String(b === event.currentTarget));
      },
    }, text));
  }
  return group;
}

function field(text, hint, control) {
  return h("div", { class: "field" }, h("span", {}, text, hint ? h("small", {}, hint) : null), control);
}

async function checkUpdate() {
  try {
    state.update = await api("/api/update");
  } catch {
    return;
  }
  const u = state.update;
  $("options").classList.toggle("has-update", u.state === "available");
  if (u.state === "checking" || u.state === "installing") setTimeout(checkUpdate, 2000);
  else if (state.updateShown !== u.state && u.note && u.state !== "current") {
    state.updateShown = u.state;
    toast(u.state === "available" && u.automatic ? `${u.note} Update it in Options.` : u.note, u.state === "failed");
  }
}

async function options() {
  const s = state.summary;
  if (!s) return;
  const a = s.auto;
  const u = state.update;
  const canUpdate = u && u.automatic && (u.state === "available" || u.state === "failed");
  const [trashField, autoTrash] = toggle("Add findings to OMG Trash on scan", null, s.auto_trash);
  const layout = selectControl("Browse layout", layouts, state.layout, (name) => {
    state.layout = name;
    if (state.view === "browse") draw();
  });
  const look = button(cap(theme()), (event) => {
    const next = THEMES[(THEMES.indexOf(theme()) + 1) % THEMES.length];
    localStorage.setItem("omg-theme", next);
    applyTheme();
    event.currentTarget.textContent = cap(next);
  }, "small");
  const choice = await dialog((done) => [
    h("h3", {}, "Options"),
    u && u.note ? h("div", { class: "group" },
      field("Update", u.note, canUpdate ? button(`Update to ${u.latest}`, () => done("update"), "small") : null)) : null,
    h("div", { class: "group" },
      trashField,
      field("Browse layout", null, layout),
      field("Theme", null, look),
      s.delete_available ? field("Auto delete", a.on ? `On, after ${a.period}` : "Off",
        button(a.on ? "Change…" : "Turn on…", () => done("auto"), "small")) : null),
    h("div", { class: "buttons" },
      button("Full rescan", () => done("full"), "ghost"),
      s.delete_available ? button("Clean Docker…", () => done("docker"), "ghost") : null,
      h("span", { class: "spacer" }),
      button("Done", () => done("save"))),
  ]);
  if (layout.value !== s.web_layout) {
    try {
      await api("/api/settings", { web_layout: layout.value });
      s.web_layout = layout.value;
      if (state.summary !== s) await refresh();
    } catch (error) {
      if (error instanceof Gone) return gate(error.message);
      toast(error.message, true);
      state.layout = s.web_layout;
      draw();
    }
  }
  if (autoTrash.checked !== s.auto_trash) await act("/api/settings", { auto_trash: autoTrash.checked });
  if (choice === "update") {
    try {
      state.update = await api("/api/update", {});
      state.updateShown = "installing";
      toast(state.update.note);
      setTimeout(checkUpdate, 2000);
    } catch (error) {
      toast(error.message, true);
    }
  }
  if (choice === "auto") await autoDelete();
  if (choice === "docker") await docker();
  if (choice === "full") await scan(true);
}

async function autoDelete() {
  const a = state.summary.auto;
  const period = segmented(PERIODS, a.days || 30);
  const [powerField, plugged] = toggle("Only on power", "Laptops wait for the charger", a.plugged_in_only);
  const [riskyField, risky] = toggle("Include risky items", "Repositories, app data, toolchains, models, developer data and old downloads", a.on && a.risky);
  const needsPermission = () => !a.on || (risky.checked && !a.risky);
  const choice = await dialog((done) => {
    const apply = button("", () => done("save"), "primary");
    const label = () => { apply.textContent = needsPermission() ? "Review permission…" : "Save"; };
    risky.addEventListener("change", label);
    label();
    return [
      h("h3", {}, a.on ? "Auto delete is on" : "Turn on auto delete?"),
      h("p", {}, a.on ? a.next : "Items that stay in OMG Trash for the whole period, unchanged, are deleted permanently without asking."),
      h("div", { class: "group" }, field("Period", null, period), powerField, riskyField),
      h("div", { class: "buttons" },
        a.on ? button("Turn off", () => done("off"), "ghost") : button("Cancel", () => done(null), "ghost"),
        h("span", { class: "spacer" }), apply),
    ];
  });
  const days = Number(period.value);
  if (choice === "off") return act("/api/auto/off", {});
  if (choice !== "save") return;
  const settings = { days, plugged_in_only: plugged.checked };
  if (!needsPermission()) {
    const narrow = a.risky && !risky.checked;
    if (narrow || days !== a.days || plugged.checked !== a.plugged_in_only) {
      await act("/api/auto/tune", { ...settings, narrow });
    }
    return;
  }
  const allowed = await dialog((done) => [
    h("h3", {}, risky.checked ? "Include risky items in auto delete?" : "Allow auto delete?"),
    h("p", {}, `Eligible items in OMG Trash will be permanently deleted after ${plural(days, "day")} without asking again. ${DELETE_NOTICE} Changed items wait again. Protected items stay excluded.`),
    h("p", {}, risky.checked ? "This includes eligible repositories, app data, toolchains, models, developer data and old downloads." : "Risky items stay excluded."),
    h("p", {}, plugged.checked ? "Runs only on power." : "Runs on battery too."),
    h("div", { class: "buttons" }, button("Cancel", () => done(false)),
      button(risky.checked ? "Allow auto delete of risky items" : "Turn on auto delete", () => done(true), "danger")),
  ]);
  if (allowed) await act("/api/auto/on", { ...settings, risky: risky.checked });
}

async function docker() {
  let data;
  try {
    data = await api("/api/docker/plan", {});
  } catch (error) {
    return toast(error.message, true);
  }
  if (!data.docker) return toast(data.message);
  const d = data.docker;
  const yes = await dialog((done) => [
    h("p", { class: "lead" }, `${d.count} item(s) · ≈ ${d.size}`),
    h("h3", {}, "Remove Docker items?"),
    h("p", {}, d.kept),
    list(d.items.map((i) => [`${i.kind} ${i.name}`, i.size])),
    d.slow ? h("p", {}, "Docker's disk image may not shrink right away.") : null,
    h("div", { class: "buttons" },
      button("Cancel", () => done(false), "ghost"),
      button("Yes, remove", () => done(true), "danger")),
  ]);
  if (yes) {
    toast("Removing.");
    await act("/api/docker/remove", { fingerprint: d.fingerprint });
  }
}

async function scan(full) {
  if (state.polling) return;
  try {
    await api("/api/scan", { full: full === true });
    poll();
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
  }
}

function clock(seconds) {
  const m = Math.floor(seconds / 60);
  return `${m}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
}

function scanFinished(job) {
  return job.state === "complete" || job.state === "partial";
}

function scanStep(previous, job, now) {
  const from = previous?.position ?? 0;
  if (scanFinished(job)) {
    const run = job.seconds < 2 || previous?.pace === "run";
    const travel = Math.max(run ? 200 : 400, Math.round((1 - from) * (run ? 1000 : 1500)));
    return { position: 1, pace: run ? "run" : "walk", travel };
  }

  const seconds = previous ? Math.max(.001, (now - previous.at) / 1000) : job.seconds || .5;
  const rate = (job.progress - (previous?.count ?? 0)) / seconds;
  // Separate thresholds stop the gait flickering between nearby samples.
  const running = previous?.pace === "run";
  const threshold = job.total ? job.total * (running ? .045 : .08) : (running ? 9000 : 15000);
  const fast = rate >= threshold;
  let position, returning = false;
  if (job.total) {
    position = Math.min(.99, job.progress / job.total);
  } else {
    // Without a total the marker walks back and forth on an unfilled track.
    returning = from >= 1 || (previous?.returning && from > 0);
    const step = job.finishing ? 0 : fast ? .12 : .045;
    position = Math.min(1, Math.max(0, from + (returning ? -step : step)));
  }
  const pace = position === from ? null : fast ? "run" : "walk";
  return { at: now, count: job.progress, position, returning, pace, unknown: !job.total, travel: 500 };
}

function showScan(step, job) {
  const bar = $("progress");
  const done = scanFinished(job);
  const phase = job.state === "partial" ? "Partial" : done ? "Scanned" : job.finishing ? "Finishing" : "Scanning";
  if ($("scan-word").textContent !== phase) $("scan-word").textContent = phase;
  $("scan-count").textContent = job.progress.toLocaleString();
  $("scan-time").textContent = clock(job.seconds);
  $("scan-rate").textContent = job.seconds ? Math.round(job.progress / job.seconds).toLocaleString() + "/s" : "";
  $("scan-pct").textContent = step.unknown || job.state === "partial" ? "" : Math.round(step.position * 100) + "%";
  $("scan-stop").disabled = done;
  bar.classList.remove("finished");
  bar.classList.toggle("unknown", !!step.unknown);
  bar.classList.toggle("returning", !!step.returning);
  if (step.pace) bar.dataset.pace = step.pace;
  else delete bar.dataset.pace;
  bar.style.setProperty("--travel", step.travel + "ms");
  bar.style.setProperty("--position", step.unknown && reduced.matches ? .5 : step.position);
}

let scanDismiss, scanExit;
function dismissScan() {
  const strip = $("scanning");
  scanExit = animate(strip, [
    { marginBottom: "0px", clipPath: "inset(0 0 0 0)" },
    { marginBottom: -strip.getBoundingClientRect().height + "px", clipPath: "inset(0 0 100% 0)" },
  ], 240);
  if (scanExit) scanExit.onfinish = () => { strip.hidden = true; };
  else strip.hidden = true;
}

async function poll() {
  if (state.polling) return;
  state.polling = true;
  clearTimeout(scanDismiss);
  scanExit?.cancel();
  $("scan").disabled = true;
  showScan({ position: 0, travel: 0, unknown: true }, { progress: 0, seconds: 0 });
  $("scanning").hidden = false;
  let step, travel = 0;
  try {
    for (;;) {
      const job = await api("/api/scan");
      if (!job.running) {
        if (job.message) toast(job.message);
        if (scanFinished(job) && !reduced.matches) {
          step = scanStep(step, job, performance.now());
          showScan(step, job);
          travel = step.travel;
        }
        break;
      }
      step = scanStep(step, job, performance.now());
      showScan(step, job);
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
  } finally {
    if (travel) {
      scanDismiss = setTimeout(() => {
        delete $("progress").dataset.pace;
        $("progress").classList.add("finished");
        scanDismiss = setTimeout(dismissScan, 900);
      }, travel);
    } else dismissScan();
    state.polling = false;
    $("scan").disabled = false;
    await refresh();
  }
}

function help() {
  dialog((done) => [
    h("h3", {}, "Keyboard shortcuts"),
    list([
      ["Switch views", "1 to 5"], ["Move through items", "↑ ↓ or j k"], ["Open folder", "Click, Enter or →"], ["Inspect item", "Shift + click"],
      ["Parent folder", "← or Backspace"], ["Toggle OMG Trash or select a saved item", "Space"],
      ...(canDelete() ? [["Review selected items", "d"], ["Review all of OMG Trash", "D"]] : []),
      ["Scan again", "r"], ["Options", "m"], ["Close dialog", "Esc"],
    ]),
    h("div", { class: "buttons" }, button("Done", () => done(null))),
  ]);
}

function keys(event) {
  if (!state.token || !state.summary || $("dialog").open || event.metaKey || event.ctrlKey || event.altKey ||
      event.target.closest("select,textarea,input:not([type=checkbox])")) return;
  const key = event.key;
  const trashView = state.view === "trash";
  const here = event.target.closest(".choose,.record");
  const listing = here || event.target === document.body || event.target === $("main");
  const moving = ["ArrowDown", "ArrowUp", "j", "k"].includes(key);
  const item = activeList?.items[activeList.index];
  if (event.repeat && !moving) {
    if (key === " " || key === "Enter") event.preventDefault();
    return;
  }
  if (/^[1-5]$/.test(key)) document.querySelectorAll("#tabs a")[Number(key) - 1].click();
  else if (key === "?") help();
  else if (key === "m") options();
  else if (key === "r") scan(false);
  else if (!listing && !(moving && event.target.closest(".topbar"))) return;
  else if (moving) {
    const step = key === "ArrowDown" || key === "j" ? 1 : -1;
    if (item) selectItem(Math.min(activeList.items.length - 1, Math.max(0, activeList.index + step)), true, event.repeat);
    else {
      const rows = [...document.querySelectorAll(".record")];
      const row = rows[Math.max(0, Math.min(rows.length - 1, rows.indexOf(here) + step))];
      row?.querySelector("input,button")?.focus();
    }
  } else if (state.view === "browse" && ["ArrowLeft", "Backspace"].includes(key)) up();
  else if (item && openable(item) && (key === "ArrowRight" || key === "Enter")) go(item.p);
  else if (item && key === " ") mark(item);
  else if (key === "d" && canDelete() && item && !locked(item)) review({ p: item.p, bytes: item.bytes });
  else if (trashView && canDelete() && (key === "d" || key === "D")) {
    const focused = state.summary.marked[[...document.querySelectorAll(".record")].indexOf(here)];
    const ids = key === "D" ? state.summary.marked.map((m) => m.id) : state.picked.size ? [...state.picked] : focused ? [focused.id] : [];
    if (ids.length) review({ ids });
  } else return;
  event.preventDefault();
}

const systemDark = matchMedia("(prefers-color-scheme: dark)");
systemDark.addEventListener("change", applyTheme);
window.addEventListener("storage", applyTheme);
window.addEventListener("pageshow", (event) => { if (event.persisted) applyTheme(); });
applyTheme();
$("scan").prepend(icon("scan"));
const scanLogo = document.querySelector("footer .scan-logo");
$("runner").firstElementChild.append(scanLogo.cloneNode(true));
$("options").append(icon("options"));
$("theme").addEventListener("click", () => {
  const dark = theme() === "dark" || (theme() === "auto" && systemDark.matches);
  localStorage.setItem("omg-theme", dark ? "light" : "dark");
  applyTheme();
});
$("help").addEventListener("click", help);
document.addEventListener("keydown", keys);
window.addEventListener("resize", revealSelection);
window.addEventListener("pagehide", () => {
  if (state.pendingReview) api("/api/delete/cancel", { fingerprint: state.pendingReview }).catch(() => {});
});
window.addEventListener("hashchange", () => (/^#[0-9a-f]{64}$/.test(location.hash) ? location.reload() : route()));
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && state.token && !state.polling) refresh();
});
$("scan").addEventListener("click", scan);
$("options").addEventListener("click", options);
$("scan-stop").addEventListener("click", () => act("/api/scan/cancel", {}));
signIn();
