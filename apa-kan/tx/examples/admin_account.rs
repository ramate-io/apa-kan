//! Read exactly 64 hex characters from stdin. Print only the public account ID.
use std::io::{self, Read};

use apa_kan_account::Seed;
use apa_kan_tx::TxSigner;

fn main() -> Result<(), &'static str> {
	let mut input = Vec::with_capacity(65);
	let mut seed = Seed::from_bytes([0; 32]);
	io::stdin().take(65).read_to_end(&mut input).map_err(|_| "cannot read seed")?;
	if hex::decode_to_slice(&input, &mut seed.0).is_err() {
		return Err("expected exactly 32 bytes encoded in hex");
	}
	input.fill(0);
	println!("{}", TxSigner::from_seed(&seed).account().to_hex());
	Ok(())
}
