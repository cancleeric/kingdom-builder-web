#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
GLUE="${BOARDGAMEGROUP_DIR:-../boardgamegroup}/sdk/glue"
SRC="$GLUE/platform-port.mjs"
if [ ! -f "$SRC" ]; then
  echo "找不到共用 platform-port glue，先確認 boardgamegroup repo 在同層" >&2
  exit 1
fi
cp "$SRC" rust/web/platform-port.mjs
echo "vendored platform-port.mjs $(sha256sum rust/web/platform-port.mjs | cut -d' ' -f1)"
cp "$GLUE/asset-manager.mjs" rust/web/asset-manager.mjs
cp "$GLUE/asset-manager.mjs" src/lib/asset-manager.mjs
cp "$GLUE/asset-manager.d.ts" src/lib/asset-manager.d.ts
echo "vendored asset-manager.mjs $(sha256sum rust/web/asset-manager.mjs | cut -d' ' -f1)"
