# Notes for agents working in this repo

- Product and architecture specs: the PRD doc (tabs 方案评审 / 产品 PRD / 架构 PRD). MVP status and gaps: docs/STATUS.md.
- `crates/core` (mra-core) is also consumed by the self-hosted web version (crates/server, `mra-server`; its public image is published from branch claude/project-thread-oxvggi, see web-image.yml). Keep the public APIs of db, pipeline, model, llm and export stable; add rather than change.
- sherpa-onnx: official crate 2.0.4, `default-features = false, features = ["static"]`. Behind a proxy that breaks the build script's TLS, pre-download the static-lib archive and set `SHERPA_ONNX_ARCHIVE_DIR`.
- CI/release fetch the sherpa-onnx static libs in .github/actions/sherpa-libs and set `SHERPA_ONNX_LIB_DIR` (the crate's own download breaks with a partial rust-cache restore); bump its version input with the crate.
- `AppState.db` is a non-re-entrant mutex: read settings, UI language and provider info before taking the guard, never while holding it (src-tauri/src/hang_tests.rs guards this).
- Commands that take `State` must be `async fn` or `#[tauri::command(async)]`: plain ones run on the window's thread and freeze it while they wait (also guarded there).
- The run log is `logs/app.log` in the data dir (src-tauri/src/logfile.rs): it stays on users' disks, so never log transcripts or secrets.
- `crates/local-llm` builds llama.cpp (cmake, and libclang for bindgen: set `LIBCLANG_PATH` if it is not found) into its own program. Never link it into the app: llama.cpp and sherpa-onnx's onnxruntime carry incompatible copies of std::regex and crash in one binary. For packages run `node scripts/sidecar.mjs [target]`, then `pnpm tauri build --config src-tauri/tauri.sidecar.json`; for `tauri dev`, `cargo build -p mra-local-llm` puts it next to the app.
- Voiceprints, webhook addresses and the mail password: encrypted or in the OS keychain, never in logs, exports or command results. Pushes must refuse local-only meetings. Tests use the in-memory keychain in src-tauri/src/keychain.rs.
- Real-model checks: `--example voiceprint` (mra-asr), `--example minutes` (mra-local-llm), ignored tests `real_import` and `search_1000`.
- Audio self-check rules exist twice, in crates/core/src/selfcheck.rs and the web version's crates/server/web/selfcheck.js; change both and the shared resources/selfcheck_cases.json. Windows loopback delivers no data while nothing plays: never wait for audio to detect silence.
- macOS has one process tap per app: `AppState.check` is locked before `recorder`, and a self-check must be fully stopped before recording starts.
- Feed Silero VAD exactly 512 samples per `accept_waveform` call; larger buffers clip speech starts.
- `cargo test --workspace` runs everything that does not need audio hardware or models. `--example asr_smoke` runs real models.
- Versions: one version in Cargo.toml `[workspace.package]`, tauri.conf.json and package.json; change it only with `node scripts/version.mjs set X.Y.Z`. Releases go out by pushing tag vX.Y.Z (docs/RELEASING.md); never re-publish an existing version.
- Updater keys: generations in src-tauri/updater-keys.json, managed only with scripts/updater-keys.mjs (rotation needs a bridge release; see docs/RELEASING.md).
- Schema changes: bump `SCHEMA_VERSION` and append to `MIGRATIONS` in crates/core/src/db.rs; never edit a shipped migration step.
