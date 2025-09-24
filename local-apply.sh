#!/usr/bin/env bash
set -euo pipefail

# 📍 Settings
ARCH="x86_64"
CLUSTER_NAME="hydrakube"
CONTROLPLANE_IP="10.5.0.2"
OUT_DIR="./talos"
CONFIG_FILE="$OUT_DIR/controlplane.yaml"
NAMESPACE="kube-system"
BIPGEN="./target/x86_64-unknown-linux-musl/release/bipgen"
TARGET="${ARCH}-unknown-linux-musl"


if [ -z $BIPGEN ]; then
    MNEMONIC=$(./target/x86_64-unknown-linux-musl/bipgen --words 24)
else
    cargo build --release --target "$TARGET"
    MNEMONIC=$("$BIPGEN" --words 24)
fi

NAMESPACE=$NAMESPACE MNEMONIC=$MNEMONIC envsubst < 00-hydrakube-mnemonic.yaml | kubectl apply -f -
NAMESPACE=$NAMESPACE NODE_URL="ws://192.168.1.103:9944" envsubst < 01-hydrakube-agent.yaml | kubectl apply -f -
