#[derive(Clone, Debug)]
pub struct Transaction {
    pub data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub transactions: Vec<Transaction>,
}

impl Block {
    pub fn new(transactions: Vec<Transaction>) -> Self {
        Self { transactions }
    }
}
