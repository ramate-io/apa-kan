//! Keep the static board meshes under BoardRoot while moves, selection and
//! contact effects update separately. No offscreen texture or second camera.
use super::{
	art::TileArt,
	camera::{BoardCamera, BoardRoot},
	puzzle_view, rgb, tris_mesh, ConfigRes, Desk, PlayState, UiLayout, ViewLayout,
};
use bevy::prelude::*;

#[derive(Component, PartialEq)]
pub(super) struct Illustration {
	layout: ViewLayout,
	palette: crate::visual::RingPalette,
}

// Half-octave steps keep pinch and intro animations from rebuilding every
// frame. The anchor is the actual number of physical pixels per world unit.
fn detail_scale(zoom: f32, density: f32) -> f32 {
	(((zoom * density).clamp(0.25, 16.).log2() * 2.).round() * 0.5).exp2()
}

pub(super) fn sync(
	mut commands: Commands,
	play: Res<PlayState>,
	layout: Res<UiLayout>,
	cam: Res<BoardCamera>,
	cfg: Res<ConfigRes>,
	art: Res<TileArt>,
	desk: Res<Desk>,
	windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
	root: Query<Entity, With<BoardRoot>>,
	current: Query<(Entity, &Illustration)>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<ColorMaterial>>,
) {
	let game = &play.game;
	let visible = (game.rules().solo || game.rules().is_pattern())
		&& desk.show_board()
		&& play.setup.is_none();
	if !visible && current.is_empty() {
		return;
	}
	let mut key = Illustration { layout: layout.0, palette: art.palette };
	let density = windows.single().map_or(1., Window::scale_factor);
	key.layout.pixel_ratio = detail_scale(cam.view.zoom, density);
	// StartMatch replaces ConfigRes even when advancing directly to a
	// similarly sized puzzle or switching deals on the same tree.
	for (entity, old) in &current {
		if visible && !cfg.is_changed() && *old == key {
			return;
		}
		commands.entity(entity).despawn();
	}
	let Ok(board) = root.single() else { return };
	if !visible {
		return;
	}
	let layers = puzzle_view::illustration(&key.layout, game, key.palette);
	commands
		.spawn((key, ChildOf(board), Transform::default(), Visibility::Inherited))
		.with_children(|group| {
			for layer in layers.into_iter().filter(|p| !p.tris.is_empty()) {
				group.spawn((
					Mesh2d(meshes.add(tris_mesh(&layer.tris))),
					MeshMaterial2d(
						materials
							.add(ColorMaterial::from(rgb(layer.color).with_alpha(layer.opacity))),
					),
					Transform::from_xyz(0., 0., layer.z),
				));
			}
		});
}

#[test]
fn small_camera_changes_reuse_the_same_detail() {
	assert_eq!(detail_scale(1., 2.), detail_scale(1.02, 2.));
	assert_eq!(detail_scale(2., 1.), detail_scale(1., 2.));
	assert!(detail_scale(2.6, 3.) > detail_scale(1., 3.));
}
