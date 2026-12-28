# Self-hosted web version (mra-server). Multi-arch: linux/amd64, linux/arm64.
#   docker compose -f deploy/docker-compose.yml up -d
# Building needs ~3 GB RAM; on a 1 vCPU / 2 GB VPS use the prebuilt image
# (see deploy/README.md) or add swap first.

FROM rust:1-bookworm AS build
WORKDIR /src
# The whole workspace (src-tauri is a member, so its manifest must exist);
# only mra-server and its dependencies are compiled.
COPY . .
# Optional: put sherpa-onnx-v*-linux-*-static-lib.tar.bz2 in deploy/vendor/
# to build without reaching GitHub.
RUN mkdir -p /vendor && cp deploy/vendor/*.tar.bz2 /vendor/ 2>/dev/null || true
RUN if ls /vendor/*.tar.bz2 >/dev/null 2>&1; then export SHERPA_ONNX_ARCHIVE_DIR=/vendor; fi; \
    cargo build --release -p mra-server && strip target/release/mra-server

FROM debian:bookworm-slim
# fonts-noto-cjk (~90 MB): Chinese, Japanese and Korean text in PDF exports.
RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg ca-certificates curl bzip2 tini fonts-noto-cjk \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/mra-server /usr/local/bin/mra-server
COPY deploy/entrypoint.sh deploy/download-models.sh deploy/setup.sh /usr/local/bin/
COPY deploy/Caddyfile /usr/local/share/mra/Caddyfile
ENV MRA_BIND=0.0.0.0:8080 MRA_DATA_DIR=/data MRA_MODELS_DIR=/models MRA_PROFILE=lite MRA_ASR=local
VOLUME ["/data", "/models"]
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/entrypoint.sh"]
