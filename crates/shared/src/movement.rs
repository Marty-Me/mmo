//! Walking, as plain functions without any engine or network state.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::zone::{PROPS, ZONE_HALF_SIZE};

/// Metres per second.
pub const WALK_SPEED: f32 = 4.0;
pub const PLAYER_RADIUS: f32 = 0.4;

/// What a player asks for on one tick: a direction, never a position or a speed.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub struct MoveInput {
    /// Negative is left on screen, positive is right.
    pub x: i8,
    /// Negative is up on screen, positive is down.
    pub z: i8,
}

impl MoveInput {
    /// Unit-length direction. Whatever a modified client sends, only the signs count.
    pub fn direction(self) -> Vec2 {
        Vec2::new(self.x.signum().into(), self.z.signum().into()).normalize_or_zero()
    }
}

/// The position one tick of `dt` seconds later.
pub fn step(position: Vec2, input: MoveInput, dt: f32) -> Vec2 {
    let mut next = position + input.direction() * WALK_SPEED * dt;
    for prop in PROPS {
        let min_distance = prop.radius + PLAYER_RADIUS;
        let offset = next - prop.center;
        if offset.length_squared() < min_distance * min_distance {
            // Pushing straight out of the circle makes players slide around it.
            next = prop.center + offset.normalize_or(Vec2::X) * min_distance;
        }
    }
    let limit = Vec2::splat(ZONE_HALF_SIZE - PLAYER_RADIUS);
    next.clamp(-limit, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::SPAWN_POINTS;

    const DT: f32 = 1.0 / 32.0;

    fn walk(mut position: Vec2, input: MoveInput, ticks: usize) -> Vec2 {
        for _ in 0..ticks {
            position = step(position, input, DT);
        }
        position
    }

    #[test]
    fn diagonal_is_not_faster() {
        let straight = step(Vec2::ZERO, MoveInput { x: 1, z: 0 }, DT).length();
        let diagonal = step(Vec2::ZERO, MoveInput { x: 1, z: 1 }, DT).length();
        assert!((straight - diagonal).abs() < 1e-5);
        assert!((straight - WALK_SPEED * DT).abs() < 1e-5);
    }

    #[test]
    fn oversized_input_gives_no_extra_speed() {
        let normal = step(Vec2::ZERO, MoveInput { x: 1, z: 0 }, DT);
        for x in [2, 100, i8::MAX] {
            assert_eq!(step(Vec2::ZERO, MoveInput { x, z: 0 }, DT), normal);
        }
        let left = step(Vec2::ZERO, MoveInput { x: i8::MIN, z: 0 }, DT);
        assert_eq!(left, -normal);
    }

    #[test]
    fn stays_inside_the_zone() {
        for x in -1..=1 {
            for z in -1..=1 {
                let end = walk(Vec2::ZERO, MoveInput { x, z }, 2000);
                assert!(end.abs().max_element() <= ZONE_HALF_SIZE - PLAYER_RADIUS);
            }
        }
    }

    #[test]
    fn cannot_enter_props_from_any_side() {
        for prop in PROPS {
            for x in -1..=1 {
                for z in -1..=1 {
                    let input = MoveInput { x, z };
                    let mut position = prop.center - input.direction() * 3.0;
                    for _ in 0..100 {
                        position = step(position, input, DT);
                        let gap = position.distance(prop.center) - prop.radius - PLAYER_RADIUS;
                        assert!(gap > -1e-3, "inside {prop:?} at {position}");
                    }
                }
            }
        }
    }

    #[test]
    fn spawn_points_are_free() {
        for &spawn in SPAWN_POINTS {
            assert_eq!(step(spawn, MoveInput::default(), DT), spawn);
        }
    }
}
