import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";

async function load(file) {
  const result = await build({ entryPoints: [file], bundle: true, format: "esm", write: false });
  return import("data:text/javascript;base64," + Buffer.from(result.outputFiles[0].contents).toString("base64"));
}

test("scan flags, pagination and terminal navigation", async () => {
  const { initial, run, key, finishNow } = await load("lib/sim.ts");
  const scanned = finishNow(run(initial(), "omg scan --no-suggest"));
  assert.equal(scanned.trash.length, 0);
  const refreshed = run(scanned, "omg trash --refresh");
  assert.ok(refreshed.trash.length);
  assert.ok(!refreshed.trash.includes("~/.colima"));
  const last = run(refreshed, "omg tree ~/code --limit 1 --offset 1").shell.slice(-2)[0];
  assert.ok(last.some(part => part.t.includes("old-api")));
  const auto = { ...refreshed, autoDel: { ...refreshed.autoDel, on: true, days: 7 } };
  const after = run(auto, "wait 7d");
  assert.ok(after.log.length && after.log.every(item => item.source === "auto" && !after.trash.includes(item.path)));
  assert.equal(after.freed, after.log.reduce((sum, item) => sum + item.size, 0));
  const tui = finishNow(run(refreshed, "omg"));
  assert.equal(key(tui, "BackTab").tab, 4);
  assert.ok(key(tui, "/").menu);
  const child = key(key(tui, "2"), "Enter");
  assert.equal(child.dir, "~/Library");
  assert.equal(key(child, "Escape").dir, "~");
});

test("ancestor file counts follow removals even after clearing history", async () => {
  const { initial, node, remove } = await load("lib/sim.ts");
  const start = initial();
  const game = "~/code/game";
  const target = game + "/target";
  const after = remove(start, [target]);
  assert.equal(node(after, game).files, node(start, game).files - node(start, target).files);
  const end = remove({ ...after, log: [] }, [game]);
  assert.equal(node(end, "~/code").files, node(start, "~/code").files - node(start, game).files);
});

test("Web uses sample files, refuses protected items and confirms a plan only once", async () => {
  const { fetch } = await load("lib/web-demo.ts");
  const api = async (route, body) => {
    const response = await fetch("/api/" + route, { body: JSON.stringify(body) });
    assert.equal(response.status, 200);
    return response.json();
  };
  const start = await api("summary");
  const locked = start.findings.find(item => item.tier === "protected");
  assert.equal((await api("delete/prepare", { p: locked.p })).count, 0);
  const game = start.marked.find(item => item.path === "~/code/game/target");
  const review = () => api("delete/prepare", { ids: [game.id] });
  const first = await review();
  await api("delete/cancel", first);
  assert.equal((await api("summary")).deleted.length, 0);
  const plan = await review();
  assert.equal(plan.size, "4.31 GiB");
  await api("delete/confirm", plan);
  const result = await api("summary");
  assert.equal(result.deleted[0].path, game.path);
  assert.equal(result.marked.length, start.marked.length - 1);
  assert.equal((await fetch("/api/delete/confirm", { body: JSON.stringify(plan) })).status, 400);
  await api("deleted/forget", {});
  const cleared = await api("summary");
  assert.equal(cleared.deleted.length, 0);
  assert.equal(cleared.indexed, result.indexed);
  assert.ok(!cleared.findings.some(item => item.path === game.path));
  await api("settings", { web_layout: "map" });
  assert.equal((await api("summary")).web_layout, "map");
  await api("scan", {});
  assert.equal((await api("scan")).running, true);
  await api("scan/cancel", {});
  assert.equal((await api("scan")).running, false);
  assert.equal((await fetch("/api/unknown")).status, 400);
});
