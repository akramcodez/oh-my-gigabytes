import {
  TREE, CAPACITY, USED, GROWTH, ENTRIES, DOCKER_KEPT, initial, bytes, children, findings, node, nameOf, sizeOf,
  suggest, toggleTrash, toggleHold, nextLine, standingText, periodName, remove, dockerRemove,
  distinctRoots,
} from "./sim";

const now = () => Math.floor(Date.now() / 1000);
const started = now();
const paths = Object.keys(TREE);
const key = (path: string) => Array.from(new TextEncoder().encode(path.slice(2)),
  b => b.toString(16).padStart(2, "0")).join("");
const byKey = new Map(paths.map(path => [key(path), path]));
const total = (items: string[]) => bytes(items.reduce((n, path) => n + sizeOf(sim, path), 0));
let sim = suggest({ ...initial(), scanned: true })[0];
let scanned = started;
let scanStart: number | undefined;
let layout = "ruler";
let plan: { fingerprint: string; paths: string[] } | undefined;
let sequence = 0;
const added = new Map<string, number>();
const deleted = new Map<object, { id: number; at: number }>();

function entry(path: string) {
  const item = node(sim, path);
  if (!item) throw new Error("This item is no longer in the sample scan.");
  return {
    path, p: key(path), name: nameOf(path), files: item.files, dir: item.dir,
    bytes: item.size, size: bytes(item.size), why: item.guard,
    mark: item.guard ? "locked" : item.regen ? "regenerable" : "deletable",
  };
}

function directory(path: string) {
  const item = entry(path);
  const parts = path.split("/");
  return {
    path, p: item.p, total: item,
    crumbs: parts.map((name, i) => ({ name, p: key(parts.slice(0, i + 1).join("/")) })),
    children: children(sim, path).map(child => entry(child.path)),
  };
}

function summary() {
  const capacity = CAPACITY;
  const used = USED - sim.freed;
  const auto = sim.autoDel;
  return {
    root: "~", scanned, entries: ENTRIES, rollups: true, notices: [],
    indexed: bytes(sizeOf(sim, "~")), freed: bytes(sim.freed), delete_available: true,
    volume: { capacity, used, label: `${bytes(used)} of ${bytes(capacity)} used`, free: bytes(capacity - used) },
    top: directory("~").children.slice(0, 8),
    grew: GROWTH.filter(([path]) => node(sim, path)).map(([path, change]) => ({ path, change, size: entry(path).size })),
    findings: findings(sim).map(f => ({
      ...entry(f.path), id: key(f.path), name: f.rule, category: f.category, tier: f.tier,
      detail: f.reason, side_effects: f.effects, regeneration: f.regen, warnings: f.warnings ? [f.warnings] : [],
      changed: started - parseInt(f.changed, 10) * (f.changed.includes("d ago") ? 86400 : 3600),
    })).sort((a, b) => b.bytes - a.bytes),
    marked: sim.trash.map(path => ({
      ...entry(path), id: paths.indexOf(path), added: added.get(path) ?? started,
      source: sim.auto.includes(path) ? "auto" : "user", hold: sim.held.includes(path),
      standing: auto.on ? standingText(sim, path) : "",
    })),
    marked_size: total(distinctRoots(sim.trash)), auto_trash: sim.autoTrash, web_layout: layout,
    auto: { ...auto, period: periodName(auto.days), plugged_in_only: auto.plugged, next: auto.on ? nextLine(sim) : "" },
    deleted_days: 20,
    deleted: sim.log.map(item => {
      if (!deleted.has(item)) deleted.set(item, { id: ++sequence, at: now() });
      return { ...deleted.get(item), path: item.path, size: bytes(item.size), source: item.source };
    }),
  };
}

function scan() {
  if (scanStart === undefined) return { running: false };
  const elapsed = (performance.now() - scanStart) / 1000;
  const fraction = Math.min(1, elapsed < 1.5 ? elapsed * .05 : .075 + (elapsed - 1.5) * .37);
  const running = fraction < 1;
  if (!running) {
    scanStart = undefined;
    scanned = now();
    sim = suggest(sim)[0];
  }
  return {
    running, state: running ? "running" : "complete", seconds: Math.floor(elapsed),
    total: ENTRIES, progress: Math.round(fraction * ENTRIES),
  };
}

type Body = {
  p?: string; id?: number; ids?: number[]; fingerprint?: string; web_layout?: string;
  auto_trash?: boolean; days?: number; risky?: boolean; plugged_in_only?: boolean; narrow?: boolean;
};

