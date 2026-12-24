// Keep the public sign-in illustration small without maintaining a duplicate asset set.
fn main() {
	let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
	for id in [
		"captain",
		"tiblone",
		"hartish",
		"westerlit",
		"tissen",
		"tellbrok",
		"magrenedl",
		"nocunist",
	] {
		let file = format!("../game/assets/characters/{id}.png");
		println!("cargo:rerun-if-changed={file}");
		image::open(file)
			.unwrap()
			.thumbnail(176, 176)
			.save(out.join(format!("{id}.png")))
			.unwrap();
	}
}
