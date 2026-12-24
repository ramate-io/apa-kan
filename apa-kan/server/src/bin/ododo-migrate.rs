use apa_kan_server::{games::chain_id_from_env, migrations};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	let database = std::env::var("APA_KAN_DATABASE_URL")?;
	let phase = std::env::args().nth(1).ok_or("expected pre, post, audit or contract")?;
	migrations::run(&database, &chain_id_from_env(), &phase).await
}
