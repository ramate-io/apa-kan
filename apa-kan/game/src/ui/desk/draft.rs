//! Only totals for the acting seat are shown. Bench visibility for both
//! rounds is determined by SetupSession::visible_bench.
use super::*;
use crate::game::TileColor;

impl Paint<'_, '_, '_> {
	pub(super) fn draft(&mut self, play: &PlayState, s: &SetupSession) {
		let l = self.l;
		let x = l.x;
		let width = l.right - x;
		let y = l.top;
		let u = if l.phone { 1. } else { l.unit.min(1.) };
		let compact = l.phone || u < 0.84;
		let fs = if compact { 12. } else { 14. };
		let player = s.actor_player().unwrap_or(Player::One);
		let step = if matches!(s.stage, SetupStage::Extend(_)) { "RESERVES" } else { "DRAFT" };
		let choosing = s.actor_player().is_some();
		let label = if choosing {
			format!("{}   /   {step}    {} of {}", player.label(), s.selected.len(), s.need())
		} else {
			"BENCH REVEAL".into()
		};
		self.text(x, y + 1., width, fs, label, TEAL, false, Justify::Left);
		let tiles = s.visible_bench(player);
		if choosing && s.rules.is_pattern() {
			self.text(
				x,
				y - 3.,
				width,
				fs + 6.,
				format!("Cost {}/{}", deck::bench_cost(&tiles), s.rules.bench_ring_cap),
				INK,
				true,
				Justify::Right,
			);
		}
		if !compact {
			let headline =
				if choosing { format!("Choose {} tiles", s.need()) } else { "Both benches".into() };
			self.text(x, y + 21. * u, width, 36. * u, headline, INK, true, Justify::Left);
		}
		let counts = y + if compact { 24. } else { 73. * u };
		if choosing {
			self.text(
				x,
				counts,
				width,
				fs,
				format!(
					"{} rings    Zag {}/6    Braid {}/6    Bead {}/6",
					deck::ring_sum(&tiles),
					deck::zag_ring_count(&tiles),
					deck::braid_ring_count(&tiles),
					deck::bead_ring_count(&tiles)
				),
				INK,
				false,
				Justify::Left,
			);
			if s.rules.is_pattern() {
				let step = width / 6.;
				let cy = counts + if compact { 26. } else { 32. };
				for (i, (color, count)) in
					TileColor::ALL.into_iter().zip(deck::color_ring_counts(&tiles)).enumerate()
				{
					let cx = x + step * i as f32;
					self.disc(cx + 5., cy, 5., rgb(color.rgb()));
					self.text(
						cx + 13.,
						cy - fs * 0.67,
						step - 13.,
						fs,
						format!("{count}/{}", s.rules.bench_color_ring_cap),
						MUTED,
						false,
						Justify::Left,
					);
				}
				self.tile_costs(s);
			}
		}
		let hint = if self.desk.inspecting {
			"Choose a tile to enlarge."
		} else if !play.warning.is_empty() {
			&play.warning
		} else if !choosing {
			"Both openings are public. Next, choose four reserves."
		} else if play.remote.as_ref().is_some_and(|r| !r.online) {
			"Reconnecting. Your picks stay here."
		} else if play
			.remote
			.as_ref()
			.and_then(|r| r.session.view())
			.and_then(|v| v.draft.as_ref())
			.is_some_and(|d| d.commitments[player.index()].is_some())
		{
			"Repeat your original picks in order."
		} else if matches!(s.stage, SetupStage::Opening(_)) {
			"Pick seven in secret, then four after reveal."
		} else {
			"Add four to your revealed bench."
		};
		let hint_y = if compact { counts + 41. } else { counts + 47. };
		self.text(
			x,
			hint_y,
			width,
			fs,
			hint,
			if play.warning.is_empty() { MUTED } else { RUST },
			false,
			Justify::Left,
		);

		let confirm_y = l.h / 2. - l.confirm().y;
		if s.can_confirm() {
			let text = if play.remote.is_some() { "Lock in picks" } else { "Confirm" };
			self.button(x, confirm_y, width, text, Command::Confirm, true);
		} else {
			self.text(
				x,
				confirm_y - 10.,
				width,
				15.,
				format!("{} left to choose", s.need().saturating_sub(s.selected.len())),
				MUTED,
				false,
				Justify::Center,
			);
		}
		for p in [Player::One, Player::Two] {
			if l.phone {
				let py = l.h - if p == Player::One { 94. } else { 143. };
				self.text(12., py - 9., 36., 13., p.label(), MUTED, false, Justify::Left);
			} else {
				let py = l.player_y(p);
				self.line(x, py, width, 1., RULE);
				self.text(
					x,
					py + 12. * u,
					width,
					24. * u,
					format!("{} bench", p.label()),
					INK,
					true,
					Justify::Left,
				);
			}
		}
	}

	fn tile_costs(&mut self, s: &SetupSession) {
		let l = self.l;
		let pool = s.pool_tiles();
		for (i, tile) in pool.iter().enumerate() {
			let (pos, r) = l.grid(i, pool.len());
			let x = l.w / 2. + pos.x + r * 0.84;
			let y = l.h / 2. - pos.y + r * 0.84;
			let radius = (r * 0.38).clamp(8., 13.);
			let selected = s.selected.contains(&i);
			self.disc(x, y, radius, if selected { TEAL } else { PAPER });
			let fs = (radius * 1.14).min(14.);
			let sign = if selected { "-" } else { "+" };
			self.text(
				x - radius,
				y - fs * 0.69,
				radius * 2.,
				fs,
				format!("{sign}{}", tile.cost()),
				if selected { PAPER } else { INK },
				false,
				Justify::Center,
			);
		}
	}
}
