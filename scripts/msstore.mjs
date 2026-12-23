// Builds the Microsoft Store package (MSIX). The Store signs it when it is published, so no
// certificate is needed.
//
// Usage: pnpm msstore [--skip-build]
//   --skip-build  package the last release build again
//
// Needs the Windows SDK (MakeAppx.exe, MakePri.exe), VULKAN_SDK for the engines, and the identity
// from Partner Center in src-tauri/msstore.json. Output: release/<version>/VoxMelody_<version>.0_x64.msix,
// with its unpacked files in release/<version>/msstore for trying it on this computer.
import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, globSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const tauri = join(root, "src-tauri");
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const config = readJson(join(tauri, "tauri.conf.json"));
const windows = readJson(join(tauri, "tauri.windows.conf.json"));
const identity = readJson(join(tauri, "msstore.json"));
const executable = "voxmelody.exe";

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(command, args, options = {}) {
  execFileSync(command, args, { cwd: root, stdio: "inherit", ...options });
}

/** The newest Windows SDK's copy of a tool. */
function sdkTool(name) {
  const bin = join(process.env["ProgramFiles(x86)"], "Windows Kits/10/bin");
  const versions = existsSync(bin) ? readdirSync(bin).filter((version) => version.startsWith("10.")) : [];
  versions.sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));
  const tool = versions.map((version) => join(bin, version, "x64", name)).find(existsSync);
  return tool ?? fail(`${name} not found. Install the Windows SDK from the Visual Studio Installer.`);
}

// The Store wants four parts and keeps the last one for itself.
if (!/^\d+\.\d+\.\d+$/.test(config.version)) fail(`The Store can't use version ${config.version}.`);
const version = `${config.version}.0`;
const makeappx = sdkTool("makeappx.exe");
const makepri = sdkTool("makepri.exe");

// pnpm is a script on Windows, which only starts through a shell.
if (!process.argv.includes("--skip-build")) run("pnpm", ["tauri", "build", "--no-bundle"], { shell: true });

const out = join(root, "release", config.version);
const staging = join(out, "msstore");
rmSync(staging, { recursive: true, force: true });
cpSync(join(tauri, "msstore/Assets"), join(staging, "Assets"), { recursive: true });

/** Places a file as Tauri's installer does: a target ending in `/` is a folder. */
function place(source, target) {
  const path = target.endsWith("/") ? join(staging, target, basename(source)) : join(staging, target);
  mkdirSync(dirname(path), { recursive: true });
  copyFileSync(source, path);
}

place(join(tauri, "target/release", executable), executable);
const triple = "x86_64-pc-windows-msvc";
for (const engine of config.bundle.externalBin) place(join(tauri, `${engine}-${triple}.exe`), `${basename(engine)}.exe`);
for (const [pattern, target] of Object.entries({ ...config.bundle.resources, ...windows.bundle.resources })) {
  const files = globSync(pattern, { cwd: tauri });
  if (!files.length) fail(`Nothing to package for ${pattern}. Run without --skip-build.`);
  for (const file of files) place(join(tauri, file), target);
}

const values = {
  ...identity,
  version,
  displayName: config.productName,
  description: config.bundle.shortDescription,
  executable,
};
const escapeXml = (text) => text.replace(/[&<>"]/g, (character) => `&#${character.charCodeAt(0)};`);
const manifest = readFileSync(join(tauri, "msstore/AppxManifest.xml"), "utf8").replace(/\{\{(\w+)\}\}/g, (_, key) =>
  escapeXml(values[key] ?? fail(`Unknown manifest value ${key}.`)),
);
writeFileSync(join(staging, "AppxManifest.xml"), manifest);

// The resource index lets Windows pick the right logo size.
const priConfig = join(out, "priconfig.xml");
run(makepri, ["createconfig", "/cf", priConfig, "/dq", "en-US", "/pv", "10.0.0", "/o"], { stdio: "ignore" });
// Keep every size in one index: the default splits them for a bundle, where a single package can't find them.
writeFileSync(priConfig, readFileSync(priConfig, "utf8").replace(/<packaging>.*?<\/packaging>/s, ""));
run(makepri, ["new", "/pr", staging, "/cf", priConfig, "/of", join(staging, "resources.pri"), "/o"], { stdio: "ignore" });
rmSync(priConfig);

const msix = join(out, `${config.productName}_${version}_x64.msix`);
run(makeappx, ["pack", "/d", staging, "/p", msix, "/o"], { stdio: ["ignore", "ignore", "inherit"] });
console.log(`\nStore package: ${msix} (${(statSync(msix).size / 1024 / 1024).toFixed(1)} MB)`);
