//! Placeholder low-poly graphics, the camera above the player, and the keyboard.

use bevy::prelude::*;
use lightyear::frame_interpolation::FrameInterpolationSystems;
use lightyear::prelude::client::Connected;
use lightyear::prelude::*;
use shared::movement::{MoveInput, PLAYER_RADIUS};
use shared::protocol::{Player, Position};
use shared::zone::{PROPS, PropKind, ZONE_HALF_SIZE};

use crate::net::WantedMove;

/// From the player to the camera. High up, tilted a little to show depth.
const CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 15.0, 9.0);
const BODY_HEIGHT: f32 = 1.1;

pub struct ViewPlugin {
    /// Walk in circles instead of reading the keyboard, as a stand-in second player.
    pub autowalk: bool,
}

#[derive(Component)]
struct StatusText;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.53, 0.72, 0.82)));
        app.insert_resource(GlobalAmbientLight {
            brightness: 450.0,
            ..default()
        });
        app.add_systems(Startup, (build_zone, build_screen));
        if self.autowalk {
            app.add_systems(PreUpdate, walk_in_circles);
        } else {
            app.add_systems(PreUpdate, read_keyboard.after(bevy::input::InputSystems));
        }
        app.add_systems(Update, (dress_players, update_status));
        app.add_systems(
            PostUpdate,
            (place_players, follow_own_player)
                .chain()
                .after(FrameInterpolationSystems::Interpolate)
                .before(TransformSystems::Propagate),
        );
    }
}

fn read_keyboard(keys: Res<ButtonInput<KeyCode>>, mut wanted: ResMut<WantedMove>) {
    let axis = |negative: [KeyCode; 2], positive: [KeyCode; 2]| {
        i8::from(keys.any_pressed(positive)) - i8::from(keys.any_pressed(negative))
    };
    wanted.0 = MoveInput {
        x: axis(
            [KeyCode::KeyA, KeyCode::ArrowLeft],
            [KeyCode::KeyD, KeyCode::ArrowRight],
        ),
        z: axis(
            [KeyCode::KeyW, KeyCode::ArrowUp],
            [KeyCode::KeyS, KeyCode::ArrowDown],
        ),
    };
}

fn walk_in_circles(time: Res<Time>, mut wanted: ResMut<WantedMove>) {
    const CORNERS: [(i8, i8); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let (x, z) = CORNERS[(time.elapsed_secs() / 0.6) as usize % CORNERS.len()];
    wanted.0 = MoveInput { x, z };
}

fn build_zone(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 1.0,
            ..default()
        })
    };
    let grass = [
        paint(Color::srgb(0.36, 0.55, 0.27)),
        paint(Color::srgb(0.39, 0.58, 0.29)),
    ];
    let wood = paint(Color::srgb(0.42, 0.29, 0.18));
    let leaves = paint(Color::srgb(0.16, 0.40, 0.22));
    let stone = paint(Color::srgb(0.50, 0.50, 0.53));

    // Checkered grass makes it easy to see that you are moving.
    const TILE: f32 = 2.0;
    let tile = meshes.add(Plane3d::default().mesh().size(TILE, TILE));
    let tiles_per_side = (2.0 * ZONE_HALF_SIZE / TILE) as i32;
    for column in 0..tiles_per_side {
        for row in 0..tiles_per_side {
            let at = |index: i32| (index as f32 + 0.5) * TILE - ZONE_HALF_SIZE;
            commands.spawn((
                Mesh3d(tile.clone()),
                MeshMaterial3d(grass[((column + row) % 2) as usize].clone()),
                Transform::from_xyz(at(column), 0.0, at(row)),
            ));
        }
    }

    const FENCE_THICKNESS: f32 = 0.3;
    let fence = meshes.add(Cuboid::new(
        2.0 * ZONE_HALF_SIZE + 2.0 * FENCE_THICKNESS,
        0.8,
        FENCE_THICKNESS,
    ));
    for quarter_turns in 0..4 {
        let turn = Quat::from_rotation_y(quarter_turns as f32 * core::f32::consts::FRAC_PI_2);
        let edge = turn * Vec3::new(0.0, 0.4, ZONE_HALF_SIZE + FENCE_THICKNESS / 2.0);
        commands.spawn((
            Mesh3d(fence.clone()),
            MeshMaterial3d(wood.clone()),
            Transform::from_translation(edge).with_rotation(turn),
        ));
    }

    let trunk = meshes.add(Cylinder::new(0.25, 1.2).mesh().resolution(6));
    let crown = meshes.add(
        Cone::new(1.2, 2.4)
            .mesh()
            .resolution(7)
            .build()
            .with_duplicated_vertices()
            .with_computed_flat_normals(),
    );
    let boulder = meshes.add(
        Sphere::new(1.0)
            .mesh()
            .ico(1)
            .expect("one subdivision is within limits")
            .with_duplicated_vertices()
            .with_computed_flat_normals(),
    );
    for prop in PROPS {
        let ground = Vec3::new(prop.center.x, 0.0, prop.center.y);
        match prop.kind {
            PropKind::Tree => {
                commands.spawn((
                    Mesh3d(trunk.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_translation(ground + Vec3::Y * 0.6),
                ));
                commands.spawn((
                    Mesh3d(crown.clone()),
                    MeshMaterial3d(leaves.clone()),
                    Transform::from_translation(ground + Vec3::Y * 2.2),
                ));
            }
            PropKind::Rock => {
                commands.spawn((
                    Mesh3d(boulder.clone()),
                    MeshMaterial3d(stone.clone()),
                    Transform::from_translation(ground + Vec3::Y * prop.radius * 0.3)
                        .with_scale(Vec3::new(prop.radius, prop.radius * 0.8, prop.radius)),
                ));
            }
        }
    }
}

