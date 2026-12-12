// Builds engine processes and places them where Tauri bundles them.
// The music and audio engines need CMake, Ninja and, on Windows, Visual Studio and VULKAN_SDK.
import { execFileSync, execSync } from "node:child_process";
import { copyFileSync, globSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const triple = /host: (\S+)/.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
const windows = triple.includes("windows");
const extension = windows ? ".exe" : "";
const binaries = join(root, "src-tauri/binaries");
const libraries = join(binaries, "music");
/** Its ggml libraries differ from the music engine's, so on Windows it keeps them in its own folder. */
const audioFolder = join(binaries, "audio");

function place(dir, name) {
  copyFileSync(join(dir, name + extension), join(binaries, `${name}-${triple}${extension}`));
}

function buildVoice() {
  const cwd = join(root, "engines/voice");
  execFileSync("cargo", ["build", "--release", "--locked"], { cwd, stdio: "inherit" });
  place(join(cwd, "target/release"), "voxmelody-voice");
}

/** Visual Studio provides the compiler, CMake and Ninja. */
function compilerSetup() {
  const vswhere = join(process.env["ProgramFiles(x86)"], "Microsoft Visual Studio/Installer/vswhere.exe");
  const query = ["-latest", "-products", "*", "-property", "installationPath"];
  const studio = execFileSync(vswhere, query, { encoding: "utf8" }).trim();
  return `call "${join(studio, "VC/Auxiliary/Build/vcvars64.bat")}" >nul && `;
}

/** Configures and builds a CMake engine, returning its output folder. */
function buildCMake(name) {
  const cwd = join(root, "engines", name);
  const sdk = process.env.VULKAN_SDK;
  if (windows && !sdk) throw new Error(`Set VULKAN_SDK to build the ${name} engine.`);
  const setup = windows ? compilerSetup() : "";
  const prefix = windows ? ` -DCMAKE_PREFIX_PATH="${sdk.replaceAll("\\", "/")}"` : "";
  const configure = `cmake -S . -B .build -G Ninja -DCMAKE_BUILD_TYPE=Release${prefix}`;
  const env = { ...process.env };
  if (windows) env.PATH = `${join(sdk, "bin")};${env.PATH}`;
  // One shell, so both steps see the compiler environment.
  execSync(`${setup}${configure} && cmake --build .build`, { cwd, env, stdio: "inherit" });
  return join(cwd, ".build/bin");
}

/** The OpenMP runtime the CPU backends use; Microsoft allows it to be redistributed. */
function openMpRuntime() {
  const vswhere = join(process.env["ProgramFiles(x86)"], "Microsoft Visual Studio/Installer/vswhere.exe");
  const studio = execFileSync(vswhere, ["-latest", "-products", "*", "-property", "installationPath"], {
    encoding: "utf8",
  }).trim();
  const pattern = "VC/Redist/MSVC/*/x64/Microsoft.VC*.OpenMP/vcomp140.dll";
  const found = globSync(pattern, { cwd: studio }).sort().at(-1);
  if (!found) throw new Error("Visual Studio has no OpenMP runtime to bundle.");
  return join(studio, found);
}

function buildAudio() {
  const output = buildCMake("audio");
  if (!windows) {
    place(output, "voxmelody-audio");
    return;
  }
  rmSync(audioFolder, { recursive: true, force: true });
  mkdirSync(audioFolder, { recursive: true });
  const names = readdirSync(output).filter((name) => /^(voxmelody-audio\.exe|audiocpp\.dll|ggml.*\.dll)$/.test(name));
  for (const name of names) copyFileSync(join(output, name), join(audioFolder, name));
  copyFileSync(openMpRuntime(), join(audioFolder, "vcomp140.dll"));
}

function buildMusic() {
  const output = buildCMake("music");
  place(output, "voxmelody-music");
  if (!windows) return;
  rmSync(libraries, { recursive: true, force: true });
  mkdirSync(libraries, { recursive: true });
  const names = readdirSync(output).filter((name) => /^ggml.*\.dll$/.test(name));
  for (const name of names) copyFileSync(join(output, name), join(libraries, name));
}

mkdirSync(binaries, { recursive: true });
buildVoice();
buildMusic();
buildAudio();
