//! Exercise a fresh unprivileged signer against an Ododo release.
//! With CHECK_RESTART=1, wait for a service restart and verify account persistence.
#[path = "../src/client.rs"]
#[allow(dead_code)]
mod client;

use apa_kan_account::Seed;
use std::time::Duration;

#[tokio::main]
async fn main() {
	let root = match std::env::var("ODODO_ENV").as_deref() {
		Ok("staging") => "https://api.staging.ododo.org",
		Ok("production") => "https://api.ododo.org",
		_ => panic!("Select staging or production"),
	};
	let api = client::Api::new(root.into());
	let seed = Seed::random();
	let (id, token, _, elevated) = api.sign_in(&seed, None).await.expect("sign in");
	assert!(!elevated, "a new player was given admin rights");
	let http = reqwest::Client::new();
	let me = || http.get(format!("{root}/v1/auth/me")).bearer_auth(&token);
	assert_eq!(me().send().await.unwrap().status(), 200);
	let denied = http
		.get(format!("{root}/v1/admin/characters"))
		.bearer_auth(&token)
		.send()
		.await
		.unwrap();
	assert_eq!(denied.status(), 403);
	println!("Player signed in. Admin access denied. Public account {id}");
	if std::env::var("CHECK_RESTART").as_deref() == Ok("1") {
		for _ in 0..120 {
			tokio::time::sleep(Duration::from_secs(5)).await;
			if me().send().await.is_ok_and(|response| response.status() == 401) {
				let profile = http.get(format!("{root}/v1/accounts/{id}")).send().await.unwrap();
				assert_eq!(profile.status(), 200);
				let (after, _, _, privileged) =
					api.sign_in(&seed, None).await.expect("sign in again");
				assert_eq!(after, id);
				assert!(!privileged);
				println!(
					"Restart invalidated old session. Profile persisted and login succeeded again."
				);
				return;
			}
		}
		panic!("Session still present after ten minutes");
	}
}
