"use strict";

const $ = (id) => document.getElementById(id);
const state = { token: null, summary: null, dir: null, view: "overview", filter: "all", picked: new Set(), polling: false };

function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs || {})) {
    if (value === false || value == null) continue;
    if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
    else if (key === "class") el.className = value;
    else el.setAttribute(key, value === true ? "" : value);
  }
  for (const child of children.flat()) {
    if (child == null || child === false) continue;
    el.append(child instanceof Node ? child : String(child));
  }
  return el;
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
  setTimeout(() => el.remove(), error ? 9000 : 6000);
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
    gate("This page is signed out.");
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
  $("main").replaceChildren(
    h("div", { class: "gate" },
      h("h1", {}, text),
      h("p", { class: "sub" }, "Run ", h("code", {}, "omg web"), " in a terminal for a new link.")),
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
    else return gate(data.error || "This link was used.");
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
  if (state.view === "browse" && !state.dir) openDir("");
  else draw();
}

function draw() {
  const s = state.summary;
  if (!s) return;
  const gauge = $("gauge");
  gauge.hidden = !s.volume;
  if (s.volume) {
    $("gauge-fill").style.width = `${Math.min(100, (100 * s.volume.used) / Math.max(1, s.volume.capacity))}%`;
    $("gauge-text").textContent = `${s.volume.free} free`;
    gauge.title = s.volume.label;
  }
  $("n-findings").textContent = s.findings.length || "";
  $("n-trash").textContent = s.marked.length || "";
  const main = $("main");
  const view = { overview, browse, findings, trash, deleted }[state.view]();
  main.replaceChildren(...view);
}

function overview() {
  const s = state.summary;
  const out = [];
  out.push(h("div", { class: "head" },
    h("div", {},
      h("h1", {}, s.root || "Not scanned yet"),
      h("p", { class: "sub" }, s.scanned
        ? `Scanned ${ago(s.scanned)} · ${s.entries.toLocaleString()} entries${s.unreadable ? ` · ${s.unreadable} unreadable` : ""}`
        : "Press Scan to look at your home folder.")),
  ));
  out.push(h("div", { class: "stats" },
    stat(s.volume ? s.volume.free : "?", "free on disk"),
    stat(s.indexed, "scanned"),
    stat(s.marked_size, "in OMG Trash"),
    stat(s.freed, "freed by OMG"),
    s.trend ? stat(s.trend, "since last scan") : null,
  ));
  if (s.auto.on) out.push(h("p", { class: "notice" }, `Auto delete is on (${s.auto.period}). ${s.auto.next}`));
  if (s.top.length) {
    out.push(h("h2", {}, "Largest"));
    out.push(rows(s.top.slice(0, 10), (c) => dirRow(c, s.top[0].bytes)));
  }
  if (s.grew.length) {
    out.push(h("h2", {}, "Grew"));
    out.push(h("ul", { class: "list" }, s.grew.map((g) =>
      h("li", { class: "row" }, h("span"),
        h("div", { class: "name" }, h("strong", {}, g.path), g.new ? h("span", { class: "tag brand" }, "new") : null),
        h("span", { class: "size" }, g.change), h("span", { class: "size" }, g.size)))));
  }
  if (s.findings.length) {
    out.push(h("h2", {}, "Top findings"));
    out.push(h("ul", { class: "list" }, s.findings.slice(0, 5).map(findingRow)));
    out.push(h("p", {}, h("a", { href: "#findings", class: "link" }, `All ${s.findings.length} findings`)));
  }
  return out;
}

function stat(value, label) {
  return h("div", { class: "stat" }, h("b", {}, value), h("span", {}, label));
}

function rows(items, make) {
  return h("ul", { class: "list" }, items.map(make));
}

const MARKS = {
  deletable: ["good", "deletable"],
  regenerable: ["good", "rebuilds"],
  warn: ["warn", null],
  locked: ["danger", null],
};

function canDelete() {
  return state.summary && state.summary.delete_available;
}

