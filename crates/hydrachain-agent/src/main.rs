use bincode::{Decode, Encode};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use futures::StreamExt;
use libp2p::identify::{Behaviour as IdentifyBehaviour, Config as IdentifyConfig};
use libp2p::{
    Multiaddr, PeerId, Transport,
    core::upgrade,
    identity::Keypair as Libp2pKeypair,
    noise::{self, Config as NoiseConfig},
    swarm::{Config as SwarmConfig, NetworkBehaviour, Swarm, SwarmEvent},
    tcp::{Config as TcpConfig, tokio::Transport as TokioTcpTransport},
    yamux,
};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::{
    fs,
    net::UdpSocket,
    time::{SystemTime, UNIX_EPOCH},
};

/// Structure to hold node registration data.
#[derive(Serialize, Deserialize, Debug, Encode, Decode)]
pub struct NodeRegistration {
    pub node_id: String,
    pub cpu_cores: u16,
    pub cpu_flops: u64,
    pub ram_total_mb: u64,
    pub ram_speed_mhz: u32,
    pub geolocation: (f64, f64),
    pub timestamp: u64,
    pub pubkey: [u8; 32],
    pub signature: Vec<u8>,
}

#[tokio::main]
async fn main() {
    // 1) Collect node metadata
    let cpu_cores = get_cpu_cores();
    let cpu_flops = estimate_cpu_flops(cpu_cores);
    let ram_mb = get_ram_mb();
    let ram_speed = get_ram_speed_mhz();
    let geo = get_geolocation();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();

    // Attempt to load from the read‐only Secret first:
    let secret_path = "/etc/agent-key/agent-key";
    let storage_path = "/keys/agent-key";

    let signing_key = if std::path::Path::new(secret_path).exists() {
        // Load from /etc/agent-key/agent-key
        let bytes =
            std::fs::read(secret_path).expect("Failed to read key from /etc/agent-key/agent-key");
        assert!(bytes.len() == 32, "Secret key must be exactly 32 bytes");
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&bytes);
        ed25519_dalek::SigningKey::from_bytes(&arr)
    } else if std::path::Path::new(storage_path).exists() {
        // Load from /keys/agent-key
        let bytes = std::fs::read(storage_path).expect("Failed to read key from /keys/agent-key");
        assert!(bytes.len() == 32, "Stored key must be exactly 32 bytes");
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&bytes);
        ed25519_dalek::SigningKey::from_bytes(&arr)
    } else {
        // Neither exists, so generate a new one and write it to /keys/agent-key
        let mut csprng = rand::rngs::OsRng; // ensure OsRng is from rand_core v0.6.x
        let sk = ed25519_dalek::SigningKey::generate(&mut csprng);
        let sk_bytes = sk.to_bytes();

        // Make sure the directory /keys exists and is writable:
        std::fs::create_dir_all("/keys").unwrap();
        std::fs::write(storage_path, sk_bytes).expect("Failed to save new key to /keys/agent-key");
        sk
    };

    let verifying_key: VerifyingKey = signing_key.verifying_key();
    let pub_bytes: [u8; 32] = verifying_key.to_bytes();

    // 3) Derive a unique node_id (POD_NAME env var or hostname fallback)
    let node_id = std::env::var("POD_NAME")
        .unwrap_or_else(|_| hostname::get().unwrap().to_string_lossy().into_owned());

    // 4) Build & sign NodeRegistration payload
    let mut payload = NodeRegistration {
        node_id: node_id.clone(),
        cpu_cores,
        cpu_flops,
        ram_total_mb: ram_mb,
        ram_speed_mhz: ram_speed,
        geolocation: geo,
        timestamp,
        pubkey: pub_bytes,
        signature: Vec::new(),
    };

    // Serialize fields (except `signature`) for signing
    let mut buf = [0u8; 512]; // Adjust size as needed
    let length = bincode::encode_into_slice(
        (
            &payload.node_id,
            &payload.cpu_cores,
            &payload.cpu_flops,
            &payload.ram_total_mb,
            &payload.ram_speed_mhz,
            &payload.geolocation,
            &payload.timestamp,
            &payload.pubkey,
        ),
        &mut buf,
        bincode::config::standard(),
    )
    .expect("Failed to serialize payload for signing");

    let msg = &buf[..length];

    // Sign with the Ed25519 signing key
    let sig: Signature = signing_key.sign(msg);
    payload.signature = sig.to_bytes().to_vec();

    // Serialize the complete payload to send on-chain
    let mut buf2 = [0u8; 1024]; // Adjust size as needed
    let tx_len = bincode::encode_into_slice(&payload, &mut buf2, bincode::config::standard())
        .expect("Failed to serialize NodeRegistration payload");
    let tx_bytes = &buf2[..tx_len];

    // 5) Build a libp2p Swarm to submit the transaction
    let id_keys = Libp2pKeypair::generate_ed25519();
    let agent_peer_id = PeerId::from(id_keys.public());
    println!("Agent libp2p PeerId: {agent_peer_id}");

    // Noise config from the same libp2p identity
    let noise_cfg: NoiseConfig =
        noise::Config::new(&id_keys).expect("Failed to create NoiseConfig");

    // Build a Tokio TCP transport, upgrade to V1, add Noise + Yamux, then box it
    let tcp_cfg = TcpConfig::default().nodelay(true);
    let transport = TokioTcpTransport::new(tcp_cfg)
        .upgrade(upgrade::Version::V1)
        .authenticate(noise_cfg)
        .multiplex(yamux::Config::default())
        .boxed(); // yields Boxed<(PeerId, StreamMuxerBox)>

    // Identify behaviour: advertise our protocol and public key
    let identify_behaviour = IdentifyBehaviour::new(IdentifyConfig::new(
        "/hydrachain/agent/1.0".into(),
        id_keys.public(),
    ));

    #[derive(NetworkBehaviour)]
    #[behaviour(out_event = "AgentEvent")]
    struct AgentBehaviour {
        identify: IdentifyBehaviour,
    }

    enum AgentEvent {
        Identify(libp2p::identify::Event),
    }
    impl From<libp2p::identify::Event> for AgentEvent {
        fn from(e: libp2p::identify::Event) -> Self {
            AgentEvent::Identify(e)
        }
    }

    let behaviour = AgentBehaviour {
        identify: identify_behaviour,
    };

    // Create the Swarm (transport, behaviour, peer_id, and default config)
    let mut swarm = Swarm::new(
        transport,
        behaviour,
        agent_peer_id,
        SwarmConfig::with_tokio_executor(),
    );

    // Dial the bootstrap validator (from BOOTSTRAP_ADDR env var)
    let bootstrap_addr: String =
        std::env::var("BOOTSTRAP_ADDR").expect("BOOTSTRAP_ADDR must be set");
    let ma: Multiaddr = bootstrap_addr.parse().expect("Invalid BOOTSTRAP_ADDR");
    swarm
        .dial(ma.clone())
        .expect("Failed to dial bootstrap peer");
    println!("Dialed bootstrap {ma}");

    // 6) Event loop: once we Identify the peer, we’d send tx_bytes
    loop {
        let event = swarm.select_next_some().await;
        match event {
            SwarmEvent::Behaviour(AgentEvent::Identify(evt)) => {
                if let libp2p::identify::Event::Received { peer_id, info, .. } = evt {
                    println!(
                        "Identified {}: protocols={:?}, observed_addr={:?}",
                        peer_id, info.protocols, info.observed_addr
                    );
                    // Here you would open a substream on "/hydrachain/tx/1.0" and send `tx_bytes`.
                    println!("Would send {} bytes to {peer_id}", tx_bytes.len());
                }
            }
            SwarmEvent::NewListenAddr { address, .. } => {
                println!("Agent listening on {address}");
            }
            _ => {}
        }
    }
}

