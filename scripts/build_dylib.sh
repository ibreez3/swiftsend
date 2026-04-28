#!/bin/bash
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
DYLIB_NAME="libswiftsend_core.dylib"
BUILD_DIR="$PROJECT_ROOT/target/debug"
OUTPUT_DIR="$PROJECT_ROOT/clients/macos/SwiftSend"

echo "Building Rust core library..."
cargo build -p swiftsend-core --features ""

echo "Copying $DYLIB_NAME to $OUTPUT_DIR"
cp "$BUILD_DIR/$DYLIB_NAME" "$OUTPUT_DIR/"

echo "Done. $DYLIB_NAME is ready for Xcode."