function dirRow(child, max) {
  const mark = MARKS[child.mark];
  const open = child.dir ? () => openDir(child.p) : null;
  const bar = h("span", { class: "bar" });
  bar.style.width = `${max ? Math.max(0.5, (100 * child.bytes) / max) : 0}%`;
  const locked = child.mark === "locked" || child.excluded;
  return h("li", { class: open ? "row click" : "row", onclick: open },
    h("span", { class: "size" }, child.dir ? "▸" : " "),
    h("div", { class: "name" },
      h("strong", {}, child.name),
      child.excluded ? h("span", { class: "tag" }, "not scanned") : null,
      mark ? h("span", { class: `tag ${mark[0]}`, title: child.why || "" }, mark[1] || brief(child.why)) : null),
    h("span", { class: "size" }, child.size),
    locked ? h("span") : h("div", { class: "row-actions" },
      button("Trash", () => act("/api/trash/add", { p: child.p, bytes: child.bytes }), "small"),
      canDelete() ? button("Delete", () => review({ p: child.p, bytes: child.bytes }), "small") : null),
    bar);
}

function brief(text) {
  if (!text) return "";
  const cut = text.split(/[.;(]/)[0].trim();
  return cut.length > 40 ? `${cut.slice(0, 39)}…` : cut;
}

function button(label, onclick, extra) {
  return h("button", {
    type: "button",
    class: `button ${extra || ""}`.trim(),
    onclick: (event) => {
      event.stopPropagation();
      onclick(event);
    },
  }, label);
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
  if (!d) return [h("p", { class: "empty" }, "Loading.")];
  const max = d.children.reduce((m, c) => Math.max(m, c.bytes), 0);
  return [
    h("nav", { class: "crumbs", "aria-label": "Folder" },
      d.crumbs.map((c, i) => [i ? h("span", {}, "/") : null, h("button", { type: "button", onclick: () => openDir(c.p) }, c.name)])),
    h("div", { class: "head" },
      h("div", {},
        h("h1", {}, d.crumbs[d.crumbs.length - 1].name),
        h("p", { class: "sub" }, d.total ? `${d.total.size} · ${d.total.files.toLocaleString()} files` : "Not scanned yet")),
      d.p ? h("div", { class: "actions" }, button("Up", () => openDir(d.crumbs[d.crumbs.length - 2].p))) : null),
    h("h2", {}, "Contents"),
    d.children.length ? rows(d.children, (c) => dirRow(c, max)) : h("p", { class: "empty" }, "Empty."),
  ];
}

const TIERS = { review: "brand", info: "", protected: "danger" };

function inTrash(path) {
  return state.summary.marked.some((m) => m.path === path);
}

function findingRow(f) {
  const added = inTrash(f.path);
  const locked = f.tier === "protected";
  return h("li", { class: "row" },
    h("span"),
    h("div", { class: "name", title: f.detail },
      h("strong", {}, f.name),
      h("small", {}, f.path),
      h("span", { class: `tag ${TIERS[f.tier] || ""}` }, f.tier),
      h("span", { class: "tag" }, f.category.replaceAll("_", " ")),
      f.reason ? h("span", { class: "tag" }, f.reason) : null,
      added ? h("span", { class: "tag good" }, "in OMG Trash") : null),
    h("span", { class: "size" }, f.size),
    locked ? h("span") : h("div", { class: "row-actions" },
      added ? null : button("Trash", () => act("/api/trash/add", { p: f.p, bytes: f.bytes }), "small"),
      canDelete() ? button("Delete", () => review({ p: f.p, bytes: f.bytes }), "small") : null));
}

function findings() {
  const s = state.summary;
  const categories = [...new Set(s.findings.map((f) => f.category))];
  if (state.filter !== "all" && !categories.includes(state.filter)) state.filter = "all";
  const shown = s.findings.filter((f) => state.filter === "all" || f.category === state.filter);
  const chip = (value, label) => h("button", {
    type: "button",
    class: "chip",
    "aria-pressed": String(state.filter === value),
    onclick: () => { state.filter = value; draw(); },
  }, label);
  return [
    h("div", { class: "head" }, h("div", {},
      h("h1", {}, "Findings"),
      h("p", { class: "sub" }, `${s.findings.length} found. Listing deletes nothing.`))),
    categories.length > 1 ? h("div", { class: "filters" },
      chip("all", "All"), categories.map((c) => chip(c, c.replaceAll("_", " ")))) : null,
    shown.length ? rows(shown, findingRow) : h("p", { class: "empty" }, s.scanned ? "Nothing found." : "Scan first."),
  ];
}

function trash() {
  const s = state.summary;
  const out = [h("div", { class: "head" }, h("div", {},
    h("h1", {}, "OMG Trash"),
    h("p", { class: "sub" }, s.marked.length ? `${s.marked.length} item(s) · ${s.marked_size}. Nothing moves until you delete.` : "Nothing moves until you delete.")))];
  if (!s.marked.length) return [...out, h("p", { class: "empty" }, "Empty.")];
  const all = s.marked.every((m) => state.picked.has(m.id));
  out.push(h("ul", { class: "list" }, s.marked.map((m) => {
    const box = h("input", {
      type: "checkbox",
      "aria-label": `Select ${m.path}`,
      checked: state.picked.has(m.id),
      onchange: (event) => {
        if (event.target.checked) state.picked.add(m.id);
        else state.picked.delete(m.id);
        draw();
      },
    });
    return h("li", { class: "row" },
      box,
      h("div", { class: "name" },
        h("strong", {}, m.path),
        m.standing ? h("span", { class: `tag ${m.hold ? "" : "brand"}` }, m.standing) : null,
        m.warning ? h("span", { class: "tag warn", title: m.warning }, brief(m.warning)) : null,
        m.source === "auto" ? h("span", { class: "tag" }, "added by scan") : null,
        h("span", { class: "tag" }, `added ${ago(m.added)}`)),
      h("span", { class: "size" }, m.size),
      h("div", { class: "row-actions" },
        s.auto.on ? button(m.hold ? "Release" : "Keep", () => act("/api/trash/hold", { id: m.id, keep: !m.hold }), "small") : null,
        button("Remove", () => act("/api/trash/remove", { ids: [m.id] }), "small")));
  })));
  const ids = [...state.picked];
  out.push(h("div", { class: "toolbar" },
    h("button", {
      type: "button",
      class: "link",
      onclick: () => {
        if (all) state.picked.clear();
        else for (const m of s.marked) state.picked.add(m.id);
        draw();
      },
    }, all ? "Select none" : "Select all"),
    h("span", { class: "grow" }, ids.length ? `${ids.length} selected` : "Select items to delete"),
    button("Remove", () => act("/api/trash/remove", { ids }).then(() => state.picked.clear())),
    canDelete() ? button("Delete", () => review({ ids }), ids.length ? "danger" : "") : null,
  ));
  for (const b of out[out.length - 1].querySelectorAll(".button")) b.disabled = !ids.length;
  return out;
}

function deleted() {
  const s = state.summary;
  const head = h("div", { class: "head" },
    h("div", {}, h("h1", {}, "Deleted"), h("p", { class: "sub" }, `kept ${s.deleted_days} days`)),
    s.deleted.length ? h("div", { class: "actions" }, button("Clear log", () => act("/api/deleted/forget", {}))) : null);
  if (!s.deleted.length) return [head, h("p", { class: "empty" }, "Empty.")];
  return [head, h("h2", {}, "Log"), rows(s.deleted, (d) => h("li", { class: "row" },
    h("span"),
    h("div", { class: "name" },
      h("strong", {}, d.path),
      h("span", { class: "tag" }, ago(d.at)),
      d.source === "auto" ? h("span", { class: "tag brand" }, "auto delete") : null),
    h("span", { class: "size" }, d.size),
    h("div", { class: "row-actions" }, button("Forget", () => act("/api/deleted/forget", { ids: [d.id] }), "small"))))];
}

function dialog(build) {
  const el = $("dialog");
  const form = $("dialog-body");
  return new Promise((resolve) => {
    let result = null;
    const done = (value) => { result = value; el.close(); };
    form.replaceChildren(...build(done));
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
          button("Cancel", () => done(null)),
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
      h("h3", {}, "Are you sure?"),
      h("p", {}, `${plan.count} item(s) · ≈ ${plan.size} · this cannot be undone`),
      list(plan.items.slice(0, 50).map((i) => [i.path, i.size])),
      plan.items.some((i) => i.warning) ? h("p", { class: "warnline" }, plan.items.find((i) => i.warning).warning) : null,
      plan.kept ? h("p", {}, `Keeps ${plan.kept} protected item(s), e.g. ${plan.kept_example}`) : null,
      plan.skipped.length ? h("p", { class: "warnline" }, `${plan.skipped.length} skipped: ${plan.skipped[0].why}`) : null,
      h("div", { class: "buttons" },
        button("Cancel", () => done(false)),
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

const PERIODS = [[1, "1 day"], [7, "7 days"], [30, "30 days"], [180, "6 months"]];

function field(label, hint, control) {
  return h("label", { class: "field" }, h("span", {}, label, hint ? h("small", {}, hint) : null), control);
}

function select(options, value) {
  return h("select", {}, options.map(([v, label]) => h("option", { value: String(v), selected: String(v) === String(value) }, label)));
}

async function options() {
  const s = state.summary;
  if (!s) return;
  const a = s.auto;
  const autoTrash = h("input", { type: "checkbox", checked: s.auto_trash });
  const period = select(PERIODS, a.days || 30);
  const risky = h("input", { type: "checkbox", checked: a.risky });
  const plugged = h("input", { type: "checkbox", checked: a.plugged_in_only });
  const look = select([["auto", "Auto"], ["light", "Light"], ["dark", "Dark"]], theme());
  const choice = await dialog((done) => [
    h("h3", {}, "Options"),
    field("Scans add findings to OMG Trash", null, autoTrash),
    s.delete_available ? [
      h("h2", {}, a.on ? `Auto delete is on` : "Auto delete"),
      a.on ? h("p", {}, a.next) : h("p", {}, "Deletes what stayed in OMG Trash for the whole period."),
      field("Period", null, period),
      field("Only on power", "Laptops wait for the charger", plugged),
      a.on ? null : field("Include risky items", "Repositories, app data, toolchains", risky),
    ] : null,
    field("Theme", null, look),
    h("div", { class: "buttons" },
      button("Stop omg web", () => done("stop")),
      s.delete_available ? button("Docker…", () => done("docker")) : null,
      s.delete_available ? button(a.on ? "Turn auto delete off" : "Turn auto delete on…", () => done(a.on ? "off" : "on")) : null,
      button("Save", () => done("save"), "primary")),
  ]);
  if (!choice) return;
  localStorage.setItem("omg-theme", look.value);
  applyTheme();
  if (autoTrash.checked !== s.auto_trash) await act("/api/settings", { auto_trash: autoTrash.checked });
  const days = Number(period.value);
  if (choice === "save" && a.on && (days !== a.days || plugged.checked !== a.plugged_in_only)) {
    await act("/api/auto/tune", { days, plugged_in_only: plugged.checked, narrow: false });
  }
  if (choice === "off") await act("/api/auto/off", {});
  if (choice === "on") {
    const name = PERIODS.find(([d]) => d === days)[1];
    const yes = await dialog((done) => [
      h("h3", {}, "Turn on auto delete?"),
      h("p", {}, `Items that stay in OMG Trash for ${name}, unchanged, are deleted permanently without asking.`),
      risky.checked ? h("p", { class: "warnline" }, "Includes repositories, app data and toolchains.") : null,
      h("div", { class: "buttons" },
        button("Cancel", () => done(false)),
        button("Turn on", () => done(true), "danger")),
    ]);
    if (yes) await act("/api/auto/on", { days, risky: risky.checked, plugged_in_only: plugged.checked });
  }
  if (choice === "docker") await docker();
  if (choice === "stop") {
    try {
      await api("/api/stop", {});
    } catch {}
    gate("omg web stopped.");
  }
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
    h("h3", {}, "Remove Docker items?"),
    h("p", {}, `${d.count} item(s) · ≈ ${d.size} · ${d.kept}`),
    list(d.items.slice(0, 50).map((i) => [`${i.kind} ${i.name}`, i.size])),
    d.slow ? h("p", {}, "Docker's disk image may not shrink right away.") : null,
    h("div", { class: "buttons" },
      button("Cancel", () => done(false)),
      button("Yes, remove", () => done(true), "danger")),
  ]);
  if (yes) {
    toast("Removing.");
    await act("/api/docker/remove", { fingerprint: d.fingerprint });
  }
}

async function scan() {
  try {
    const data = await api("/api/scan", { full: false });
    toast(data.message);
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
  try {
    for (;;) {
      const job = await api("/api/scan");
      if (!job.running) {
        if (job.message) toast(job.message);
        break;
      }
      const pct = job.total ? Math.min(99, (100 * job.progress) / job.total) : 0;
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
