use apa_kan_tx::{game::replay, SignedTx};
fn main() {
	let mut args = std::env::args().skip(1);
	let file = args.next().unwrap();
	let input: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
	let txs: Vec<SignedTx> = serde_json::from_value(input["txs"].clone()).unwrap();
	let chain = &txs[0].body.chain;
	for n in 1..=txs.len() {
		let s = replay(chain, &txs[..n]).unwrap().unwrap();
		let view = s.view();
		assert_eq!(view.v, 3);
		if n == txs.len() {
			assert_eq!(s.head, input["head"]);
			assert!(view.result.is_some());
		}
		println!("{}", serde_json::to_string(&view).unwrap());
	}
}
