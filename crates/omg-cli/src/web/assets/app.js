"use strict";

const $ = (id) => document.getElementById(id);
const state = { token: null, summary: null, dir: null, view: "overview", filter: "all", picked: new Set(), polling: false, drawn: "" };
const motion = !matchMedia("(prefers-reduced-motion: reduce)").matches;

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

function chevron() {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "chev");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M6 3.5 10.5 8 6 12.5");
  path.setAttribute("stroke-linecap", "round");
  path.setAttribute("stroke-linejoin", "round");
  svg.append(path);
  return svg;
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
  const el = h("div", { class: error ? "toast error" : "toast", role: error ? "alert" : null }, text);
  $("toasts").append(el);
  setTimeout(() => {
    el.classList.add("out");
    setTimeout(() => el.remove(), 260);
  }, error ? 8000 : 4500);
}

class Gone extends Error {}

async function api(path, body) {
  const headers = { Authorization: `Bearer ${state.token}` };
  const init = { headers, cache: "no-store" };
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
  document.querySelector(".side").hidden = true;
  document.querySelector(".topbar").hidden = true;
  $("scanning").hidden = true;
  const main = $("main");
  main.className = "enter";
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
    history.replaceState(null, "", "#overview");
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
  route();
  await refresh();
  const scan = await api("/api/scan").catch(() => null);
  if (scan && scan.running) poll();
  else if (scan && scan.other) toast("Another scan is running.");
  setTimeout(checkUpdate, 1500);
}

async function refresh() {
  try {
    state.summary = await api("/api/summary");
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
    return;
  }
  for (const notice of state.summary.notices || []) toast(notice);
  const valid = new Set(state.summary.marked.map((m) => m.id));
  for (const id of state.picked) if (!valid.has(id)) state.picked.delete(id);
  if (state.view === "browse" && state.dir) await openDir(state.dir.p, true);
  draw();
}

function route() {
  const [view, p = ""] = location.hash.slice(1).split("/");
  state.view = ["overview", "browse", "findings", "trash", "deleted"].includes(view) ? view : "overview";
  for (const a of document.querySelectorAll("#tabs a")) {
    if (a.dataset.view === state.view) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  }
  if (state.view === "browse" && (!state.dir || state.dir.p !== p)) {
    if (!state.dir) skeleton();
    openDir(p);
  } else draw();
}

function skeleton() {
  const main = $("main");
  main.className = "";
  main.replaceChildren(h("div", { class: "panel" }, [0, 1, 2, 3, 4, 5].map(() => h("div", { class: "skeleton" }))));
}

function usedPercent(s) {
  return s.volume ? (100 * s.volume.used) / Math.max(1, s.volume.capacity) : 0;
}

function draw() {
  const s = state.summary;
  if (!s) return;
  $("n-findings").textContent = s.findings.length || "";
  $("n-trash").textContent = s.marked.length || "";
  $("where").replaceChildren(...[
    s.scanned ? h("strong", {}, s.root) : h("strong", {}, "Not scanned yet"),
    s.scanned ? h("span", {}, `scanned ${ago(s.scanned)}`) : null,
    s.scanned ? h("span", { class: "wide" }, `${s.entries.toLocaleString()} entries`) : null,
    s.unreadable ? h("span", { class: "wide" }, `${s.unreadable} unreadable`) : null].filter(Boolean));
  const disk = $("side-disk");
  if (s.volume) {
    const pct = usedPercent(s);
    const lit = s.volume.used > 0 ? Math.max(1, Math.round((pct / 100) * 32)) : 0;
    const ticks = h("div", { class: "ticks", title: s.volume.label },
      ...Array.from({ length: 32 }, (_, i) => h("i", { class: i < lit ? "on" : "" })));
    disk.replaceChildren(
      h("div", { class: "side-disk-head" }, h("b", {}, s.volume.free), h("span", {}, "free")),
      ticks,
      h("small", {}, `${Math.round(pct)}% used of ${bytesText(s.volume.capacity)}`));
  } else disk.replaceChildren();
  const key = state.view === "browse" && state.dir ? `browse:${state.dir.p}` : state.view;
  state.entering = key !== state.drawn;
  state.drawn = key;
  const main = $("main");
  const view = { overview, browse, findings, trash, deleted }[state.view]();
  if (state.entering) {
    main.className = "";
    void main.offsetWidth;
    main.className = "enter";
    window.scrollTo({ top: 0 });
  } else main.className = "";
  main.replaceChildren(...view.flat(Infinity).filter(Boolean));
  state.entering = false;
}

