//! Read a deployment-generated seed from stdin. Print the public ID, or sign
//! only the initial registration for an explicitly pinned, fresh deployment.
use std::io::{self, Read};

use apa_kan_account::Seed;
use apa_kan_tx::{account_stream, TxPayload, TxSigner, GENESIS_PREV};

fn main() -> Result<(), &'static str> {
	let mut input = Vec::with_capacity(65);
	let mut seed = Seed::from_bytes([0; 32]);
	io::stdin().take(65).read_to_end(&mut input).map_err(|_| "cannot read seed")?;
	if hex::decode_to_slice(&input, &mut seed.0).is_err() {
		return Err("expected exactly 32 bytes encoded in hex");
	}
	input.fill(0);
	let signer = TxSigner::from_seed(&seed);
	let id = signer.account();
	let args: Vec<_> = std::env::args().skip(1).collect();
	match args.as_slice() {
		[] => println!("{}", id.to_hex()),
		[flag, pin, env]
			if flag == "--register-owner"
				&& pin == &id.to_hex()
				&& matches!(env.as_str(), "staging" | "production") =>
		{
			let tx = signer
				.sign(
					&format!("ododo-{env}-v1"),
					&account_stream(&id),
					0,
					GENESIS_PREV,
					TxPayload::AccountRegister { label: String::new() },
				)
				.map_err(|_| "could not sign initial registration")?;
			println!(
				"{}",
				serde_json::to_string(&tx).map_err(|_| "cannot serialize registration")?
			);
		}
		_ => return Err("expected matching owner ID and deployment environment"),
	}
	Ok(())
}
