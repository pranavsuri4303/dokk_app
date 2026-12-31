#!/usr/bin/env bash
# bundle-ios-sim.sh — build iOS simulator .app from SwiftPM cross-compile.
# No Xcode project required. Invoked by `make ios-sim` and `scripts/release.sh`.
# Honours DOKK_VERSION, DOKK_BUILD.
# Output: build/DokkiOS-sim.app (flat iOS bundle, codesigned ad-hoc).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

PRODUCT="DokkiOS"                                  # SwiftPM executable product name
BUNDLE_ID="app.dokk.ios"
VERSION="${DOKK_VERSION:-$(python3 scripts/version.py current)}"
BUILD_NUMBER="${DOKK_BUILD:-1}"
TRIPLE="arm64-apple-ios26.0-simulator"
SDK="$(xcrun --sdk iphonesimulator --show-sdk-path)"
MIN_IOS="26.0"
OUT="build/DokkiOS-sim.app"

command -v swift >/dev/null 2>&1 || { echo "error: swift not found (install Xcode CLT)" >&2; exit 1; }
command -v xcrun >/dev/null 2>&1 || { echo "error: xcrun not found (install Xcode CLT)" >&2; exit 1; }
if [[ ! -d apple/Binaries/DokkCore.xcframework ]] || ! compgen -G 'apple/Bindings/*.swift' >/dev/null; then
    echo "error: FFI artifacts missing; run 'make ffi' first (apple/Binaries/DokkCore.xcframework + apple/Bindings/*.swift)" >&2
    exit 1
fi

echo "==> swift build -c debug --product ${PRODUCT} (iOS simulator, triple ${TRIPLE})"
(
    cd apple
    swift build -c debug --product "${PRODUCT}" --triple "${TRIPLE}" --sdk "${SDK}"
)
BIN_DIR="$(cd apple && swift build -c debug --product "${PRODUCT}" --triple "${TRIPLE}" --sdk "${SDK}" --show-bin-path)"
BIN="${BIN_DIR}/${PRODUCT}"
[[ -x "$BIN" ]] || { echo "error: missing simulator binary at $BIN" >&2; exit 1; }

# Flat iOS bundle (binary + Info.plist + fonts at app root)
rm -rf "$OUT"
mkdir -p "$OUT/Fonts"

cp "$BIN" "$OUT/${PRODUCT}"

FONT_SRC=""
if [[ -d "$BIN_DIR/DokkApple_DokkiOS.bundle/Fonts" ]]; then
    FONT_SRC="$BIN_DIR/DokkApple_DokkiOS.bundle/Fonts"
elif [[ -d apple/iOS/Resources/Fonts ]]; then
    FONT_SRC="apple/iOS/Resources/Fonts"
fi
[[ -n "$FONT_SRC" ]] || { echo "error: bundled fonts not found" >&2; exit 1; }
cp "$FONT_SRC/"*.ttf "$OUT/Fonts/"
[[ -f "$OUT/Fonts/JetBrainsMono-Regular.ttf" ]] \
    || { echo "error: JetBrainsMono-Regular.ttf missing from sim app" >&2; exit 1; }
[[ -f "$OUT/Fonts/JetBrainsMono-Bold.ttf" ]] \
    || { echo "error: JetBrainsMono-Bold.ttf missing from sim app" >&2; exit 1; }

cat > "$OUT/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleDisplayName</key><string>Dokk</string>
<key>CFBundleExecutable</key><string>${PRODUCT}</string>
<key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleName</key><string>Dokk</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${VERSION}</string>
<key>CFBundleVersion</key><string>${BUILD_NUMBER}</string>
<key>LSRequiresIPhoneOS</key><true/>
<key>MinimumOSVersion</key><string>${MIN_IOS}</string>
<key>UILaunchScreen</key><dict/>
<key>UISupportedInterfaceOrientations</key><array>
  <string>UIInterfaceOrientationPortrait</string>
</array>
</dict></plist>
EOF
plutil -lint "$OUT/Info.plist" >/dev/null

# Ad-hoc codesign, NO entitlements: fake-team application-identifier /
# keychain-access-groups make SpringBoard deny launch (FBSOpenApplication
# error 1), and the sim keychain needs a real dev-team signature anyway
# (-34018 ad-hoc). DEBUG sim builds use FileSessionStore behind the
# DokkSessionStore seam instead of the Keychain.
codesign --force --sign - --timestamp=none "$OUT"
codesign --verify --deep --strict "$OUT"

echo "==> ${OUT}"