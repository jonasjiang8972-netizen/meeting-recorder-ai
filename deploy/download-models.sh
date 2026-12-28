#!/bin/sh
# Usage: download-models.sh <lite|full> <models_dir>
# Downloads the models the profile needs; skips files already present.
# MRA_MODEL_MIRROR=cn uses the ModelScope mirror for ASR packs (mainland China).
set -e
PROFILE="${1:-lite}"
DIR="${2:-./models}"
BIN="${MRA_SERVER_BIN:-mra-server}"
mkdir -p "$DIR"
MIRROR=""
[ "${MRA_MODEL_MIRROR}" = "cn" ] && MIRROR="--cn-mirror"
"$BIN" model-list "$PROFILE" $MIRROR | while IFS="$(printf '\t')" read -r url target; do
  case "$target" in
    *.tar.bz2) name="${target%.tar.bz2}"; done_marker="$DIR/$name" ;;
    *) done_marker="$DIR/$target" ;;
  esac
  if [ -e "$done_marker" ]; then continue; fi
  echo "downloading $target"
  tmp="$DIR/.part-$target"
  curl -fL --retry 3 -o "$tmp" "$url"
  case "$target" in
    *.tar.bz2)
      tar xjf "$tmp" -C "$DIR"
      rm -f "$tmp"
      # The tagger ships fp32 and int8; only int8 is used.
      rm -f "$DIR/sherpa-onnx-ced-mini-audio-tagging-2024-04-19/model.onnx"
      rm -rf "$DIR"/*/test_wavs
      ;;
    *) mv "$tmp" "$DIR/$target" ;;
  esac
done
echo "models ready in $DIR"
