#!/usr/bin/env node
// One version for the whole app. Usage:
//   node scripts/version.mjs check            -> fails if Cargo.toml, tauri.conf.json, package.json differ
//   node scripts/version.mjs check v1.2.3     -> also fails if the tag differs
//   node scripts/version.mjs set 1.2.3        -> writes 1.2.3 to all three and adds a CHANGELOG section
import { readFileSync, writeFileSync } from "node:fs";

const files = {
  cargo: "Cargo.toml",
  tauri: "src-tauri/tauri.conf.json",
  pkg: "package.json",
};
const SEMVER = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;

function read() {
  const cargo = readFileSync(files.cargo, "utf8").match(/\[workspace\.package\][^[]*?\nversion\s*=\s*"([^"]+)"/)?.[1];
  const tauri = JSON.parse(readFileSync(files.tauri, "utf8")).version;
  const pkg = JSON.parse(readFileSync(files.pkg, "utf8")).version;
  return { cargo, tauri, pkg };
}

const [cmd, arg] = process.argv.slice(2);
if (cmd === "check") {
  const v = read();
  const all = new Set(Object.values(v));
  if (all.size !== 1) {
    console.error("version mismatch:", v);
    process.exit(1);
  }
  const [ver] = all;
  if (arg && arg.replace(/^v/, "") !== ver) {
    console.error(`tag ${arg} does not match app version ${ver}`);
    process.exit(1);
  }
  if (!readFileSync("CHANGELOG.md", "utf8").includes(`## [${ver}]`)) {
    console.error(`CHANGELOG.md has no "## [${ver}]" section`);
    process.exit(1);
  }
  console.log(ver);
} else if (cmd === "set" && arg && SEMVER.test(arg)) {
  const cargo = readFileSync(files.cargo, "utf8").replace(
    /(\[workspace\.package\][^[]*?\nversion\s*=\s*")[^"]+(")/,
    `$1${arg}$2`,
  );
  writeFileSync(files.cargo, cargo);
  for (const f of [files.tauri, files.pkg]) {
    const j = JSON.parse(readFileSync(f, "utf8"));
    j.version = arg;
    writeFileSync(f, JSON.stringify(j, null, 2) + "\n");
  }
  const cl = readFileSync("CHANGELOG.md", "utf8");
  if (!cl.includes(`## [${arg}]`)) {
    const date = new Date().toISOString().slice(0, 10);
    writeFileSync("CHANGELOG.md", cl.replace("\n## ", `\n## [${arg}] - ${date}\n\n- \n\n## `));
  }
  console.log(`version set to ${arg}; fill in CHANGELOG.md, commit, then: git tag v${arg} && git push origin v${arg}`);
} else {
  console.error("usage: node scripts/version.mjs check [vX.Y.Z] | set X.Y.Z");
  process.exit(2);
}
