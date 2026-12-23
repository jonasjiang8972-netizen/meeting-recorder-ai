#!/usr/bin/env node
// Builds the local model program and puts it where Tauri bundles it from.
//   node scripts/sidecar.mjs [target triple]
// Then: pnpm tauri build --config src-tauri/tauri.sidecar.json
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const host = () => /host: (\S+)/.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
const target = process.argv[2] ?? host();
const env = { ...process.env };
const windows = target.includes("windows");
if (windows) {
  // Static C runtime: users may not have the Visual C++ runtime installed.
  env.RUSTFLAGS = "-C target-feature=+crt-static";
  // CMake takes the runtime from its own setting, not from the /MT flag LLAMA_STATIC_CRT adds.
  env.LLAMA_STATIC_CRT = "1";
  env.CMAKE_MSVC_RUNTIME_LIBRARY = "MultiThreaded";
}
if (target.includes("apple")) env.MACOSX_DEPLOYMENT_TARGET = "14.2";
execFileSync("cargo", ["build", "--release", "-p", "mra-local-llm", "--bin", "mra-local-llm", "--target", target], { cwd: root, env, stdio: "inherit" });

const exe = windows ? ".exe" : "";
const dir = join(root, "src-tauri", "binaries");
mkdirSync(dir, { recursive: true });
const out = process.env.CARGO_TARGET_DIR ?? join(root, "target");
copyFileSync(join(out, target, "release", `mra-local-llm${exe}`), join(dir, `mra-local-llm-${target}${exe}`));
console.log(`src-tauri/binaries/mra-local-llm-${target}${exe}`);
