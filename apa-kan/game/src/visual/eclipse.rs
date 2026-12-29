//! Raised emblem shared by the live mesh and image renderers. Design units
//! use a 192-wide face, origin at twelve o'clock, positive y toward the portrait.
use super::Emblem;
use std::f32::consts::{FRAC_PI_4, TAU};

type Point = [f32; 2];
type Triangles = Vec<[Point; 3]>;

pub(crate) struct Eclipse {
	pub backing: Vec<Point>,
	pub border: Vec<[f64; 2]>,
	pub width: f32,
	pub ink: Triangles,
}

pub(crate) const RISE: f32 = 0.125;

pub(crate) fn plan(
	emblem: Emblem,
	center: Point,
	radius: f32,
	up: Point,
	diameter: f32,
) -> Option<Eclipse> {
	if emblem.is_none() {
		return None;
	}
	let scale = radius / 96.;
	let place = |[x, y]: Point| {
		[
			center[0] + scale * (up[1].abs() * x + up[0] * (96. - y)),
			center[1] + scale * up[1] * (96. - y),
		]
	};
	// Including the 4-unit outline the cap spans half the face and rises 1/8.
	let mut backing = Vec::with_capacity(34);
	for sign in [-1., 1.] {
		for i in 0..=16 {
			if sign > 0. && i == 0 {
				continue;
			}
			let t = if sign < 0. { i as f32 / 16. } else { 1. - i as f32 / 16. };
			backing.push(place(cubic(
				[46. * sign, 14.],
				[42.78 * sign, 8.],
				[33.12 * sign, -22.],
				[0., -22.],
				t,
			)));
		}
	}
	let border = backing.iter().map(|p| p.map(f64::from)).collect();
	backing.push(place([0., 16.]));
	let mut ink = vec![];
	let small = diameter < 61.;
	let (sx, sy, y) = match emblem {
		Emblem::None => unreachable!(),
		Emblem::TwoZagZs => {
			carving(&mut ink, diameter);
			(1.7056, 1.15, 9.)
		}
		Emblem::CrescentMoon => {
			strip(&mut ink, 24, |t| {
				[
					cubic([-21., -9.], [-19., 25.], [19., 25.], [21., -9.], t),
					quad([-21., -9.], [0., 17.], [21., -9.], t),
				]
			});
			dot(&mut ink, [0., -7.], 5.8);
			(1.29, 1.26, 12.)
		}
		Emblem::Blocker => {
			for x in [-1., 1.] {
				for y in [-1., 1.] {
					strip(&mut ink, 8, |t| {
						[
							quad([0., 23. * y], [7. * x, 8. * y], [22. * x, 0.], t),
							quad([0., 13. * y], [5. * x, 5. * y], [13. * x, 0.], t),
						]
					});
				}
			}
			let w = if small { 5. } else { 4. };
			stroke(&mut ink, &[[-14., 0.], [14., 0.]], w);
			stroke(&mut ink, &[[0., -14.], [0., 14.]], w);
			(1.26, 0.99, 10.)
		}
		Emblem::Rosette => {
			for i in 0..8 {
				let (s, c) = (i as f32 * FRAC_PI_4).sin_cos();
				let rotate = |[x, y]: Point| [x * c - y * s, x * s + y * c];
				for sign in [-1., 1.] {
					strip(&mut ink, 8, |t| {
						let outer = cubic(
							[0., -4.],
							[12. * sign, -27.],
							[-12. * sign, -27.],
							[0., -4.],
							t / 2.,
						);
						// At board size keep eight separate solid petals.
						let inner = if small {
							[0., -14.]
						} else {
							quad([0., -11.], [3. * sign, -16.], [0., -18.], t)
						};
						[rotate(outer), rotate(inner)]
					});
				}
			}
			dot(&mut ink, [0., 0.], 3.);
			(1.31, 1.09, 10.)
		}
	};
	for p in ink.iter_mut().flatten() {
		*p = place([p[0] * sx, p[1] * sy + y]);
	}
	Some(Eclipse { backing, border, width: 4. * scale, ink })
}

