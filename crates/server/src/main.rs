use core::net::SocketAddr;

use bevy::app::ScheduleRunnerPlugin;
use bevy::diagnostic::DiagnosticsPlugin;
use bevy::input::InputPlugin;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use clap::Parser;
use server::GameServerPlugin;
use shared::{DEFAULT_PORT, tick_duration};

/// Runs the game world. It has no window.
#[derive(Parser)]
struct Args {
    /// Address to listen on. Use 0.0.0.0:5000 to let other computers on your network join.
    #[arg(long, default_value_t = SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)))]
    bind: SocketAddr,
}

fn main() {
    let args = Args::parse();
    App::new()
        .add_plugins((
            MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(tick_duration() / 2)),
            LogPlugin::default(),
            TransformPlugin,
            InputPlugin,
            StatesPlugin,
            DiagnosticsPlugin,
        ))
        .add_plugins(GameServerPlugin { bind: args.bind })
        .run();
}
