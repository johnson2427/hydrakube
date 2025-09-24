# HydraKube

## Useful Commands

```
talosctl edit machineconfig --nodes 10.5.0.2
```

```
substrate-contracts-node
```

```
mkdir -p certs
openssl req -x509 -newkey rsa:4096 -keyout certs/node.key -out certs/node.crt -days 365 -nodes -subj "/CN=node.local"
```