function empty(text, hint) {
  return h("div", { class: "empty" }, h("p", {}, text), hint ? h("small", {}, hint) : null);
}

function page(kicker, title, lead, ...buttons) {
  const shown = buttons.flat().filter(Boolean);
  return h("div", { class: "page-head" },
    h("div", {},
      h("div", { class: "kicker" }, kicker),
      h("h1", {}, title),
      lead ? h("p", { class: "lead" }, lead) : null),
    shown.length ? h("div", { class: "head-actions" }, shown) : null);
}

function panel(title, extra, ...children) {
  const el = h("section", { class: `panel ${extra.class || ""}`.trim() },
    h("header", { class: "panel-head" },
      h("h2", {}, title),
      extra.note ? h("span", { class: "panel-note" }, extra.note) : null,
      extra.action || null),
    children);
  return el;
}

function link(text, href) {
  return h("a", { class: "button small", href }, text);
}

function stat(name, value, sub, pill, i, hot) {
  const el = h("article", { class: hot ? "stat hot" : "stat" },
    h("div", { class: "stat-top" }, h("span", {}, name), pill ? h("span", { class: `pill ${pill[1] || ""}`.trim() }, pill[0]) : null),
    h("strong", {}, value),
    h("small", {}, sub));
  el.style.setProperty("--i", i);
  return el;
}

function growth(trend) {
  const down = trend.startsWith("−");
  return h("span", { class: down ? "delta good" : "delta warn" }, `${down ? "↓" : "↑"} ${trend.slice(1)}`, h("span", {}, " in 30 days"));
}

function diskMap(s) {
  const v = s.volume;
  const trash = s.marked.reduce((t, m) => t + (m.bytes || 0), 0);
  const clear = s.findings.filter((f) => f.tier !== "protected" && !inTrash(f)).reduce((t, f) => t + (f.bytes || 0), 0);
  const scanned = Math.max(0, (s.indexed_bytes || 0) - trash - clear);
  const outside = v ? Math.max(0, v.used - trash - clear - scanned) : 0;
  const free = v ? Math.max(0, v.capacity - v.used) : 0;
  const parts = [
    ["trash", "OMG Trash", trash],
    ["clear", "can clear", clear],
    ["scanned", "rest of scan", scanned],
    ["outside", "not scanned", outside],
    ["free", "free", free],
  ].filter((p) => p[2] > 0);
  const total = Math.max(1, parts.reduce((t, p) => t + p[2], 0));
  const usedShare = v ? Math.min(100, (100 * v.used) / Math.max(1, v.capacity)) : 100;
  const usedPart = h("div", { class: "dm-used" });
  usedPart.style.setProperty("--w", `${usedShare}%`);
  const bar = h("div", { class: "dm-bar" }, usedPart);
  const ns = "http://www.w3.org/2000/svg";
  const leads = document.createElementNS(ns, "svg");
  leads.setAttribute("class", "dm-leads");
  leads.setAttribute("aria-hidden", "true");
  const notes = h("div", { class: "dm-notes" }, leads);
  const placed = [];
  for (const [kind, name, bytes] of parts) {
    const seg = h("span", { class: kind, title: `${name}: ${bytesText(bytes)}` });
    seg.style.setProperty("flex-grow", bytes);
    (kind === "free" ? bar : usedPart).append(seg);
    const note = h("div", { class: `dm-note ${kind}` }, h("b", {}, bytesText(bytes)), h("span", {}, `${name} · ${share(bytes, total)}`));
    const path = document.createElementNS(ns, "path");
    leads.append(path);
    notes.append(note);
    placed.push({ seg, note, path });
  }
  new ResizeObserver(() => layoutNotes(notes, leads, placed)).observe(notes);
  const ruler = h("div", { class: "dm-ruler" }, h("div", { class: "dm-dim used" }), h("div", { class: "dm-dim free" }));
  ruler.firstChild.style.setProperty("--w", `${usedShare}%`);
  const dims = h("div", { class: "dm-dims" },
    h("span", {}, "used ", h("b", {}, v ? bytesText(v.used) : "unknown")),
    h("span", {}, "free ", h("b", {}, v ? v.free : "unknown")));
  const head = h("div", { class: "dm-head" },
    h("div", { class: "dm-fig" }, h("small", {}, "Free space"), h("strong", {}, v ? v.free : "unknown"), h("span", {}, v ? v.label : "volume unknown")),
    h("div", { class: "dm-fig hot" }, h("small", {}, "OMG Trash"), h("strong", {}, s.marked_size), h("span", {}, `${s.marked.length} item(s) waiting`)),
    h("div", { class: "dm-fig" }, h("small", {}, "Can clear"), h("strong", {}, bytesText(clear)), h("span", {}, "found, not yet in OMG Trash")));
  return panel("Disk", { note: v ? `${bytesText(v.capacity)} capacity` : null, class: "diskmap" },
    head, h("div", { class: "dm-plot" }, v ? dims : null, v ? ruler : null, bar, notes));
}

