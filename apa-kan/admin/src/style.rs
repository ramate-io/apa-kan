//! Public, bundled styling, scripts and sign-in artwork. Catalog images use the authenticated proxy.
use axum::extract::Path;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

pub async fn asset(Path(name): Path<String>) -> Response {
	macro_rules! portrait {
		($id:literal) => {
			("image/png", include_bytes!(concat!(env!("OUT_DIR"), "/", $id, ".png")))
		};
	}
	let (mime, bytes): (&str, &'static [u8]) = match name.as_str() {
		"display.ttf" => {
			("font/ttf", include_bytes!("../../game/assets/fonts/LiberationSerif-Bold.ttf"))
		}
		"text.ttf" => ("font/ttf", include_bytes!("../../game/assets/fonts/OpenSans-Regular.ttf")),
		"ododo.svg" => ("image/svg+xml", include_bytes!("../../game/assets/ododo.svg")),
		"captain.png" => portrait!("captain"),
		"tiblone.png" => portrait!("tiblone"),
		"hartish.png" => portrait!("hartish"),
		"westerlit.png" => portrait!("westerlit"),
		"tissen.png" => portrait!("tissen"),
		"tellbrok.png" => portrait!("tellbrok"),
		"magrenedl.png" => portrait!("magrenedl"),
		"nocunist.png" => portrait!("nocunist"),
		"admin.js" => ("text/javascript", include_bytes!("ui/admin.js")),
		"access.js" => ("text/javascript", include_bytes!("ui/access.js")),
		"packs.js" => ("text/javascript", include_bytes!("ui/packs.js")),
		"pass.js" => ("text/javascript", include_bytes!("ui/pass.js")),
		"ledger.js" => ("text/javascript", include_bytes!("ui/ledger.js")),
		"catalog.js" => ("text/javascript", include_bytes!("ui/catalog.js")),
		"editor.js" => ("text/javascript", include_bytes!("ui/editor.js")),
		_ => return StatusCode::NOT_FOUND.into_response(),
	};
	([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "public, max-age=3600")], bytes)
		.into_response()
}
