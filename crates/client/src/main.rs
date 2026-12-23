use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::net::{SocketAddr, ToSocketAddrs};

use bevy::prelude::*;
use bevy::winit::WinitSettings;
use clap::Parser;
use client::net::ClientNetPlugin;
use client::view::ViewPlugin;
use shared::DEFAULT_PORT;
use shared::join_key::JoinKey;

/// Opens the game window and joins a server.
#[derive(Parser)]
struct Args {
    /// Address of the server, such as 203.0.113.7:5000 or play.example.com:5000.
    #[arg(long, value_parser = find_server, default_value_t = SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)))]
    server: SocketAddr,
    /// Join code from whoever runs the server. Not needed for a server on this computer.
    #[arg(long, default_value_t = JoinKey::LOCAL_ONLY, hide_default_value = true)]
    key: JoinKey,
    /// Fixed player id, instead of a random one.
    #[arg(long)]
    id: Option<u64>,
    /// Walk in circles by itself, to have a second player to look at.
    #[arg(long)]
    autowalk: bool,
}

/// Looks up names too. Prefers IPv4, which more home connections support.
fn find_server(address: &str) -> Result<SocketAddr, String> {
    let address = address.trim();
    let found: Vec<_> = address
        .to_socket_addrs()
        .or_else(|error| match (address, DEFAULT_PORT).to_socket_addrs() {
            Ok(found) => Ok(found),
            Err(_) => Err(error.to_string()),
        })?
        .collect();
    let ipv4 = found.iter().find(|address| address.is_ipv4());
    ipv4.or(found.first())
        .copied()
        .ok_or_else(|| "no address found for this name".to_string())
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
            key: args.key,
        })
        .add_plugins(ViewPlugin {
            autowalk: args.autowalk,
        })
        .run();
}
