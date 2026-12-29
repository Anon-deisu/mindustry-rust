#!/bin/sh
# Source: ios/robovm.xml
set -eu
assets="${MINDUSTRY_ASSETS:?Specify the staged Mindustry asset root}"
bundle="${TARGET_BUILD_DIR:?}/${UNLOCALIZED_RESOURCES_FOLDER_PATH:?}"

for file in bundles/bundle.properties bundles/global.properties contributors basepartnames locales logicids.dat sprites/logo.png; do
    if [ ! -f "$assets/$file" ]; then
        echo "error: missing staged Mindustry resource: $assets/$file" >&2
        exit 1
    fi
done

# Keep the Rust asset tree separate from Xcode's generated Info.plist and
# Assets.car. The original launch storyboard looks up "Logo" at the app root.
/usr/bin/ditto "$assets" "$bundle/assets"
/bin/cp "$assets/sprites/logo.png" "$bundle/Logo.png"
/bin/cp "$SRCROOT/../../../reference/Mindustry/ios/data/Assets.xcassets/AppIcon.appiconset/icon-72.png" "$bundle/icon-72.png"
