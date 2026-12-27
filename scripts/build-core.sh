#!/bin/sh
# Builds the Rust core as build/lib/libc64.a (and mac64-cli).
#   scripts/build-core.sh              this Mac's architecture
#   PROFILE=quick scripts/build-core.sh  the same, in seconds, and a little slower to run
#   UNIVERSAL=1 scripts/build-core.sh  Apple silicon and Intel
set -e
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=26.0
mkdir -p build/lib build/bin
if [ -n "$UNIVERSAL" ]; then
    for t in aarch64-apple-darwin x86_64-apple-darwin; do cargo build --release --target $t -p c64-ffi -p mac64-cli; done
    lipo -create target/aarch64-apple-darwin/release/libc64.a target/x86_64-apple-darwin/release/libc64.a -output build/lib/libc64.new
    lipo -create target/aarch64-apple-darwin/release/mac64-cli target/x86_64-apple-darwin/release/mac64-cli -output build/bin/mac64-cli
else
    PROFILE=${PROFILE:-release}
    cargo build --profile "$PROFILE" -p c64-ffi -p mac64-cli
    cp "target/$PROFILE/libc64.a" build/lib/libc64.new
    cp "target/$PROFILE/mac64-cli" build/bin/
fi
# SwiftPM doesn't notice when a library it links changes, so make it link again.
if cmp -s build/lib/libc64.new build/lib/libc64.a; then
    rm build/lib/libc64.new
else
    mv build/lib/libc64.new build/lib/libc64.a
    rm -f .build/out/Products/*/Mac64 .build/out/Products/*/mac64-mcp
    rm -rf .build/out/Products/*/*.xctest
fi
