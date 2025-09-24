use crate::types::Block;

pub struct ConsensusEngine;

impl ConsensusEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn produce_block(&self) -> Block {
        Block::new(vec![])
    }
}
