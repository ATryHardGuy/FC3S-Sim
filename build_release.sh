#!/usr/bin/env bash
set -euo pipefail

ARG_IMG="${1:-}"
SRC_IMG=""

if [ -n "$ARG_IMG" ] && [ -f "$ARG_IMG" ]; then
  SRC_IMG="$ARG_IMG"
else
  for candidate in \
    "il_1588xN.4037194562_ture(1).png" \
    "$HOME/Downloads/il_1588xN.4037194562_ture(1).png" \
    "$HOME/Desktop/il_1588xN.4037194562_ture(1).png"
  do
    if [ -f "$candidate" ]; then
      SRC_IMG="$candidate"
      break
    fi
  done
fi

if [ -z "$SRC_IMG" ]; then
  SRC_IMG=$(find . "$HOME/Downloads" "$HOME/Desktop" -maxdepth 2 \( -iname "*rx7*" -o -iname "*fc3s*" -o -iname "*icon*" -o -iname "il_*" -o -iname "*.png" -o -iname "*.jpg" -o -iname "*.jpeg" \) 2>/dev/null | head -n 1 || true)
fi

if [ -z "$SRC_IMG" ] || [ ! -f "$SRC_IMG" ]; then
  echo "ERROR: Could not find an icon image file."
  echo "Usage: ./build_release.sh /path/to/icon.png"
  exit 1
fi

echo "Using icon image: $SRC_IMG"
cargo build --release

APP_DIR="dist/FC3S-Sim.app"
ICONSET_DIR="dist/AppIcon.iconset"
rm -rf "$APP_DIR" "$ICONSET_DIR" "dist/FC3S-Sim-macOS.zip" "dist/icon_1024.png"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$ICONSET_DIR"

# Convert source image to PNG first so sips handles any format reliably
sips -s format png "$SRC_IMG" --out "dist/icon_raw.png" >/dev/null
sips -z 1024 1024 "dist/icon_raw.png" --out "dist/icon_1024.png" >/dev/null
test -s "dist/icon_1024.png"

for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "dist/icon_1024.png" --out "$ICONSET_DIR/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "dist/icon_1024.png" --out "$ICONSET_DIR/icon_${size}x${size}@2x.png" >/dev/null
done

iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET_DIR" "dist/icon_1024.png" "dist/icon_raw.png"
test -s "$APP_DIR/Contents/Resources/AppIcon.icns"

cp target/release/fc3s-sim "$APP_DIR/Contents/MacOS/fc3s-sim"
chmod +x "$APP_DIR/Contents/MacOS/fc3s-sim"

cat << 'PLIST' > "$APP_DIR/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key>
  <string>fc3s-sim</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>com.marcusmoton.fc3s-sim</string>
  <key>CFBundleName</key>
  <string>FC3S-Sim</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
PLIST

touch "$APP_DIR"
(cd dist && zip -r -y FC3S-Sim-macOS.zip FC3S-Sim.app)
ls -lh "$APP_DIR/Contents/Resources/AppIcon.icns" dist/FC3S-Sim-macOS.zip
