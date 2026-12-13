#!/usr/bin/env node
// Prints the CHANGELOG.md section for one version (used as release notes).
import { readFileSync } from "node:fs";
const v = process.argv[2];
const text = readFileSync("CHANGELOG.md", "utf8");
const start = text.indexOf(`## [${v}]`);
if (start < 0) {
  console.error(`no CHANGELOG section for ${v}`);
  process.exit(1);
}
const rest = text.slice(start).split("\n").slice(1);
const end = rest.findIndex((l) => l.startsWith("## "));
const body = (end < 0 ? rest : rest.slice(0, end)).join("\n").trim();
// Refuse the empty placeholder that version.mjs adds, so a release never ships without notes.
if (!body.replace(/^-\s*$/gm, "").trim()) {
  console.error(`CHANGELOG section for ${v} is empty`);
  process.exit(1);
}
console.log(body);