// ─── Helper functions ───────────────────────────────────────────────────

fn get_cpu_cores() -> u16 {
    let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    info.lines()
        .filter(|l| l.starts_with("processor"))
        .count()
        .min(u16::MAX as usize) as u16
}

fn estimate_cpu_flops(cores: u16) -> u64 {
    (cores as u64) * 50_000_000_000u64
}

fn get_ram_mb() -> u64 {
    let info = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    for line in info.lines() {
        if line.starts_with("MemTotal") {
            if let Some(kb_str) = line.split_whitespace().nth(1) {
                if let Ok(kb) = kb_str.parse::<u64>() {
                    return kb / 1024;
                }
            }
        }
    }
    0
}

fn get_ram_speed_mhz() -> u32 {
    // Placeholder; replace with dmidecode parsing if available
    2666
}

fn get_geolocation() -> (f64, f64) {
    // 1) Discover public IP via UDP “trick”
    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    socket.connect("8.8.8.8:80").unwrap();
    let ip = socket.local_addr().unwrap().ip().to_string();

    // 2) Query ip-api.com for lat/lon
    let url = format!("http://ip-api.com/json/{}?fields=lat,lon", ip);
    let resp: JsonValue = reqwest::blocking::get(&url)
        .and_then(|r| r.json())
        .unwrap_or_else(|_| serde_json::json!({ "lat": 0.0, "lon": 0.0 }));

    let lat = resp.get("lat").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let lon = resp.get("lon").and_then(|v| v.as_f64()).unwrap_or(0.0);
    (lat, lon)
}
