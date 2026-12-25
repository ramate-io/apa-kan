//! Derive payment authority independently of the host header, frontend and webhook.
//! Never implement Debug for the credential container.
use std::{env, time::Duration};

pub struct Config {
	pub environment: String,
	pub mode: String,
	pub account: String,
	pub api_key: String,
	pub webhook_secret: String,
	pub origin: String,
	pub api_origin: String,
	pub enabled: bool,
}

fn local_origin(s: &str) -> bool {
	s.strip_prefix("http://127.0.0.1:")
		.and_then(|port| port.parse::<u16>().ok())
		.is_some_and(|p| p != 0)
}

impl Config {
	pub async fn load() -> Option<Self> {
		let managed = env::var_os("K_SERVICE").is_some();
		let project = if managed {
			let client = reqwest::Client::builder()
				.timeout(Duration::from_secs(2))
				.no_proxy()
				.redirect(reqwest::redirect::Policy::none())
				.build()
				.ok()?;
			let response = client
				.get("http://metadata.google.internal/computeMetadata/v1/project/project-id")
				.header("Metadata-Flavor", "Google")
				.send()
				.await
				.ok()?
				.error_for_status()
				.ok()?;
			if response.headers().get("Metadata-Flavor")?.to_str().ok()? != "Google" {
				return None;
			}
			Some(response.text().await.ok()?)
		} else {
			None
		};
		let read = |key: &str| env::var(key).unwrap_or_default();
		let secret = |key: &str, file: &str| {
			if managed {
				std::fs::read_to_string(format!("/var/run/ododo/{file}/value")).unwrap_or_default()
			} else {
				read(key)
			}
		};
		let cfg = Self {
			environment: read("ODODO_ENV"),
			mode: read("ODODO_PAYMENT_MODE"),
			account: secret("ODODO_STRIPE_ACCOUNT", "stripe-account"),
			api_key: secret("ODODO_STRIPE_KEY", "stripe-key"),
			webhook_secret: secret("ODODO_STRIPE_WEBHOOK", "stripe-webhook"),
			origin: read("APAKAN_CORS_ORIGINS"),
			api_origin: read("ODODO_API_ORIGIN"),
			enabled: read("ODODO_PURCHASES") == "1",
		};
		cfg.validate(
			project.as_deref(),
			&read("K_SERVICE"),
			&read("APAKAN_CHAIN_ID"),
			env::var_os("CI").is_some(),
		)
	}

	fn validate(
		mut self,
		project: Option<&str>,
		service: &str,
		chain: &str,
		ci: bool,
	) -> Option<Self> {
		let live = match (project, self.environment.as_str(), self.mode.as_str()) {
			(Some(project), env @ ("production" | "staging" | "preview"), mode) => {
				let live = env == "production";
				let domain = if live { "ododo.org".into() } else { format!("{env}.ododo.org") };
				if ci
					|| service != "ododo-server"
					|| project != format!("ododo-{env}-970923")
					|| chain != format!("ododo-{env}-v1")
					|| self.origin != format!("https://{domain}")
					|| self.api_origin != format!("https://api.{domain}")
					|| mode != if live { "live" } else { "sandbox" }
				{
					return None;
				}
				live
			}
			(None, "local" | "ci", mode @ ("mock" | "sandbox"))
				if service.is_empty()
					&& local_origin(&self.origin)
					&& local_origin(&self.api_origin) =>
			{
				if mode == "mock" {
					if !self.api_key.is_empty() || !self.webhook_secret.is_empty() {
						return None;
					}
					self.account = "mock".into();
					return Some(self);
				}
				false
			}
			_ => return None,
		};
		let valid = |value: &str, prefix: &str| {
			value
				.strip_prefix(prefix)
				.is_some_and(|s| s.len() >= 12 && s.bytes().all(|c| c.is_ascii_alphanumeric()))
		};
		if !valid(&self.account, "acct_")
			|| !valid(&self.webhook_secret, "whsec_")
			|| !(if live {
				valid(&self.api_key, "rk_live_")
			} else {
				valid(&self.api_key, "rk_test_")
					|| (project.is_none() && valid(&self.api_key, "sk_test_"))
			}) {
			return None;
		}
		Some(self)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	fn config(env: &str, live: bool) -> Config {
		let domain =
			if env == "production" { "ododo.org".to_owned() } else { format!("{env}.ododo.org") };
		Config {
			environment: env.into(),
			mode: if live { "live" } else { "sandbox" }.into(),
			account: format!("acct_{}", "A".repeat(16)),
			api_key: format!("rk_{}_{}", if live { "live" } else { "test" }, "B".repeat(30)),
			webhook_secret: format!("whsec_{}", "C".repeat(30)),
			origin: format!("https://{domain}"),
			api_origin: format!("https://api.{domain}"),
			enabled: true,
		}
	}
	#[test]
	fn live_requires_production_project_chain_mode_hosts_and_key() {
		for env in ["staging", "production", "preview", "local", "ci", "unknown"] {
			for live in [false, true] {
				let project = format!("ododo-{env}-970923");
				let chain = format!("ododo-{env}-v1");
				let valid = |cfg: Config| {
					cfg.validate(Some(&project), "ododo-server", &chain, false).is_some()
				};
				assert_eq!(
					valid(config(env, live)),
					matches!((env, live), ("production", true) | ("staging" | "preview", false))
				);
				let mut swapped = config(env, live);
				swapped.api_key = config(env, !live).api_key;
				assert!(!valid(swapped));
				assert!(config(env, live)
					.validate(Some(&project), "ododo-server", &chain, true)
					.is_none());
				assert!(config(env, live).validate(None, "", &chain, false).is_none());
				assert!(config(env, live)
					.validate(Some(&project), "ododo-server", "wrong", false)
					.is_none());
			}
		}
		assert!(config("production", true)
			.validate(Some("ododo-staging-970923"), "ododo-server", "ododo-production-v1", false)
			.is_none());
	}
}
