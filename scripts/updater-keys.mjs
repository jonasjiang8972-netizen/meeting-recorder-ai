#!/usr/bin/env node
// Updater signing-key generations (src-tauri/updater-keys.json).
//
// Each build trusts one key generation k{trusted}: its public key is embedded in
// tauri.conf.json and the app reads the manifest latest-k{trusted}.json. A release
// is signed with k{sign_with} and publishes latest-k{sign_with}.json. Rotating from
// k1 to k2 takes one bridge release (trusted 2, sign_with 1): k1 installs update to
// it, and from then on they trust k2.
//
//   node scripts/updater-keys.mjs apply                -> write pubkey + endpoint into tauri.conf.json
//   node scripts/updater-keys.mjs check [--release]    -> verify tauri.conf.json matches; --release also needs a pubkey
//   node scripts/updater-keys.mjs sign-gen             -> print sign_with
//   node scripts/updater-keys.mjs set-key N <pubkey>   -> store the public key of generation N
//   node scripts/updater-keys.mjs rotate N             -> start a bridge release: trusted N, sign with the current key
//   node scripts/updater-keys.mjs finish               -> after the bridge release: sign with the trusted key
import { readFileSync, writeFileSync } from "node:fs";

const KEYS = "src-tauri/updater-keys.json";
const CONF = "src-tauri/tauri.conf.json";
const BASE = "https://github.com/jonasjiang8972-netizen/meeting-recorder-ai/releases/latest/download";

const load = (p) => JSON.parse(readFileSync(p, "utf8"));
const save = (p, j) => writeFileSync(p, JSON.stringify(j, null, 2) + "\n");
const k = load(KEYS);
const fail = (m) => {
  console.error(m);
  process.exit(1);
};
const endpoint = (gen) => `${BASE}/latest-k${gen}.json`;

function apply() {
  const c = load(CONF);
  c.plugins ??= {};
  c.plugins.updater ??= {};
  c.plugins.updater.pubkey = k.keys[String(k.trusted)] ?? "";
  c.plugins.updater.endpoints = [endpoint(k.trusted)];
  save(CONF, c);
}

const [cmd, a, b] = process.argv.slice(2);
switch (cmd) {
  case "apply":
    apply();
    break;
  case "check": {
    const u = load(CONF).plugins?.updater ?? {};
    const want = k.keys[String(k.trusted)] ?? "";
    if (u.pubkey !== want || u.endpoints?.[0] !== endpoint(k.trusted))
      fail("tauri.conf.json updater settings differ from updater-keys.json; run: node scripts/updater-keys.mjs apply");
    if (!(String(k.sign_with) in k.keys)) fail(`sign_with k${k.sign_with} has no key entry`);
    if (k.sign_with !== k.trusted && k.sign_with !== k.trusted - 1)
      fail("a bridge release must be signed with the previous key generation");
    if (a === "--release" && !want) fail(`no public key for k${k.trusted}; run set-key`);
    console.log(`trusted k${k.trusted}, signed with k${k.sign_with}`);
    break;
  }
  case "sign-gen":
    console.log(k.sign_with);
    break;
  case "set-key":
    if (!/^\d+$/.test(a ?? "") || !b) fail("usage: set-key N <pubkey>");
    k.keys[a] = b.trim();
    save(KEYS, k);
    apply();
    break;
  case "rotate": {
    const n = Number(a);
    if (n !== k.trusted + 1) fail(`next generation is ${k.trusted + 1}`);
    if (!k.keys[String(n)]) fail(`set the k${n} public key first: set-key ${n} <pubkey>`);
    k.sign_with = k.trusted;
    k.trusted = n;
    save(KEYS, k);
    apply();
    console.log(`bridge: builds trust k${n}, this release is signed with k${k.sign_with}`);
    break;
  }
  case "finish":
    k.sign_with = k.trusted;
    save(KEYS, k);
    console.log(`releases are now signed with k${k.trusted}`);
    break;
  default:
    fail("usage: apply | check [--release] | sign-gen | set-key N <pubkey> | rotate N | finish");
}
