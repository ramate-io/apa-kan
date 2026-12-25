use apa_kan_server::{games::chain_id_from_env, migrations};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	let database = std::env::var("APA_KAN_DATABASE_URL")?;
	let mut args = std::env::args().skip(1);
	let phase = args.next().ok_or("expected pre, post, audit, contract or access-check")?;
	if phase == "access-check" {
		let owner = args.next().ok_or("missing pinned public account ID")?;
		let operator = args.next().ok_or("missing public operator ID")?;
		return migrations::check_access(&database, &chain_id_from_env(), &owner, &operator).await;
	}
	migrations::run(&database, &chain_id_from_env(), &phase).await
}
