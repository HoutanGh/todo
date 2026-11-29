#!/bin/sh
# Builds Todo.app into dist/, signed to run on this Mac.
# Copy it into Applications with: cp -R dist/Todo.app /Applications/
set -eu
cd "$(dirname "$0")/.."

cargo build --release -p todo-app

app="dist/Todo.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/todo "$app/Contents/MacOS/todo"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Todo</string>
    <key>CFBundleDisplayName</key><string>Todo</string>
    <key>CFBundleIdentifier</key><string>local.todo</string>
    <key>CFBundleExecutable</key><string>todo</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>26.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature: enough to run on this Mac.
codesign --force --sign - "$app"
echo "Built $app"