function layoutNotes(notes, leads, placed) {
  const width = notes.clientWidth;
  const gap = 22;
  const wide = width >= 520 && placed.reduce((t, p) => t + p.note.offsetWidth + gap, 0) <= width;
  notes.classList.toggle("stack", !wide);
  if (!wide) return;
  const band = 22;
  let end = -gap;
  const origin = notes.getBoundingClientRect().left;
  for (const p of placed) {
    const box = p.seg.getBoundingClientRect();
    p.mid = box.left - origin + box.width / 2;
    p.w = p.note.offsetWidth;
    p.x = Math.max(p.mid, end + gap);
    end = p.x + p.w;
  }
  let limit = width;
  for (const p of [...placed].reverse()) {
    p.x = Math.max(0, Math.min(p.x, limit - p.w));
    limit = p.x - gap;
  }
  const right = placed.filter((p) => p.x >= p.mid);
  const left = placed.filter((p) => p.x < p.mid);
  const turn = (list, i, rising) => 4 + (band - 10) * (rising ? i : list.length - 1 - i) / Math.max(1, list.length - 1);
  leads.setAttribute("viewBox", `0 0 ${width} ${band}`);
  for (const p of placed) {
    const list = p.x >= p.mid ? right : left;
    const depth = turn(list, list.indexOf(p), list === left);
    const x = Math.round(p.x) + 0.5;
    const mid = Math.round(p.mid) + 0.5;
    p.path.setAttribute("d", Math.abs(x - mid) < 2 ? `M${x} 0V${band}` : `M${mid} 0V${depth}H${x}V${band}`);
    p.note.style.setProperty("left", `${p.x}px`);
  }
}

function overview() {
  const s = state.summary;
  const out = [];
  const used = usedPercent(s);
  const v = s.volume;
  out.push(page([s.marked.length ? "Ready to clear" : "", s.scanned ? `scanned ${ago(s.scanned)}` : "Not scanned yet"].filter(Boolean).join(" · "),
    s.marked.length ? s.marked_size : s.scanned ? "Your disk, explained." : "Scan to start.",
    s.scanned ? "Add what you want gone to OMG Trash. Nothing moves until you delete it there." : "Press Scan. OMG reads sizes only, never file contents."));
  const shownFindings = s.findings.reduce((t, f) => t + (f.bytes || 0), 0);
  out.push(diskMap(s));
  out.push(h("div", { class: "stats" },
    stat("Findings", String(s.findings.length), shownFindings ? `about ${bytesText(shownFindings)} listed` : "nothing listed", null, 0),
    stat("Disk used", v ? `${Math.round(used)}%` : "unknown", v ? v.label : "volume unknown", null, 1),
    stat("Scanned", s.indexed, s.trend ? growth(s.trend) : s.scanned ? `scanned ${ago(s.scanned)}` : "not scanned yet", null, 2),
    stat("Freed by OMG", s.freed, "deleted through OMG", null, 3)));
  if (s.auto.on) out.push(h("p", { class: "notice" }, h("b", {}, "Auto delete is on"), ` (${s.auto.period}). ${s.auto.next}`));
  const row = h("div", { class: "row-2" });
  if (s.top.length) row.append(spacePanel(s));
  if (s.scanned) row.append(clearPanel(s));
  if (row.children.length) out.push(row);
  const lists = h("div", { class: "row-2 even" });
  lists.append(panel("Findings", { note: s.findings.length ? `${s.findings.length} found` : null, action: s.findings.length ? link("View all", "#findings") : null },
    s.findings.length ? rows(s.findings.slice(0, 5), findingRow) : empty(s.scanned ? "Nothing found." : "Scan first.")));
  if (s.grew.length) {
    lists.append(panel("Grew since last scan", { action: link("Browse", "#browse") },
      rows(s.grew.slice(0, 5), (g) => h("li", { class: "row" },
        h("span", { class: "dot warn" }),
        h("div", { class: "name" }, h("strong", {}, g.path), h("div", { class: "meta" }, g.new ? h("span", { class: "tag brand" }, "new") : h("span", {}, "grew"))),
        h("span", { class: "size" }, h("b", { class: "up" }, g.change), h("small", {}, g.size))))));
  } else {
    lists.append(panel("OMG Trash", { note: s.marked.length ? s.marked_size : null, action: link("Open", "#trash") },
      s.marked.length ? rows(s.marked.slice(0, 5), (m) => h("li", { class: "row" },
        h("span", { class: "dot brand" }),
        h("div", { class: "name" }, h("strong", {}, m.path), h("div", { class: "meta" }, h("span", {}, `added ${ago(m.added)}`))),
        h("span", { class: "size" }, m.size))) : empty("Nothing here.", "Add items from Findings or Browse.")));
  }
  out.push(lists);
  return out;
}

