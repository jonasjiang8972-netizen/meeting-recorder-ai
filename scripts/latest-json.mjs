#!/usr/bin/env node
// Builds the Tauri updater manifest (latest.json) from a release's assets.
// usage: node scripts/latest-json.mjs <owner/repo> <release_id> <version>
// Needs GH_TOKEN. Each updater bundle has a matching .sig asset.
import { execFileSync } from "node:child_process";

const [repo, id, version] = process.argv.slice(2);
const gh = (...a) => execFileSync("gh", a, { encoding: "utf8", maxBuffer: 1 << 26 });
const release = JSON.parse(gh("api", `repos/${repo}/releases/${id}`));
const assets = release.assets;

// Map an updater bundle file name to the updater's platform key(s).
function platforms(name) {
  if (/\.app\.tar\.gz$/.test(name)) {
    if (/aarch64|arm64/.test(name)) return ["darwin-aarch64"];
    if (/x64|x86_64/.test(name)) return ["darwin-x86_64"];
  }
  if (/-setup\.exe$/.test(name)) return ["windows-x86_64", "windows-x86_64-nsis"];
  if (/\.msi$/.test(name)) return ["windows-x86_64-msi"];
  return [];
}

const out = {};
for (const a of assets) {
  const keys = platforms(a.name);
  if (!keys.length) continue;
  const sigAsset = assets.find((s) => s.name === `${a.name}.sig`);
  if (!sigAsset) throw new Error(`missing signature for ${a.name}`);
  const signature = gh("api", "-H", "Accept: application/octet-stream", `repos/${repo}/releases/assets/${sigAsset.id}`).trim();
  // The tag (and so this URL) only resolves once the release is published.
  const url = `https://github.com/${repo}/releases/download/v${version}/${encodeURIComponent(a.name)}`;
  for (const k of keys) out[k] = { signature, url };
}
for (const need of ["darwin-aarch64", "darwin-x86_64", "windows-x86_64"]) {
  if (!out[need]) throw new Error(`no updater bundle for ${need}`);
}
console.log(
  JSON.stringify(
    { version, notes: release.body ?? "", pub_date: new Date().toISOString(), platforms: out },
    null,
    2,
  ),
);
