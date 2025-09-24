use futures::StreamExt;
use libp2p::identify::{Behaviour as IdentifyBehaviour, Config as IdentifyConfig};
use libp2p::{
    PeerId, Transport,
    core::upgrade,
    identity::Keypair,
    noise::{self, Config as NoiseConfig},
    swarm::{Config as SwarmConfig, NetworkBehaviour, Swarm, SwarmEvent},
    tcp::{Config as TcpConfig, tokio::Transport as TokioTcpTransport},
    yamux,
};

/// A simple wrapper that holds our PeerId and starts a libp2p Swarm.
pub struct P2P {
    id_keys: Keypair,
    peer_id: PeerId,
}

impl P2P {
    /// Generates a fresh Ed25519 keypair and prints the PeerId.
    pub fn new() -> Self {
        let id_keys = Keypair::generate_ed25519();
        let peer_id = PeerId::from(id_keys.public());
        println!("Local peer id: {peer_id}");
        Self { id_keys, peer_id }
    }

    /// Builds a transport (TCP + Noise + Yamux), wraps an Identify behaviour,
    /// and runs the swarm event loop.
    pub async fn start(&self) {
        // 1) Create a NoiseConfig from our Ed25519 identity.
        //    This is the v0.55‐style API: noise::Config::new(&id_keys).
        let peer_id = self.peer_id;
        let noise_config: NoiseConfig =
            noise::Config::new(&self.id_keys).expect("Noise config instantiation failed");

        // 3) Build a Tokio‐based TCP transport, upgrade to V1, add Noise + Yamux, and box it.
        let tcp_config = TcpConfig::default().nodelay(true);
        let transport = TokioTcpTransport::new(tcp_config)
            .upgrade(upgrade::Version::V1)
            .authenticate(noise_config)
            .multiplex(yamux::Config::default())
            .boxed(); // yields a `Boxed<(PeerId, StreamMuxerBox)>`

        // 4) Prepare an Identify behaviour (sends/receives our protocol name & public key).
        let identify_behaviour = IdentifyBehaviour::new(IdentifyConfig::new(
            "/mychain/1.0.0".into(),
            self.id_keys.public(),
        ));

        // 5) Wrap Identify into a single‐event enum so that #[derive(NetworkBehaviour)] compiles.
        #[derive(NetworkBehaviour)]
        #[behaviour(out_event = "IdentEvent")]
        struct MyBehaviour {
            identify: IdentifyBehaviour,
        }

        /// We need a single `OutEvent` for our behaviour. Here, we only expose Identify's events.
        enum IdentEvent {
            Identify(libp2p::identify::Event),
        }
        impl From<libp2p::identify::Event> for IdentEvent {
            fn from(e: libp2p::identify::Event) -> Self {
                IdentEvent::Identify(e)
            }
        }

        let behaviour = MyBehaviour {
            identify: identify_behaviour,
        };

        // 6) Create the Swarm, start listening on a random TCP port (0).
        let mut swarm = Swarm::new(
            transport,
            behaviour,
            peer_id,
            SwarmConfig::with_tokio_executor(),
        );
        let listen_addr = "/ip4/192.168.1.103/tcp/0".parse().unwrap();
        Swarm::listen_on(&mut swarm, listen_addr).expect("Failed to listen");

        println!("Swarm running (Peer ID: {peer_id})…");

        // 7) Event loop: print Identify and NewListenAddr events.
        loop {
            let event = swarm.select_next_some().await;
            match event {
                SwarmEvent::Behaviour(IdentEvent::Identify(evt)) => {
                    println!("Identify event: {evt:?}");
                }
                SwarmEvent::NewListenAddr { address, .. } => {
                    println!("Listening on: {address}");
                }
                _ => {}
            }
        }
    }
}
