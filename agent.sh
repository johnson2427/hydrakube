#!/usr/bin/env bash

set -euo pipefail

### Constants
ARCH="x86_64"
TARGET="${ARCH}-unknown-linux-musl"
BINARY_NAME="agent"
BUILD_DIR="$(pwd)/target/$TARGET/release"
DEPLOY_DIR="/var/hydrakube"

### Step 1: Build the agent binary statically for Talos
echo "🔧 Building Hydrakube agent binary for Talos..."
cargo build --release --target $TARGET

### Step 2: Prepare Talos bind-mount directory on host
echo "📦 Preparing bind-mount directory: $DEPLOY_DIR"
echo "$BUILD_DIR/$BINARY_NAME"
sudo mkdir -p $DEPLOY_DIR
sudo cp "$BUILD_DIR/$BINARY_NAME" "$DEPLOY_DIR/$BINARY_NAME"
sudo chmod +x "$DEPLOY_DIR/$BINARY_NAME"

docker build -t localhost:5000/hydrakube-agent:latest .
docker push localhost:5000/hydrakube-agent:latest