const UNITS = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
function bytesText(n) {
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) { n /= 1024; i++; }
  return `${n.toFixed(i ? 2 : 0)} ${UNITS[i]}`;
}

function share(n, total) {
  const p = (100 * n) / Math.max(1, total);
  return p >= 10 ? `${Math.round(p)}%` : `${p.toFixed(1)}%`;
}

function meterBar(parts) {
  const el = h("div", { class: "split", "aria-hidden": "true" });
  for (const [kind, percent, title] of parts) {
    if (percent <= 0) continue;
    const seg = h("span", { class: kind, title: title || null });
    grow(seg, percent);
    el.append(seg);
  }
  return el;
}

function spacePanel(s) {
  const total = Math.max(s.indexed_bytes || 0, s.top.reduce((t, c) => t + c.bytes, 0));
  const top = s.top.slice(0, 8);
  const max = Math.max(1, top[0].bytes);
  const rest = total - top.slice(0, 6).reduce((t, c) => t + c.bytes, 0);
  const parts = top.slice(0, 6).map((c, i) => [inTrash(c) ? "trash" : `tone${i}`, (100 * c.bytes) / total, `${c.name}: ${c.size}`]);
  if (rest > 0) parts.push(["rest", (100 * rest) / total, `everything else: ${bytesText(rest)}`]);
  const list = rows(top, (c) => {
    const fill = h("span");
    grow(fill, (100 * c.bytes) / max);
    return h("li", { class: c.dir ? "row bar-row click" : "row bar-row", onclick: c.dir ? () => go(c.p) : null },
      h("span", { class: "bar-name" }, h("strong", {}, c.name), inTrash(c) ? h("span", { class: "tag brand" }, "in OMG Trash") : null),
      h("span", { class: inTrash(c) ? "hbar trash" : "hbar" }, fill),
      h("span", { class: "size" }, c.size),
      h("span", { class: "share" }, share(c.bytes, total)));
  });
  return panel("Where the space goes", { note: `${s.indexed} scanned`, action: link("Browse", "#browse"), class: "space" },
    meterBar(parts), list);
}

function clearPanel(s) {
  const groups = new Map();
  for (const f of s.findings) {
    if (f.tier === "protected") continue;
    const g = groups.get(f.category) || { bytes: 0, n: 0, trash: 0 };
    g.bytes += f.bytes || 0;
    g.n += 1;
    if (inTrash(f)) g.trash += f.bytes || 0;
    groups.set(f.category, g);
  }
  const sorted = [...groups.entries()].sort((a, b) => b[1].bytes - a[1].bytes).slice(0, 8);
  const total = sorted.reduce((t, [, g]) => t + g.bytes, 0);
  const max = Math.max(1, sorted.length ? sorted[0][1].bytes : 1);
  const body = sorted.length
    ? [
      h("div", { class: "big" }, h("strong", {}, bytesText(total)), h("span", {}, `in ${s.findings.length} finding(s), ${s.marked_size} already in OMG Trash`)),
      rows(sorted, ([category, g]) => {
        const all = h("span");
        const marked = h("span", { class: "in" });
        grow(all, (100 * g.bytes) / max);
        grow(marked, (100 * g.trash) / Math.max(1, g.bytes));
        all.append(marked);
        return h("li", { class: "row bar-row click", onclick: () => { state.filter = category; location.hash = "findings"; } },
          h("span", { class: "bar-name" }, h("strong", {}, label(category)), h("small", {}, `${g.n}`)),
          h("span", { class: "hbar stacked" }, all),
          h("span", { class: "size" }, bytesText(g.bytes)),
          h("span", { class: "share" }, share(g.bytes, total)));
      }),
      h("div", { class: "legend" }, h("span", {}, h("i", { class: "used" }), "found"), h("span", {}, h("i", { class: "trash" }), "in OMG Trash")),
    ]
    : empty(s.scanned ? "Nothing to clear." : "Scan first.");
  return panel("What you can clear", { note: "by kind", action: s.findings.length ? link("Findings", "#findings") : null, class: "clear" }, body);
}

