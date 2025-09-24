#!/usr/bin/env bash
set -euo pipefail

if command -v yq &> /dev/null; then
    echo "✅ yq is installed"
else
    echo "❌ yq is not installed. Attempting to install."
    sudo wget https://github.com/mikefarah/yq/releases/latest/download/yq_linux_amd64 -O /usr/local/bin/yq
    sudo chmod +x /usr/local/bin/yq
fi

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

# 📁 Generate Talos configs
mkdir -p "$OUT_DIR"
talosctl gen config --version v1alpha1 "$CLUSTER_NAME" https://$CONTROLPLANE_IP:6443 --output-dir "$OUT_DIR" --force

echo "🧼 Removing existing inlineManifests from $CONFIG_FILE..."
yq eval 'del(.cluster.inlineManifests)' -i "$CONFIG_FILE"
echo "🧼 Removing existing extraManifests from $CONFIG_FILE..."
yq eval 'del(.cluster.extraManifests)' -i "$CONFIG_FILE"

SECRET=$(cat 00-hydrakube-mnemonic.yaml)
AGENT=$(cat 01-hydrakube-agent.yaml)

# 🧬 Inject extraManifests
cat >> "$OUT_DIR/controlplane.yaml" <<EOF
  extraManifests:
    - https://raw.githubusercontent.com/cilium/cilium/1.17.4/Documentation/installation/kind-config.yaml
  inlineManifests:
    - name: 00-hydrakube-mnemonic.yaml
      contents: |
        apiVersion: v1
        kind: Secret
        metadata:
          name: hydrakube-mnemonic
          namespace: $NAMESPACE
        type: Opaque
        stringData:
          phrase: "$MNEMONIC"
    - name: 01-hydrakube-agent.yaml
      contents: |
        apiVersion: apps/v1
        kind: DaemonSet
        metadata:
          name: hydrakube-agent
          namespace: $NAMESPACE
        spec:
          selector:
            matchLabels:
              app: hydrakube-agent
          template:
            metadata:
              labels:
                app: hydrakube-agent
            spec:
              containers:
                - name: agent
                  image: hydrakube-agent:latest
                  volumeMounts:
                    - name: mnemonic
                      mountPath: /etc/hydrakube
                      readOnly: true
              volumes:
                - name: mnemonic
                  secret:
                    secretName: hydrakube-mnemonic
EOF

# 🧪 Output mnemonic for backup
echo "✅ Mnemonic for cluster identity:\n$MNEMONIC"
echo "🛠 Now apply the config using:"
echo "talosctl apply-config -n $CONTROLPLANE_IP -f $OUT_DIR/controlplane.yaml"
echo "talosctl bootstrap"
