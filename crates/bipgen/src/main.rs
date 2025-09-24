extern crate bip39;
extern crate rand;

use bip39::{Language, Mnemonic};

fn main() {
    let mnemonic = Mnemonic::generate_in(Language::English, 24).expect("failed to generate");
    let phrase = mnemonic.words().collect::<Vec<_>>().join(" ");
    println!("{}", phrase);
}
