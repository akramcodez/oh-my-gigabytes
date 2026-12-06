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
  const value = `${Math.max(0, Math.min(100, percent))}%`;
  if (state.entering && motion) requestAnimationFrame(() => requestAnimationFrame(() => { el.style.width = value; }));
  else el.style.width = value;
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
  const el = h("div", { class: error ? "toast error" : "toast" }, text);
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
  document.querySelector(".topbar-actions").hidden = true;
  $("tabs").hidden = true;
  $("progress").hidden = true;
  $("scanning").hidden = true;
  const main = $("main");
  main.className = "enter";
  main.replaceChildren(
    h("section", { class: "gate" },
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
  const view = location.hash.slice(1) || "overview";
  state.view = ["overview", "browse", "findings", "trash", "deleted"].includes(view) ? view : "overview";
  for (const a of document.querySelectorAll("#tabs a")) {
    if (a.dataset.view === state.view) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  }
  if (state.view === "browse" && !state.dir) {
    skeleton();
    openDir("");
  } else draw();
}

function skeleton() {
  const main = $("main");
  main.className = "";
  main.replaceChildren(h("div", { class: "list" }, [0, 1, 2, 3, 4, 5].map(() => h("div", { class: "skeleton" }))));
}

function draw() {
  const s = state.summary;
  if (!s) return;
  $("free").textContent = s.volume ? `${s.volume.free} free` : "";
  $("free").title = s.volume ? s.volume.label : "";
  $("n-findings").textContent = s.findings.length || "";
  $("n-trash").textContent = s.marked.length || "";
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
  }
  main.replaceChildren(...view.flat(Infinity).filter(Boolean));
  state.entering = false;
}

function empty(text, hint) {
  return h("div", { class: "empty" }, h("p", {}, text), hint ? h("small", {}, hint) : null);
}

function head(kicker, title, lead, ...buttons) {
  const shown = buttons.flat().filter(Boolean);
  return h("div", { class: "section-head" },
    h("div", {},
      kicker ? h("div", { class: "kicker" }, kicker) : null,
      h("h2", {}, title),
      lead ? h("p", { class: "section-lead" }, lead) : null),
    shown.length ? h("div", { class: "head-actions" }, shown) : null);
}

function section(...children) {
  return h("section", { class: "section" }, children);
}

function overview() {
  const s = state.summary;
  const out = [];
  const facts = s.scanned
    ? [h("b", {}, s.root), ` · scanned ${ago(s.scanned)} · ${s.entries.toLocaleString()} entries`, s.unreadable ? ` · ${s.unreadable} unreadable` : ""]
    : ["Not scanned yet"];
  const hero = h("section", { class: "hero" },
    h("p", { class: "eyebrow" }, facts),
    h("h1", {},
      s.volume ? `${s.volume.free} free. ` : "Your disk. ",
      h("em", {}, s.marked.length ? `${s.marked_size} ready to clear.` : s.scanned ? "Nothing waiting." : "Scan to start.")),
    h("p", { class: "lede" }, s.scanned
      ? "Add what you want gone to OMG Trash. Nothing moves until you delete it there."
      : "Press Scan. OMG reads sizes only, never file contents."));
  if (s.volume) {
    const cap = Math.max(1, s.volume.capacity);
    const used = h("span", { class: "used" });
    const pending = h("span", { class: "pending" });
    const usedPct = (100 * s.volume.used) / cap;
    const pendingBytes = s.marked.reduce((t, m) => t + (m.bytes || 0), 0);
    const pendingPct = pendingBytes ? Math.min(usedPct, Math.max(0.6, (100 * pendingBytes) / cap)) : 0;
    grow(used, usedPct);
    pending.style.left = `${usedPct - pendingPct}%`;
    grow(pending, pendingPct);
    hero.append(h("div", { class: "disk" },
      h("div", { class: "disk-bar", title: s.volume.label }, used, pending),
      h("div", { class: "disk-legend" },
        h("span", {}, h("i", { class: "key-used" }), `${Math.round(usedPct)}% used`),
        s.marked.length ? h("span", {}, h("i", { class: "key-pending" }), `${s.marked_size} in OMG Trash`) : null,
        h("span", {}, s.volume.label))));
  }
  out.push(hero);
  out.push(h("ul", { class: "facts" },
    fact(s.indexed, "scanned"),
    fact(s.marked_size, "in OMG Trash", s.marked.length ? "hot" : ""),
    fact(s.freed, "freed by OMG"),
    fact(s.trend || "none", "since last scan")));
  if (s.auto.on) out.push(h("p", { class: "notice" }, `Auto delete is on (${s.auto.period}). ${s.auto.next}`));
  if (s.findings.length) {
    out.push(section(
      head("Findings", ["Worth a look. ", h("em", {}, `${s.findings.length} found.`)], "Listing deletes nothing.",
        h("a", { href: "#findings", class: "button" }, "All findings")),
      grid(s.findings.slice(0, 6), findingCard)));
  }
  if (s.top.length) {
    out.push(section(
      head("Browse", "Largest folders.", null, h("a", { href: "#browse", class: "button" }, "Browse")),
      rows(s.top.slice(0, 8), (c) => dirRow(c, s.top[0].bytes))));
  }
  if (s.grew.length) {
    out.push(section(
      head("Trend", "Grew since last scan.", null),
      rows(s.grew, (g) => h("li", { class: "row" }, h("span"),
        h("div", { class: "name" }, h("strong", {}, g.path), g.new ? h("div", { class: "meta" }, h("span", { class: "tag brand" }, "new")) : null),
        h("span", { class: "size up" }, g.change), h("span", { class: "size" }, g.size)))));
  }
  return out;
}

