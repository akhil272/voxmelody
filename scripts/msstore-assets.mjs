// Draws the Microsoft Store package logos from assets/app-icon.svg with Edge, at every size Windows
// picks from. Run it again only when the app icon changes: node scripts/msstore-assets.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = join(root, "src-tauri/msstore/Assets");
const edge = join(process.env["ProgramFiles(x86)"], "Microsoft/Edge/Application/msedge.exe");
const icon = readFileSync(join(root, "assets/app-icon.svg"), "utf8");
const SCALES = [100, 125, 150, 200, 400];
const TARGET_SIZES = [16, 20, 24, 32, 40, 48, 64, 256];

/** File name to size in pixels. Unplated icons keep Windows from drawing a coloured tile behind them. */
const files = {};
for (const [name, size] of Object.entries({ StoreLogo: 50, Square44x44Logo: 44, Square150x150Logo: 150 })) {
  for (const scale of SCALES) files[`${name}.scale-${scale}.png`] = Math.round((size * scale) / 100);
}
for (const size of TARGET_SIZES) {
  for (const form of ["", "_altform-unplated", "_altform-lightunplated"]) {
    files[`Square44x44Logo.targetsize-${size}${form}.png`] = size;
  }
}

const work = mkdtempSync(join(tmpdir(), "voxmelody-assets-"));
mkdirSync(out, { recursive: true });
try {
  // Edge has a minimum window size, so every icon is drawn on one page and read back from a canvas.
  const page = join(work, "page.html");
  const script = `
    const files = ${JSON.stringify(files)}, icon = ${JSON.stringify(icon)};
    const image = new Image();
    image.onload = () => {
      const result = {};
      for (const [name, size] of Object.entries(files)) {
        const canvas = Object.assign(document.createElement("canvas"), { width: size, height: size });
        const context = canvas.getContext("2d");
        context.imageSmoothingQuality = "high";
        context.drawImage(image, 0, 0, size, size);
        result[name] = canvas.toDataURL("image/png").split(",")[1];
      }
      document.body.textContent = JSON.stringify(result);
    };
    image.src = "data:image/svg+xml;base64," + btoa(icon);`;
  writeFileSync(page, `<!doctype html><meta charset="utf-8"><body><script>${script}</script></body>`);
  const flags = ["--headless=new", "--disable-gpu", `--user-data-dir=${join(work, "profile")}`, "--virtual-time-budget=5000"];
  const html = execFileSync(edge, [...flags, "--dump-dom", pathToFileURL(page).href], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "ignore"],
  });
  const images = JSON.parse(/<body>(\{.*?\})<\/body>/s.exec(html)[1]);
  for (const [name, data] of Object.entries(images)) writeFileSync(join(out, name), Buffer.from(data, "base64"));
  console.log(`${Object.keys(images).length} logos in ${out}`);
} finally {
  rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
}