function stagger(list, items, make) {
  return h(list.tag, { class: list.class }, items.map((item, i) => {
    const el = make(item, i);
    el.style.setProperty("--i", Math.min(i, 14));
    return el;
  }));
}

function rows(items, make) {
  return stagger({ tag: "ul", class: "list" }, items, make);
}

const MARKS = {
  deletable: ["good", "deletable"],
  regenerable: ["good", "rebuilds"],
  warn: ["warn", null],
  locked: ["plain", "protected"],
};

function canDelete() {
  return state.summary && state.summary.delete_available;
}

function actions(...buttons) {
  return h("div", { class: "row-actions" }, buttons);
}

function inTrash(item) {
  return state.summary.marked.find((m) => m.p === item.p);
}

function trashToggle(item) {
  const marked = inTrash(item);
  return marked
    ? button("In OMG Trash", () => act("/api/trash/remove", { ids: [marked.id] }), "small ghost picked")
    : button("Add to Trash", () => act("/api/trash/add", { p: item.p, bytes: item.bytes }), "small");
}

function dirRow(child, max) {
  const mark = MARKS[child.mark];
  const open = child.dir ? () => go(child.p) : null;
  const fill = h("span");
  const bar = h("span", { class: "bar", "aria-hidden": "true" }, fill);
  grow(fill, max ? Math.max(0.6, (100 * child.bytes) / max) : 0);
  const locked = child.mark === "locked" || child.excluded;
  const tags = [
    child.excluded ? h("span", { class: "tag plain" }, "not scanned") : null,
    mark ? h("span", { class: `tag ${mark[0]}`, title: child.why || "" }, mark[1] || brief(child.why)) : null,
  ].filter(Boolean);
  return h("li", { class: open ? "row click" : "row", onclick: open },
    child.dir ? chevron() : h("span"),
    h("div", { class: "name" }, h("strong", {}, child.name), h("div", { class: "meta" }, tags, bar)),
    h("span", { class: "size" }, child.size),
    locked ? h("span", { class: "row-actions" }) : actions(trashToggle(child)));
}

