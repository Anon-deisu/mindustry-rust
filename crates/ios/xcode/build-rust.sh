#!/bin/sh
set -eu
cd "$SRCROOT/../../.."
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/target"

# A simulator release may request both Intel and Apple Silicon. Build the
# static lib for each Xcode architecture, keeping device binaries separate.
set --
for arch in $ARCHS; do
    case "$PLATFORM_NAME:$arch" in
        iphoneos:arm64) target=aarch64-apple-ios ;;
        iphonesimulator:arm64) target=aarch64-apple-ios-sim ;;
        iphonesimulator:x86_64) target=x86_64-apple-ios ;;
        *) echo "error: unsupported iOS architecture $PLATFORM_NAME/$arch" >&2; exit 1 ;;
    esac
    case "$CONFIGURATION" in
        Debug) profile=debug; build_flag='' ;;
        Release) profile=release; build_flag='--release' ;;
    esac
    cargo build --locked --target "$target" -p mindustry-ios $build_flag
    set -- "$@" "$CARGO_TARGET_DIR/$target/$profile/libmindustry_ios.a"
done
xcrun lipo -create "$@" -output "$MINDUSTRY_CLIENT_LIBRARY"
