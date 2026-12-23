//! Everything that crosses the network.

use bevy::ecs::entity::MapEntities;
use bevy::prelude::*;
use lightyear::prelude::input::native::InputPlugin;
use lightyear::prelude::*;
use serde::{Deserialize, Serialize};

use crate::movement::MoveInput;

/// Marks a player's character and says who is playing it.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Player(pub PeerId);

/// Position on the ground in metres. `y` here is the world's `z` axis.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Reflect)]
pub struct Position(pub Vec2);

impl Ease for Position {
    fn interpolating_curve_unbounded(start: Self, end: Self) -> impl Curve<Self> {
        FunctionCurve::new(Interval::UNIT, move |t| Position(start.0.lerp(end.0, t)))
    }
}

impl MapEntities for MoveInput {
    fn map_entities<M: EntityMapper>(&mut self, _: &mut M) {}
}

/// Add this after Lightyear's client or server plugins.
pub struct ProtocolPlugin;

impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(InputPlugin::<MoveInput>::default());
        app.component::<Player>().replicate();
        app.component::<Position>()
            .replicate()
            .predict()
            .add_linear_interpolation();
    }
}
