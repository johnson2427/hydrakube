use crate::types::Block;

pub struct Storage;

impl Storage {
    pub fn new() -> Self {
        Self
    }

    // A placeholder for "write block into sled/rocksdb/other storage"
    pub fn commit_block(&self, _block: &Block) {
        println!("Block committed to storage");
    }
}