function brief(text) {
  if (!text) return "";
  const cut = text.split(/[.;(]/)[0].trim();
  return cut.length > 40 ? `${cut.slice(0, 39)}…` : cut;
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

function go(p) {
  const hash = p ? `#browse/${p}` : "#browse";
  if (location.hash === hash) openDir(p);
  else location.hash = hash;
}

async function openDir(p, quiet) {
  try {
    state.dir = await api(`/api/dir?p=${p}`);
  } catch (error) {
    if (!quiet && !(error instanceof Gone)) toast(error.message, true);
    if (p && !quiet) location.replace("#browse");
    return;
  }
  document.querySelector('#tabs a[data-view="browse"]').href = p ? `#browse/${p}` : "#browse";
  if (!quiet) draw();
}

function browse() {
  const d = state.dir;
  if (!d) return [empty("Loading.")];
  const max = d.children.reduce((m, c) => Math.max(m, c.bytes), 0);
  const here = d.crumbs[d.crumbs.length - 1];
  const crumbs = h("nav", { class: "crumbs", "aria-label": "Folder" },
    d.crumbs.map((c, i) => [i ? h("span", { "aria-hidden": "true" }, "/") : null, h("button", { type: "button", onclick: () => go(c.p) }, c.name)]));
  return [
    page("Browse", here.name, d.total ? `${d.total.size} in ${d.total.files.toLocaleString()} ${d.total.files === 1 ? "file" : "files"}` : "Not scanned yet",
      d.p ? button("Up", () => go(d.crumbs[d.crumbs.length - 2].p)) : null),
    panel(crumbs, { note: `${d.children.length} item(s)` },
      d.children.length ? rows(d.children, (c) => dirRow(c, max)) : empty("Empty folder.")),
  ];
}

function label(text) {
  return text.replaceAll("_", " ");
}

function findingRow(f) {
  const locked = f.tier === "protected";
  return h("li", { class: "row", title: f.detail || null },
    h("span", { class: locked ? "dot" : "dot good" }),
    h("div", { class: "name" },
      h("strong", {}, f.name),
      h("div", { class: "meta" },
        h("span", { class: locked ? "tag plain" : "tag brand" }, locked ? "protected" : label(f.category)),
        h("span", { class: "path" }, f.path))),
    h("span", { class: "size" }, f.size),
    locked ? h("span", { class: "row-actions" }) : actions(trashToggle(f)));
}

function findings() {
  const s = state.summary;
  const counts = new Map();
  for (const f of s.findings) counts.set(f.category, (counts.get(f.category) || 0) + 1);
  const categories = [...counts.keys()];
  if (state.filter !== "all" && !categories.includes(state.filter)) state.filter = "all";
  const shown = s.findings.filter((f) => state.filter === "all" || f.category === state.filter);
  const chip = (value, text, n) => h("button", {
    type: "button",
    class: "chip",
    "aria-pressed": String(state.filter === value),
    onclick: () => { state.filter = value; state.drawn = ""; draw(); },
  }, text, h("small", {}, n));
  return [
    page(s.findings.length ? "Findings · worth a look" : "Findings", s.findings.length ? `${s.findings.length} found.` : "Findings.",
      "Listing deletes nothing. Add what you want gone to OMG Trash."),
    panel(categories.length > 1 ? h("div", { class: "chips" }, chip("all", "All", s.findings.length), categories.map((c) => chip(c, label(c), counts.get(c)))) : "All findings",
      { class: "filters" },
      shown.length ? rows(shown, findingRow) : empty(s.scanned ? "Nothing found." : "Scan first.")),
  ];
}

function confirm(title, text, yes, then) {
  dialog((done) => [
    h("h3", {}, title),
    h("p", {}, text),
    h("div", { class: "buttons" }, button("Cancel", () => done(false), "ghost"), button(yes, () => done(true), "primary")),
  ]).then((ok) => ok && then());
}

function trash() {
  const s = state.summary;
  const all = s.marked.map((m) => m.id);
  const out = [page(s.marked.length ? "OMG Trash · ready to clear" : "OMG Trash",
    s.marked.length ? s.marked_size : "Empty.",
    "Nothing moves until you delete.",
    s.marked.length ? button("Remove all", () => confirm("Remove everything from OMG Trash?", "Nothing is deleted. The items just leave the list.", "Remove all", () => act("/api/trash/remove", { ids: all }))) : null,
    s.marked.length && canDelete() ? button("Delete all…", () => review({ ids: all }), "danger") : null)];
  if (!s.marked.length) return [...out, panel("Items", {}, empty("Nothing here.", "Add items from Findings or Browse."))];
  out.push(panel("Items", { note: `${s.marked.length} item(s)` }, rows(s.marked, (m) => {
    const picked = state.picked.has(m.id);
    const toggle = () => {
      if (state.picked.has(m.id)) state.picked.delete(m.id);
      else state.picked.add(m.id);
      draw();
    };
    return h("li", { class: picked ? "row click picked" : "row click", onclick: toggle },
      h("input", {
        type: "checkbox",
        class: "check",
        "aria-label": `Select ${m.path}`,
        checked: picked,
        onclick: (event) => event.stopPropagation(),
        onchange: toggle,
      }),
      h("div", { class: "name" },
        h("strong", {}, m.path),
        h("div", { class: "meta" },
          m.standing ? h("span", { class: `tag ${m.hold ? "plain" : "brand"}` }, m.standing) : null,
          m.warning ? h("span", { class: "tag warn", title: m.warning }, brief(m.warning)) : null,
          h("span", {}, `added ${ago(m.added)}${m.source === "auto" ? " by scan" : ""}`))),
      h("span", { class: "size" }, m.size),
      actions(
        s.auto.on ? button(m.hold ? "Release" : "Keep", () => act("/api/trash/hold", { id: m.id, keep: !m.hold }), "small ghost") : null,
        button("Remove", () => act("/api/trash/remove", { ids: [m.id] }), "small ghost")));
  })));
  const ids = [...state.picked];
  if (ids.length) {
    out.push(h("div", { class: document.querySelector(".selectbar") ? "selectbar" : "selectbar fresh" },
      h("span", { class: "grow" }, h("b", {}, `${ids.length} selected`)),
      button("Clear", () => { state.picked.clear(); draw(); }, "small ghost"),
      button("Remove", () => act("/api/trash/remove", { ids }).then(() => state.picked.clear()), "small"),
      canDelete() ? button("Delete…", () => review({ ids }), "small danger") : null));
  }
  return out;
}

function deleted() {
  const s = state.summary;
  const top = page("Deleted · freed", s.freed, `The log keeps ${s.deleted_days} days.`,
    s.deleted.length ? button("Clear log", () => confirm("Clear the deleted log?", "This only clears the list.", "Clear log", () => act("/api/deleted/forget", {}))) : null);
  if (!s.deleted.length) return [top, panel("Log", {}, empty("Nothing deleted yet."))];
  return [top, panel("Log", { note: `${s.deleted.length} item(s)` }, rows(s.deleted, (d) => h("li", { class: "row" },
    h("span", { class: d.source === "auto" ? "dot brand" : "dot good" }),
    h("div", { class: "name" },
      h("strong", {}, d.path),
      h("div", { class: "meta" },
        h("span", {}, ago(d.at)),
        d.source === "auto" ? h("span", { class: "tag brand" }, "auto delete") : null)),
    h("span", { class: "size" }, d.size),
    actions(button("Forget", () => act("/api/deleted/forget", { ids: [d.id] }), "small ghost")))))];
}

function dialog(build) {
  const el = $("dialog");
  const form = $("dialog-body");
  return new Promise((resolve) => {
    let result = null;
    const done = (value) => { result = value; el.close(); };
    form.replaceChildren(...build(done).flat().filter(Boolean));
    el.addEventListener("close", () => resolve(result), { once: true });
    el.showModal();
  });
}

function list(items) {
  return h("ul", {}, items.map(([a, b]) => h("li", {}, h("span", { title: a }, a), h("span", {}, b || ""))));
}

async function review(body) {
  let plan;
  try {
    plan = await api("/api/delete/prepare", body);
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
    return refresh();
  }
  for (;;) {
    if (plan.whole_refused) {
      const choice = await dialog((done) => [
        h("h3", {}, "Cannot delete this whole"),
        h("p", {}, "It holds protected items."),
        list(plan.skipped.slice(0, 6).map((s) => [s.path, s.why])),
        h("div", { class: "buttons" },
          button("Cancel", () => done(null), "ghost"),
          plan.keepable ? button("Delete all but protected…", () => done("keep"), "primary") : null),
      ]);
      if (choice !== "keep") return cancel(plan);
      try {
        plan = await api("/api/delete/keeping", { fingerprint: plan.fingerprint });
      } catch (error) {
        toast(error.message, true);
        return refresh();
      }
      continue;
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
      h("p", {}, "This cannot be undone."),
      list(plan.items.slice(0, 50).map((i) => [i.path, i.size])),
      plan.items.some((i) => i.warning) ? h("p", { class: "warnline" }, plan.items.find((i) => i.warning).warning) : null,
      plan.kept ? h("p", {}, `Keeps ${plan.kept} protected item(s), e.g. ${plan.kept_example}`) : null,
      plan.with_protected ? h("p", { class: "warnline" }, `These ${plan.protected_count} protected file(s) inside go with it:`) : null,
      plan.with_protected ? list(plan.protected.map((p) => [p, ""])) : null,
      plan.skipped.length ? h("p", { class: "warnline" }, `${plan.skipped.length} skipped: ${plan.skipped[0].why}`) : null,
      h("div", { class: "buttons" },
        button("Cancel", () => done(false), "ghost"),
        button("Yes, delete permanently", () => done(true), "danger")),
    ]);
    if (!yes) return cancel(plan);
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
  return localStorage.getItem("omg-theme") || "auto";
}

function applyTheme() {
  const value = theme();
  if (value === "auto") document.documentElement.removeAttribute("data-theme");
  else document.documentElement.dataset.theme = value;
  document.querySelector('link[rel="icon"]').href = value === "auto" ? "/icon.svg" : `/icon-${value}.svg`;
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
      field("Theme", null, look),
      s.delete_available ? field("Auto delete", a.on ? `On, after ${a.period}` : "Off",
        button(a.on ? "Change…" : "Turn on…", () => done("auto"), "small")) : null),
    h("div", { class: "buttons" },
      button("Full rescan", () => done("full"), "ghost"),
      s.delete_available ? button("Clean Docker…", () => done("docker"), "ghost") : null,
      h("span", { class: "spacer" }),
      button("Done", () => done("save"))),
  ]);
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
  const [riskyField, risky] = toggle("Include risky items", "Repositories, app data, toolchains", a.risky);
  const choice = await dialog((done) => [
    h("h3", {}, a.on ? "Auto delete is on" : "Turn on auto delete?"),
    h("p", {}, a.on ? a.next : "Items that stay in OMG Trash for the whole period, unchanged, are deleted permanently without asking."),
    h("div", { class: "group" }, field("Period", null, period), powerField, a.on ? null : riskyField),
    h("div", { class: "buttons" },
      a.on ? button("Turn off", () => done("off"), "ghost") : button("Cancel", () => done(null), "ghost"),
      h("span", { class: "spacer" }),
      a.on ? button("Save", () => done("save")) : button("Turn on", () => done("on"), "danger")),
  ]);
  const days = Number(period.value);
  if (choice === "off") await act("/api/auto/off", {});
  if (choice === "save" && (days !== a.days || plugged.checked !== a.plugged_in_only)) {
    await act("/api/auto/tune", { days, plugged_in_only: plugged.checked, narrow: false });
  }
  if (choice === "on") await act("/api/auto/on", { days, risky: risky.checked, plugged_in_only: plugged.checked });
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
    list(d.items.slice(0, 50).map((i) => [`${i.kind} ${i.name}`, i.size])),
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

