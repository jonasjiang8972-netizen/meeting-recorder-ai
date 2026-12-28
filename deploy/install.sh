#!/bin/sh
# One-step install on a fresh Linux VPS (run as root):
#   curl -fsSL https://raw.githubusercontent.com/jonasjiang8972-netizen/meeting-recorder-ai/claude/project-thread-oxvggi/deploy/install.sh | sh
#   sh install.sh            # interactive
#   MRA_DOMAIN=x.example.com MRA_PASSWORD=... sh install.sh   # unattended
# Installs Docker if missing, writes the deployment to /opt/meeting-recorder
# using the prebuilt image, and starts it. Nothing is compiled on the server.
set -e
DIR="${MRA_DIR:-/opt/meeting-recorder}"
IMAGE="${MRA_IMAGE:-ghcr.io/jonasjiang8972-netizen/meeting-recorder-ai/mra-server:latest}"

if ! command -v docker >/dev/null 2>&1; then
  echo "Installing Docker…"
  if [ "${MRA_MODEL_MIRROR}" = "cn" ]; then
    curl -fsSL https://get.docker.com | sh -s -- --mirror Aliyun
  else
    curl -fsSL https://get.docker.com | sh
  fi
fi
docker compose version >/dev/null 2>&1 || { echo "docker compose plugin missing"; exit 1; }

# 2 GB servers: a little swap keeps the box alive during long recordings.
if [ "$(awk '/MemTotal/{print int($2/1024)}' /proc/meminfo)" -lt 3000 ] && ! swapon --show | grep -q .; then
  echo "Adding 2 GB swap…"
  fallocate -l 2G /swapfile && chmod 600 /swapfile && mkswap /swapfile >/dev/null && swapon /swapfile \
    && echo '/swapfile none swap sw 0 0' >> /etc/fstab || true
fi

mkdir -p "$DIR"
docker pull "$IMAGE"
run_setup() {
  docker run --rm "$@" -v "$DIR:/out" \
    -e MRA_DOMAIN -e MRA_PROFILE -e MRA_PASSWORD -e MRA_UI_LANG -e MRA_MODEL_MIRROR -e MRA_IMAGE="$IMAGE" \
    "$IMAGE" setup
}
# Under `curl … | sh` stdin is the script, so ask the questions on the terminal.
if [ -t 0 ]; then
  run_setup -it
elif (exec </dev/tty) 2>/dev/null; then
  run_setup -it </dev/tty
else
  run_setup
fi
cd "$DIR" && docker compose up -d
echo "Logs: cd $DIR && docker compose logs -f app"
