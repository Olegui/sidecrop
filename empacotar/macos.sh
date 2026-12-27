#!/usr/bin/env bash
# Gera target/pacotes/Sidecrop_Mac.dmg, para Intel e Apple Silicon.
set -euo pipefail
cd "$(dirname "$0")/.."
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=11.0
for alvo in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --target "$alvo"
done
pasta=target/pacotes/dmg
app=$pasta/Sidecrop.app/Contents
rm -rf target/pacotes
mkdir -p "$app/MacOS" "$app/Resources"
lipo -create -output "$app/MacOS/sidecrop" target/{aarch64,x86_64}-apple-darwin/release/sidecrop
cp assets/*-LICENSE "$app/Resources"

icones=target/pacotes/sidecrop.iconset
mkdir "$icones"
for lado in 16 32 128 256; do
    sips -z $lado $lado assets/logo.png --out "$icones/icon_${lado}x$lado.png" >/dev/null
    dobro=$((lado * 2))
    sips -z $dobro $dobro assets/logo.png --out "$icones/icon_${lado}x$lado@2x.png" >/dev/null
done
iconutil -c icns -o "$app/Resources/sidecrop.icns" "$icones"

cat > "$app/Info.plist" <<FIM
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Sidecrop</string>
<key>CFBundleIdentifier</key><string>br.com.assantech.sidecrop</string>
<key>CFBundleExecutable</key><string>sidecrop</string>
<key>CFBundleIconFile</key><string>sidecrop</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$versao</string>
<key>CFBundleVersion</key><string>$versao</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
FIM
# Sem conta de desenvolvedor da Apple, só a assinatura local, que o Apple Silicon exige para abrir.
codesign --force --sign - "$pasta/Sidecrop.app"
codesign --verify --strict "$pasta/Sidecrop.app"
ln -s /Applications "$pasta/Applications"
hdiutil create -volname Sidecrop -srcfolder "$pasta" -format UDZO -ov target/pacotes/Sidecrop_Mac.dmg
