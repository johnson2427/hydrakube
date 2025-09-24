mod consensus;
mod network;
mod node;
mod storage;
mod types;

use node::Node;

#[tokio::main]
async fn main() {
    let mut node = Node::new();
    node.run().await;
}
