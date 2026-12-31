#!/usr/bin/env bash
# bundle-mac-app.sh — assemble build/DokkMac.app from a SwiftPM build
# (release by default; DOKK_APP_CONFIG=debug for the demo/dev app).
# No Xcode project required. Invoked by `make app` and `scripts/release.sh`.
# Honours DOKK_VERSION, DOKK_BUILD, DOKK_CODESIGN_IDENTITY, DOKK_APP_CONFIG.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

APP_NAME="DokkMac"
BUNDLE_ID="app.dokk.mac"          # keep stable: Keychain ACLs bind to this bundle id
EXECUTABLE="DokkMac"              # must match Package.swift executable product/target
VERSION="${DOKK_VERSION:-$(python3 scripts/version.py current)}"
BUILD_NUMBER="${DOKK_BUILD:-1}"
MIN_MACOS="26.0"
CODESIGN_IDENTITY="${DOKK_CODESIGN_IDENTITY:--}"   # "-" = ad-hoc; set a stable cert to avoid Keychain re-prompts
CONFIG="${DOKK_APP_CONFIG:-release}"   # debug = demo/dev app (DEBUG-only conveniences active)
OUT="build/${APP_NAME}.app"

command -v swift >/dev/null 2>&1 || { echo "error: swift not found (install Xcode CLT)" >&2; exit 1; }
if [[ ! -d apple/Binaries/DokkCore.xcframework ]] || ! compgen -G 'apple/Bindings/*.swift' >/dev/null; then
    echo "error: FFI artifacts missing; run 'make ffi' first (apple/Binaries/DokkCore.xcframework + apple/Bindings/*.swift)" >&2
    exit 1
fi

echo "==> swift build -c ${CONFIG} --product ${EXECUTABLE} (apple/)"
(
    cd apple
    swift build -c "${CONFIG}" --product "${EXECUTABLE}"
)
BIN_DIR="$(cd apple && swift build -c "${CONFIG}" --show-bin-path)"
BIN="${BIN_DIR}/${EXECUTABLE}"
[[ -x "$BIN" ]] || { echo "error: missing ${CONFIG} binary at $BIN" >&2; exit 1; }

rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"

# 1. Executable
cp "$BIN" "$OUT/Contents/MacOS/${EXECUTABLE}"
chmod +x "$OUT/Contents/MacOS/${EXECUTABLE}"

# 2. Fonts belong in Contents/Resources so codesign --strict can seal the bundle.
#    SwiftPM emits *.bundle next to the binary; do not copy those bundles to the
#    .app root. App code loads Fonts/ via DokkFontRegistration, not Bundle.module.
mkdir -p "$OUT/Contents/Resources/Fonts"
FONT_SRC=""
if [[ -d "$BIN_DIR/DokkApple_DokkMac.bundle/Fonts" ]]; then
    FONT_SRC="$BIN_DIR/DokkApple_DokkMac.bundle/Fonts"
elif [[ -d apple/macOS/Resources/Fonts ]]; then
    FONT_SRC="apple/macOS/Resources/Fonts"
fi
[[ -n "$FONT_SRC" ]] || { echo "error: bundled fonts not found" >&2; exit 1; }
cp "$FONT_SRC/"*.ttf "$OUT/Contents/Resources/Fonts/"
[[ -f "$OUT/Contents/Resources/Fonts/JetBrainsMono-Regular.ttf" ]] \
    || { echo "error: JetBrainsMono-Regular.ttf missing from app Resources" >&2; exit 1; }
[[ -f "$OUT/Contents/Resources/Fonts/JetBrainsMono-Bold.ttf" ]] \
    || { echo "error: JetBrainsMono-Bold.ttf missing from app Resources" >&2; exit 1; }

# 3. Optional icon placeholder (skip if assets/AppIcon.icns absent)
ICON_KEY=""
if [[ -f assets/AppIcon.icns ]]; then
    cp assets/AppIcon.icns "$OUT/Contents/Resources/AppIcon.icns"
    ICON_KEY='<key>CFBundleIconFile</key><string>AppIcon</string>'
fi

# 4. Info.plist (hand-written; SwiftPM never creates one)
cat > "$OUT/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>Dokk</string>
    <key>CFBundleExecutable</key><string>${EXECUTABLE}</string>
    <key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>Dokk</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleVersion</key><string>${BUILD_NUMBER}</string>
    ${ICON_KEY}
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
    <key>LSMinimumSystemVersion</key><string>${MIN_MACOS}</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
EOF
plutil -lint "$OUT/Contents/Info.plist" >/dev/null

# 5. Sign (ad-hoc by default; Apple Silicon requires a signature). Sign nested
#    code first if any is ever added, then the app bundle.
codesign --force --sign "${CODESIGN_IDENTITY}" --timestamp=none "$OUT"
codesign --verify --deep --strict "$OUT"

echo "==> ${OUT}"
echo "    open ${OUT}"