// Keep the existing zs ability and save format. One carved stem and a fan
// replace the parallel bolts. Drop the two fine ribs at play size.
fn carving(ink: &mut Triangles, diameter: f32) {
	let small = diameter < 61.;
	let width = if small {
		3.4
	} else if diameter < 100. {
		2.8
	} else {
		2.4
	};
	let stem = if small {
		[[1., -17.], [4., -12.], [-6.5, -15.], [5., -6.], [-5., -9.], [0., 0.], [0., 15.]]
	} else {
		[[1., -17.], [3.5, -12.], [-6.5, -15.], [4., -6.5], [-4.8, -9.], [0., 0.], [0., 16.]]
	};
	stroke(ink, &stem, width);
	stroke(ink, &[[-6.5, 0.], [6.5, 0.]], width);
	let mut fan: Vec<_> = (0..=10)
		.map(|i| quad([-16., 7.], [0., if small { 1. } else { 0. }], [16., 7.], i as f32 / 10.))
		.collect();
	fan.extend([[0., 18.], [-16., 7.]]);
	stroke(ink, &fan, width);
	if !small {
		stroke(ink, &[[-9., 5.], [0., 18.], [9., 5.]], width);
	}
	dot(ink, [0., 18.], 3.);
}

fn quad(a: Point, b: Point, c: Point, t: f32) -> Point {
	let u = 1. - t;
	std::array::from_fn(|i| u * u * a[i] + 2. * u * t * b[i] + t * t * c[i])
}

fn cubic(a: Point, b: Point, c: Point, d: Point, t: f32) -> Point {
	let u = 1. - t;
	std::array::from_fn(|i| {
		u * u * u * a[i] + 3. * u * t * (u * b[i] + t * c[i]) + t * t * t * d[i]
	})
}

fn strip(ink: &mut Triangles, n: usize, pair: impl Fn(f32) -> [Point; 2]) {
	let [mut a, mut b] = pair(0.);
	for i in 1..=n {
		let [c, d] = pair(i as f32 / n as f32);
		ink.extend([[a, b, c], [b, c, d]]);
		[a, b] = [c, d];
	}
}

fn dot(ink: &mut Triangles, center: Point, r: f32) {
	let p = |i| {
		let (s, c) = (TAU * i as f32 / 16.).sin_cos();
		[center[0] + r * c, center[1] + r * s]
	};
	for i in 0..16 {
		ink.push([center, p(i), p(i + 1)]);
	}
}

// Batch the round joins and caps into the same mesh as the rest of the ink.
fn stroke(ink: &mut Triangles, path: &[Point], width: f32) {
	for &[x, y] in path {
		dot(ink, [x, y], width / 2.);
	}
	for w in path.windows(2) {
		let [dx, dy] = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
		let k = width * 0.5 / dx.hypot(dy);
		strip(ink, 1, |t| {
			let [x, y] = w[t as usize];
			[[x - dy * k, y + dx * k], [x + dy * k, y - dx * k]]
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn cap_and_ink_keep_clear_of_the_portrait_at_both_detail_levels() {
		for d in [40., 80., 192.] {
			for emblem in [Emblem::CrescentMoon, Emblem::TwoZagZs, Emblem::Blocker, Emblem::Rosette]
			{
				let image = plan(emblem, [96., 96.], 96., [0., -1.], d).unwrap();
				let live = plan(emblem, [0., 0.], 96., [0., 1.], d).unwrap();
				assert_eq!(image.border[16][1] - 2., -192. * f64::from(RISE));
				assert_eq!(image.border.last().unwrap()[0] - image.border[0][0] + 4., 96.);
				assert!(!image.ink.is_empty());
				for (a, b) in image.ink.iter().flatten().zip(live.ink.iter().flatten()) {
					assert!((a[0] - 96. - b[0]).abs() < 0.001 && (a[1] - 96. + b[1]).abs() < 0.001);
					assert!(b[0].abs() < 31. && b[1] >= 62. && b[1] <= 110.);
				}
			}
		}
		assert!(plan(Emblem::None, [0.; 2], 20., [0., 1.], 40.).is_none());
	}
}