fn build_screen(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(CAMERA_OFFSET).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(6.0, 14.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        StatusText,
        Text::default(),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(12.0),
            ..default()
        },
    ));
}

/// A different colour for every player id, the same one on every screen.
fn player_color(peer: PeerId) -> Color {
    // Multiples of the golden angle keep neighbouring ids apart.
    let hue = (peer.to_bits() % 360) as f32 * 137.508 % 360.0;
    Color::hsl(hue, 0.7, 0.5)
}

fn dress_players(
    players: Query<(Entity, &Player), Without<Mesh3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    for (entity, player) in &players {
        let color = player_color(player.0);
        commands
            .entity(entity)
            .insert((
                Mesh3d(
                    meshes.add(
                        Cylinder::new(PLAYER_RADIUS, BODY_HEIGHT)
                            .mesh()
                            .resolution(8),
                    ),
                ),
                MeshMaterial3d(materials.add(color)),
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|body| {
                body.spawn((
                    Mesh3d(meshes.add(Cuboid::from_length(0.5))),
                    MeshMaterial3d(materials.add(Color::srgb(0.93, 0.76, 0.62))),
                    Transform::from_xyz(0.0, BODY_HEIGHT / 2.0 + 0.25, 0.0),
                ));
                // Shows which way the character faces.
                body.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.3, 0.15, 0.3))),
                    MeshMaterial3d(materials.add(color.darker(0.2))),
                    Transform::from_xyz(0.0, BODY_HEIGHT / 2.0 + 0.3, -0.35),
                ));
            });
    }
}

fn place_players(time: Res<Time>, mut players: Query<(&Position, &mut Transform), With<Player>>) {
    for (position, mut transform) in &mut players {
        let target = Vec3::new(position.0.x, BODY_HEIGHT / 2.0, position.0.y);
        // Flat, so that nobody leans when they first appear.
        let moved = (target - transform.translation).with_y(0.0);
        // Bigger jumps are spawns or corrections, not steps to turn towards.
        if (1e-4..1.0).contains(&moved.length_squared()) {
            let facing = Transform::default().looking_to(moved, Vec3::Y).rotation;
            let blend = 1.0 - (-14.0 * time.delta_secs()).exp();
            transform.rotation = transform.rotation.slerp(facing, blend);
        }
        transform.translation = target;
    }
}

fn follow_own_player(
    own: Query<&Transform, (With<Player>, With<Controlled>, Without<Camera3d>)>,
    mut camera: Query<&mut Transform, With<Camera3d>>,
) {
    if let (Ok(own), Ok(mut camera)) = (own.single(), camera.single_mut()) {
        camera.translation = own.translation + CAMERA_OFFSET;
    }
}

fn update_status(
    connected: Query<(), (With<Client>, With<Connected>)>,
    players: Query<(), With<Player>>,
    mut status: Query<&mut Text, With<StatusText>>,
) {
    let line = if connected.is_empty() {
        "Looking for the server...\nIf this takes long, check the address and the join code"
            .to_string()
    } else {
        format!(
            "Players here: {}\nWalk with WASD or the arrow keys",
            players.iter().len()
        )
    };
    for mut text in &mut status {
        text.set_if_neq(Text(line.clone()));
    }
}
