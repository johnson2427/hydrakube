use crate::{consensus::ConsensusEngine, network::P2P, storage::Storage};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct Node {
    /// Wrap P2P in a Mutex<Arc<…>> so we can spawn and also call methods later if needed.
    p2p: Arc<Mutex<P2P>>,
    consensus: ConsensusEngine,
    storage: Storage,
}

impl Node {
    pub fn new() -> Self {
        Self {
            p2p: Arc::new(Mutex::new(P2P::new())),
            consensus: ConsensusEngine::new(),
            storage: Storage::new(),
        }
    }

    pub async fn run(&mut self) {
        // 1) Clone Arc<Mutex<P2P>> so the spawned task owns its own Arc.
        let p2p_clone = Arc::clone(&self.p2p);
        tokio::spawn(async move {
            // a) Lock the mutex to get ownership of P2P,
            // b) run the Swarm. Since Swarm never terminates, this task keeps running.
            let guard = p2p_clone.lock().await;
            guard.start().await;
        });

        // 2) Meanwhile, back in this task, you can continue producing & committing blocks:
        loop {
            // Example: produce a block every 5 seconds
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            let block = self.consensus.produce_block();
            self.storage.commit_block(&block);

            // If you ever need to call a P2P method, you’d also lock the mutex:
            // let mut guard = self.p2p.lock().await;
            // guard.broadcast_block(&block).await;
        }

        // If you instead want to exit eventually, break the loop or await a shutdown signal.
    }
}
