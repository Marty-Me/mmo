//! The one test zone: a square field with a few solid props.

use bevy::prelude::*;

/// Players can walk from `-ZONE_HALF_SIZE` to `ZONE_HALF_SIZE` on both axes (metres).
pub const ZONE_HALF_SIZE: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Tree,
    Rock,
}

/// Something solid, treated as a circle on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: PropKind,
    pub center: Vec2,
    pub radius: f32,
}

const fn tree(x: f32, z: f32) -> Prop {
    Prop {
        kind: PropKind::Tree,
        center: Vec2::new(x, z),
        radius: 0.5,
    }
}

const fn rock(x: f32, z: f32, radius: f32) -> Prop {
    Prop {
        kind: PropKind::Rock,
        center: Vec2::new(x, z),
        radius,
    }
}

/// Props must not overlap or sit closer together than a player is wide.
pub const PROPS: &[Prop] = &[
    tree(-7.0, -6.0),
    tree(-10.5, -3.0),
    tree(-12.0, -9.0),
    tree(8.0, -10.0),
    tree(13.0, 9.0),
    tree(-14.0, 11.0),
    tree(3.0, 14.0),
    tree(15.0, -15.0),
    rock(7.0, 3.0, 1.2),
    rock(9.8, 5.2, 0.9),
    rock(-5.0, 8.0, 1.0),
    rock(-16.0, 1.0, 1.4),
];

/// Where new players appear, one after another.
pub const SPAWN_POINTS: &[Vec2] = &[
    Vec2::new(-1.5, 0.0),
    Vec2::new(1.5, 0.0),
    Vec2::new(0.0, -2.0),
    Vec2::new(0.0, 2.0),
];
