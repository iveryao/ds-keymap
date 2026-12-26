#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="大帅映射.app"
SRC_APP="$ROOT_DIR/src-tauri/target/release/bundle/macos/$APP_NAME"
DEST_APP="/Applications/$APP_NAME"
OLD_APP="/Applications/ds-keymap.app"
SIGN_IDENTITY="${DS_KEYMAP_SIGN_IDENTITY:-ds-keymap Local Dev}"

if [ ! -d "$SRC_APP" ]; then
  echo "未找到构建产物：$SRC_APP，请先执行 npm run tauri build -- --bundles app"
  exit 1
fi

killall ds-keymap 2>/dev/null || true
sleep 0.3

# 清理更名前的旧版应用，避免应用程序目录出现重复项
if [ -d "$OLD_APP" ]; then
  rm -rf "$OLD_APP"
fi

rm -rf "$DEST_APP"
cp -R "$SRC_APP" "$DEST_APP"

if security find-identity -p codesigning 2>/dev/null | grep -Fq "$SIGN_IDENTITY"; then
  echo "使用本机固定签名证书：$SIGN_IDENTITY"
  codesign --force --deep --sign "$SIGN_IDENTITY" "$DEST_APP"
else
  echo "未检测到本机固定证书（$SIGN_IDENTITY），使用临时 ad-hoc 签名"
  codesign --force --deep --sign - "$DEST_APP"
fi

echo "已部署至：$DEST_APP"

# 清理编译目录里的临时 .app，避免 macOS 聚焦搜索和 App 抽屉显示两个重复图标
rm -rf "$SRC_APP"
