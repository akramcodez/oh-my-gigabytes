import { build } from "esbuild";
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const assets = new URL("../../crates/omg-cli/src/web/assets/", import.meta.url);
const output = new URL("../public/playground/", import.meta.url);
await mkdir(output, { recursive: true });
for (const file of ["app.css", "icon.svg"]) {
  await copyFile(new URL(file, assets), new URL(file, output));
}

const icon = await readFile(new URL("icon.svg", assets), "utf8");
for (const mode of ["light", "dark"]) {
  await writeFile(new URL(`icon-${mode}.svg`, output),
    icon.replace("(prefers-color-scheme:dark)", mode === "dark" ? "all" : "not all"));
}

const badge = '<span class="demo-label" title="Refresh to reset. Your files are never accessed.">Sample data</span>';
const html = await readFile(new URL("index.html", assets), "utf8");
await writeFile(new URL("web.html", output), html
  .replaceAll('href="/', 'href="./')
  .replace('src="/app.js"', 'src="./app.js"')
  .replace("<title>OMG</title>", `<title>OMG Web playground</title>
<meta name="robots" content="noindex">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; connect-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self'; form-action 'none'">
<style>
.topbar .demo-label { display: none; }
@media (max-width: 720px) {
  footer .demo-label { display: none; }
  .topbar .demo-label { display: block; font-size: 11px; color: var(--sub); margin-left: -10px; }
}
</style>`)
  .replace('<nav id="tabs"', badge + '<nav id="tabs"')
  .replace('<div class="keys">', badge + '<div class="keys">'));

await build({
  entryPoints: [fileURLToPath(new URL("app.js", assets))],
  inject: [fileURLToPath(new URL("../lib/web-demo.ts", import.meta.url))],
  outfile: fileURLToPath(new URL("app.js", output)),
  bundle: true,
  define: { "process.env": "{}" },
  minify: true,
  target: "es2022",
});
