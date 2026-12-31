#!/bin/sh
# Bouture.app à partir de l'exécutable : sh paquet/mac.sh CHEMIN/bouture DOSSIER
set -e
A="$2/Bouture.app/Contents"; mkdir -p "$A/MacOS" "$A/Resources"
cp "$1" "$A/MacOS/bouture"; chmod +x "$A/MacOS/bouture"
S="$(mktemp -d)/b.iconset"; mkdir -p "$S"
for n in 16 32 128 256 512; do
  sips -z $n $n assets/logo-1024.png --out "$S/icon_${n}x${n}.png" >/dev/null
  sips -z $((n*2)) $((n*2)) assets/logo-1024.png --out "$S/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$S" -o "$A/Resources/bouture.icns"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$A/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Bouture</string>
<key>CFBundleDisplayName</key><string>Bouture</string>
<key>CFBundleIdentifier</key><string>io.github.kenzoob.bouture</string>
<key>CFBundleExecutable</key><string>bouture</string>
<key>CFBundleIconFile</key><string>bouture</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$V</string>
<key>CFBundleVersion</key><string>$V</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Pour enregistrer ta voix.</string>
<key>NSCameraUsageDescription</key><string>Pour te filmer.</string>
</dict></plist>
P
codesign --force --deep -s - "$2/Bouture.app"