function request(url: string, body?: Body) {
  const { pathname, searchParams } = new URL(url, "https://demo.invalid");
  const path = byKey.get(body?.p ?? searchParams.get("p") ?? "");
  const selected = sim.trash.filter(p => body?.ids?.includes(paths.indexOf(p)));
  switch (pathname) {
    case "/api/summary": return summary();
    case "/api/dir":
      if (!path || !node(sim, path)?.dir) throw new Error("Folder unavailable in the sample scan.");
      return directory(path);
    case "/api/scan":
      if (body) scanStart ??= performance.now();
      return scan();
    case "/api/scan/cancel":
      scanStart = undefined;
      return { message: "Scan stopped." };
    case "/api/settings":
      layout = body?.web_layout ?? layout;
      sim.autoTrash = body?.auto_trash ?? sim.autoTrash;
      break;
    case "/api/trash/add":
      if (path && path !== "~" && node(sim, path) && !sim.trash.includes(path)) {
        sim = toggleTrash(sim, path);
        added.set(path, now());
        return { message: sim.message };
      }
      break;
    case "/api/trash/remove":
      for (const p of selected) sim = toggleTrash(sim, p);
      break;
    case "/api/trash/hold":
      sim = toggleHold(sim, paths[body?.id ?? -1]);
      break;
    case "/api/delete/prepare": {
      const targets = body?.ids ? selected : path ? [path] : [];
      const roots = distinctRoots(targets.filter(p => p !== "~" && node(sim, p) && !TREE[p].guard));
      plan = { fingerprint: String(++sequence), paths: roots };
      return { fingerprint: plan.fingerprint, count: roots.length, size: total(roots), items: roots.map(entry), skipped: [] };
    }
    case "/api/delete/cancel":
      plan = undefined;
      return { message: "Cancelled." };
    case "/api/delete/confirm":
      if (!plan || plan.fingerprint !== body?.fingerprint) throw new Error("Review the selection again.");
      sim = remove(sim, plan.paths);
      plan = undefined;
      return { message: sim.message };
    case "/api/deleted/forget":
      sim.log = body?.ids ? sim.log.filter(item => !body.ids?.includes(deleted.get(item)!.id)) : [];
      break;
    case "/api/auto/off":
      sim.autoDel.on = false;
      break;
    case "/api/auto/on":
    case "/api/auto/tune":
      sim.autoDel = { ...sim.autoDel, on: true, days: body?.days ?? sim.autoDel.days,
        risky: body?.narrow ? false : body?.risky ?? sim.autoDel.risky, plugged: body?.plugged_in_only ?? true };
      return { message: "Sample settings only. No background job runs." };
    case "/api/docker/plan":
      if (!sim.docker.length) return { message: "Nothing unused to remove." };
      return { docker: { count: sim.docker.length, kept: DOCKER_KEPT, fingerprint: "sample",
        items: sim.docker.map(d => ({ ...d, size: bytes(d.size) })),
        size: bytes(sim.docker.reduce((n, d) => n + d.size, 0)) } };
    case "/api/docker/remove":
      if (body?.fingerprint === "sample") sim = dockerRemove(sim)[0];
      break;
    case "/api/update": return {};
    case "/api/session": return { token: "sample" };
    default: throw new Error("Unavailable in the playground.");
  }
  return {};
}

// The playground build binds these names only inside the bundled Web client.
const memory = new Map([["omg-token", "sample"]]);
export const sessionStorage = {
  getItem: (name: string) => memory.get(name),
  setItem: (name: string, value: string) => memory.set(name, value),
  removeItem: (name: string) => memory.delete(name),
};
export const localStorage = {
  getItem(name: string) {
    if (name !== "omg-theme") return sessionStorage.getItem(name);
    try {
      const theme = globalThis.localStorage.getItem("omg-site-theme");
      return theme === "auto" || theme === "dark" ? theme : "light";
    } catch {
      return sessionStorage.getItem(name) ?? "light";
    }
  },
  setItem(name: string, value: string) {
    sessionStorage.setItem(name, value);
    if (name === "omg-theme") {
      try { globalThis.localStorage.setItem("omg-site-theme", value); } catch {}
    }
  },
};

export async function fetch(url: string, init: { body?: string } = {}) {
  try {
    return Response.json(request(url, init.body ? JSON.parse(init.body) : undefined));
  } catch (error) {
    return Response.json({ error: String(error) }, { status: 400 });
  }
}
