use core::net::SocketAddr;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use bevy::prelude::*;
use bevy::winit::WinitSettings;
use clap::Parser;
use client::net::ClientNetPlugin;
use client::view::ViewPlugin;
use shared::DEFAULT_PORT;

/// Opens the game window and joins a server.
#[derive(Parser)]
struct Args {
    /// Address of the server.
    #[arg(long, default_value_t = SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)))]
    server: SocketAddr,
    /// Fixed player id, instead of a random one.
    #[arg(long)]
    id: Option<u64>,
    /// Walk in circles by itself, to have a second player to look at.
    #[arg(long)]
    autowalk: bool,
}

fn main() {
    let args = Args::parse();
    // The standard library seeds this differently on every start.
    let client_id = args
        .id
        .unwrap_or_else(|| RandomState::new().hash_one("player id"));
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Social Horizontal MMO".into(),
                resolution: (960, 640).into(),
                ..default()
            }),
            ..default()
        }))
        // Keep running at full speed when the other client's window has focus.
        .insert_resource(WinitSettings::continuous())
        .add_plugins(ClientNetPlugin {
            server: args.server,
            client_id,
        })
        .add_plugins(ViewPlugin {
            autowalk: args.autowalk,
        })
        .run();
}
