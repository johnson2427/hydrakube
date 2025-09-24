extern crate bip39;
extern crate rand;

use anyhow::Result;
use bip39::Mnemonic;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{env, fs, str::FromStr};
use subxt::{OnlineClient, PolkadotConfig};
use subxt_signer::sr25519::Keypair;
use uuid::Uuid;

const SEED_PATH: &str = "/etc/hydrakube/phrase";

#[derive(Debug, Serialize)]
struct ClusterMetadata {
    cpu_millis: u64,
    memory_bytes: u64,
    geo_region: String,
    geo_country: String,
    cpu_flops: u64,
    access_url: String, // CDN URL where the kubeconfig will be downloadable
    signature: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("[Hydrakube Agent] Booting...");
    // Collect system metadata
    let cpu_millis = 4000; // Placeholder (4 cores)
    let memory_bytes = 16 * 1024 * 1024 * 1024; // 16 GB
    let geo_region = "us-east-1".to_string();
    let geo_country = "US".to_string();
    let cpu_flops = 128_000_000_000; // 128 GFLOPS (fake)

    // Simulate Talos kubeconfig CDN link
    let cluster_id = Uuid::new_v4().to_string();
    let access_url = format!(
        "https://cdn.hydrakube.net/kubeconfigs/{}/kubeconfig.enc",
        cluster_id
    );

    let phrase = fs::read_to_string(SEED_PATH)?.trim().to_string();
    let mnemonic =
        Mnemonic::from_str(&phrase).map_err(|_| anyhow::anyhow!("Invalid mnemonic phrase"))?;
    let keypair =
        Keypair::from_phrase(&mnemonic, None).expect("Failed to create keypair from mnemonic");

    // Serialize and hash for signature
    let mut metadata = ClusterMetadata {
        cpu_millis,
        memory_bytes,
        geo_region,
        geo_country,
        cpu_flops,
        access_url,
        signature: String::new(), // Placeholder for now
    };

    let serialized = serde_json::to_vec(&metadata)?;
    let hash = Sha256::digest(&serialized);
    let signature = keypair.sign(&hash);
    metadata.signature = hex::encode(signature);

    // Submit to chain
    let node_url = env::var("NODE_URL").unwrap_or_else(|_| "ws://127.0.0.1:9944".to_string());
    let _api = OnlineClient::<PolkadotConfig>::from_insecure_url(&node_url).await?;

    println!(
        "Registering cluster with access_url: {}",
        metadata.access_url
    );
    // TODO: Call pallet register_cluster(metadata_signed) here

    Ok(())
}
