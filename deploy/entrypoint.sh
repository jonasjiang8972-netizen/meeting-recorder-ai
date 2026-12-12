#!/bin/sh
# Downloads models on first start (into the /models volume), then runs the server.
set -e
if [ "$1" = "setup" ]; then exec /usr/local/bin/setup.sh; fi
if [ "${MRA_ASR}" = "local" ] || [ "${MRA_DIARIZATION:-on}" != "off" ]; then
  /usr/local/bin/download-models.sh "${MRA_PROFILE:-lite}" "${MRA_MODELS_DIR:-/models}"
fi
exec /usr/local/bin/mra-server "$@"