function fact(value, text, extra) {
  return h("li", { class: extra || null }, h("strong", {}, value), h("span", {}, text));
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

function grid(items, make) {
  return stagger({ tag: "ul", class: "grid" }, items, make);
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

function inTrash(path) {
  return state.summary.marked.find((m) => m.path === path);
}

function trashToggle(item) {
  const marked = inTrash(item.path);
  return marked
    ? button("In OMG Trash", () => act("/api/trash/remove", { ids: [marked.id] }), "small ghost picked")
    : button("Add to Trash", () => act("/api/trash/add", { p: item.p, bytes: item.bytes }), "small");
}

function dirRow(child, max) {
  const mark = MARKS[child.mark];
  const open = child.dir ? () => openDir(child.p) : null;
  const bar = h("span", { class: "bar", "aria-hidden": "true" });
  grow(bar, max ? Math.max(0.6, (100 * child.bytes) / max) : 0);
  const locked = child.mark === "locked" || child.excluded;
  const tags = [
    child.excluded ? h("span", { class: "tag plain" }, "not scanned") : null,
    mark ? h("span", { class: `tag ${mark[0]}`, title: child.why || "" }, mark[1] || brief(child.why)) : null,
  ].filter(Boolean);
  return h("li", { class: open ? "row click" : "row", onclick: open },
    child.dir ? chevron() : h("span"),
    h("div", { class: "name" }, h("strong", {}, child.name), tags.length ? h("div", { class: "meta" }, tags) : null),
    h("span", { class: "size" }, child.size),
    locked ? h("span") : actions(trashToggle(child)),
    bar);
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

async function openDir(p, quiet) {
  try {
    state.dir = await api(`/api/dir?p=${p}`);
  } catch (error) {
    if (!quiet && !(error instanceof Gone)) toast(error.message, true);
    return;
  }
  if (state.view !== "browse") location.hash = "browse";
  else if (!quiet) draw();
}

function browse() {
  const d = state.dir;
  if (!d) return [empty("Loading.")];
  const max = d.children.reduce((m, c) => Math.max(m, c.bytes), 0);
  const here = d.crumbs[d.crumbs.length - 1];
  const crumbs = h("nav", { class: "crumbs", "aria-label": "Folder" },
    d.crumbs.map((c, i) => [i ? h("span", { "aria-hidden": "true" }, "/") : null, h("button", { type: "button", onclick: () => openDir(c.p) }, c.name)]));
  return [
    head(crumbs, here.name, d.total ? `${d.total.size} · ${d.total.files.toLocaleString()} files` : "Not scanned yet",
      d.p ? button("Up", () => openDir(d.crumbs[d.crumbs.length - 2].p)) : null),
    d.children.length ? rows(d.children, (c) => dirRow(c, max)) : empty("Empty folder."),
  ];
}

function label(text) {
  return text.replaceAll("_", " ");
}

function findingCard(f) {
  const locked = f.tier === "protected";
  return h("li", { title: f.detail || null },
    h("p", { class: locked ? "card-tag protected" : "card-tag" }, locked ? "protected" : label(f.category)),
    h("h3", {}, f.name),
    h("p", { class: "path" }, f.path),
    f.reason && f.reason !== f.name ? h("p", { class: "why" }, f.reason) : null,
    h("div", { class: "card-foot" }, h("span", { class: "size" }, f.size), locked ? null : trashToggle(f)));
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
    head("Findings", s.findings.length ? ["Worth a look. ", h("em", {}, `${s.findings.length} found.`)] : "Findings.",
      "Listing deletes nothing. Add what you want gone to OMG Trash."),
    categories.length > 1 ? h("div", { class: "filters" },
      chip("all", "All", s.findings.length), categories.map((c) => chip(c, label(c), counts.get(c)))) : null,
    shown.length ? grid(shown, findingCard) : empty(s.scanned ? "Nothing found." : "Scan first."),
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
  const out = [head("OMG Trash",
    s.marked.length ? [`${s.marked_size} `, h("em", {}, "ready to clear.")] : "Empty.",
    s.marked.length ? `${s.marked.length} item(s). Nothing moves until you delete.` : "Nothing moves until you delete.",
    s.marked.length ? button("Remove all", () => confirm("Remove everything from OMG Trash?", "Nothing is deleted. The items just leave the list.", "Remove all", () => act("/api/trash/remove", { ids: all }))) : null,
    s.marked.length && canDelete() ? button("Delete all…", () => review({ ids: all }), "danger") : null)];
  if (!s.marked.length) return [...out, empty("Nothing here.", "Add items from Findings or Browse.")];
  out.push(rows(s.marked, (m) => {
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
  }));
  const ids = [...state.picked];
  if (ids.length) {
    out.push(h("div", { class: "selectbar" },
      h("span", { class: "grow" }, h("b", {}, `${ids.length} selected`)),
      button("Clear", () => { state.picked.clear(); draw(); }, "small ghost"),
      button("Remove", () => act("/api/trash/remove", { ids }).then(() => state.picked.clear()), "small"),
      canDelete() ? button("Delete…", () => review({ ids }), "small danger") : null));
  }
  return out;
}

function deleted() {
  const s = state.summary;
  const top = head("Deleted", [`${s.freed} `, h("em", {}, "freed.")], `The log keeps ${s.deleted_days} days.`,
    s.deleted.length ? button("Clear log", () => confirm("Clear the deleted log?", "This only clears the list.", "Clear log", () => act("/api/deleted/forget", {}))) : null);
  if (!s.deleted.length) return [top, empty("Nothing deleted yet.")];
  return [top, rows(s.deleted, (d) => h("li", { class: "row" },
    h("span"),
    h("div", { class: "name" },
      h("strong", {}, d.path),
      h("div", { class: "meta" },
        h("span", {}, ago(d.at)),
        d.source === "auto" ? h("span", { class: "tag brand" }, "auto delete") : null)),
    h("span", { class: "size" }, d.size),
    actions(button("Forget", () => act("/api/deleted/forget", { ids: [d.id] }), "small ghost"))))];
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

async function options() {
  const s = state.summary;
  if (!s) return;
  const a = s.auto;
  const [trashField, autoTrash] = toggle("Add findings to OMG Trash on scan", null, s.auto_trash);
  const look = button(cap(theme()), (event) => {
    const next = THEMES[(THEMES.indexOf(theme()) + 1) % THEMES.length];
    localStorage.setItem("omg-theme", next);
    applyTheme();
    event.currentTarget.textContent = cap(next);
  }, "small");
  const choice = await dialog((done) => [
    h("h3", {}, "Options"),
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

async function poll() {
  if (state.polling) return;
  state.polling = true;
  $("scan").disabled = true;
  $("progress").hidden = false;
  $("scanning").hidden = false;
  $("progress-text").textContent = "Scanning";
  try {
    for (;;) {
      const job = await api("/api/scan");
      if (!job.running) {
        if (job.message) toast(job.message);
        break;
      }
      const pct = job.total ? Math.min(99, (100 * job.progress) / job.total) : 0;
      $("progress").classList.toggle("unknown", !job.total);
      $("progress-fill").style.width = `${pct}%`;
      $("progress-text").textContent = `Scanning · ${job.progress.toLocaleString()} entries${job.total ? ` · ${Math.round(pct)}%` : ""} · ${job.seconds}s`;
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  } catch (error) {
    if (!(error instanceof Gone)) toast(error.message, true);
  } finally {
    state.polling = false;
    $("scan").disabled = false;
    $("progress").hidden = true;
    $("progress").classList.remove("unknown");
    $("scanning").hidden = true;
    $("progress-fill").style.width = "0";
    await refresh();
  }
}

applyTheme();
window.addEventListener("hashchange", route);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && state.token && !state.polling) refresh();
});
$("scan").addEventListener("click", scan);
$("options").addEventListener("click", options);
$("scan-stop").addEventListener("click", () => act("/api/scan/cancel", {}));
signIn();