function scanView() {
  const shown = { pct: 0, count: 0 };
  const goal = { pct: 0, count: 0, total: 0, rate: 0, since: performance.now(), seconds: 0 };
  const fill = $("progress-fill");
  const text = {};
  let frame = 0;
  let last = performance.now();
  const put = (id, value) => {
    if (text[id] !== value) { text[id] = value; $(id).textContent = value; }
  };
  const tick = (now = performance.now()) => {
    const k = motion ? 1 - Math.exp(-(now - last) / 220) : 1;
    last = now;
    shown.pct += (goal.pct - shown.pct) * k;
    shown.count += (goal.count - shown.count) * k;
    fill.style.transform = goal.total ? `scaleX(${shown.pct / 100})` : "";
    put("scan-count", Math.round(shown.count).toLocaleString());
    put("scan-pct", goal.total ? `${Math.round(shown.pct)}%` : "");
    put("scan-rate", goal.rate ? `${goal.rate.toLocaleString()}/s` : "");
    put("scan-time", clock(goal.seconds + (performance.now() - goal.since) / 1000));
    frame = requestAnimationFrame(tick);
  };
  return {
    start() {
      const bar = $("scanning");
      bar.classList.remove("leaving");
      bar.hidden = false;
      $("progress").hidden = false;
      fill.style.transform = "scaleX(0)";
      frame = requestAnimationFrame(tick);
    },
    update(job) {
      goal.total = job.total || 0;
      goal.pct = job.finishing ? 99 : goal.total ? Math.min(99, (100 * job.progress) / goal.total) : 0;
      goal.count = job.progress;
      goal.rate = job.seconds && !job.finishing ? Math.round(job.progress / job.seconds) : 0;
      put("scan-word", job.finishing ? "Finishing" : "Scanning");
      goal.seconds = job.seconds;
      goal.since = performance.now();
      $("progress").classList.toggle("unknown", !goal.total);
    },
    async stop() {
      $("progress").classList.remove("unknown");
      goal.pct = 100;
      goal.total = goal.total || 1;
      await new Promise((resolve) => setTimeout(resolve, motion ? 360 : 0));
      cancelAnimationFrame(frame);
      const bar = $("scanning");
      bar.classList.add("leaving");
      $("progress").classList.add("leaving");
      await new Promise((resolve) => setTimeout(resolve, motion ? 260 : 0));
      bar.hidden = true;
      $("progress").hidden = true;
      $("progress").classList.remove("leaving");
      fill.style.transform = "scaleX(0)";
    },
  };
}

async function poll() {
  if (state.polling) return;
  state.polling = true;
  $("scan").disabled = true;
  const view = scanView();
  view.start();
  try {
    for (;;) {
      const job = await api("/api/scan");
      if (!job.running) {
        if (job.message) toast(job.message);
        break;
      }
      view.update(job);
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
  } finally {
    await view.stop();
    state.polling = false;
    $("scan").disabled = false;
    await refresh();
  }
}

applyTheme();
window.addEventListener("hashchange", () => (/^#[0-9a-f]{64}$/.test(location.hash) ? location.reload() : route()));
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && state.token && !state.polling) refresh();
});
$("scan").addEventListener("click", scan);
$("options").addEventListener("click", options);
$("scan-stop").addEventListener("click", () => act("/api/scan/cancel", {}));
signIn();
