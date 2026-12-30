#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
SRC="${BOARDGAMEGROUP_DIR:-../boardgamegroup}/sdk/glue/platform-port.mjs"
if [ ! -f "$SRC" ]; then
  echo "找不到共用 platform-port glue，先確認 boardgamegroup repo 在同層" >&2
  exit 1
fi
cp "$SRC" rust/web/platform-port.mjs
echo "vendored platform-port.mjs $(sha256sum rust/web/platform-port.mjs | cut -d' ' -f1)"
