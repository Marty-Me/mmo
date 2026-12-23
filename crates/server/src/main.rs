use core::net::SocketAddr;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use bevy::app::ScheduleRunnerPlugin;
use bevy::diagnostic::DiagnosticsPlugin;
use bevy::input::InputPlugin;
use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use clap::Parser;
use server::GameServerPlugin;
use shared::join_key::JoinKey;
use shared::{DEFAULT_PORT, tick_duration};

/// Runs the game world. It has no window.
#[derive(Parser)]
struct Args {
    /// Address to listen on. Use 0.0.0.0:5000 to let other computers join.
    #[arg(long, default_value_t = SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)))]
    bind: SocketAddr,
    /// Where the join code is kept. Created if missing. Delete it for a new code, which
    /// locks out everyone who has the old one. Not used when only this computer can join.
    #[arg(long, default_value = "join-code.txt")]
    key_file: PathBuf,
}

fn load_or_create_key(path: &Path) -> Result<JoinKey, String> {
    let failed = |error: &dyn core::fmt::Display| format!("{}: {error}", path.display());
    match fs::read_to_string(path) {
        Ok(code) => match code.parse() {
            Ok(JoinKey::LOCAL_ONLY) => Err(failed(&"this code is public, delete the file")),
            Ok(key) => Ok(key),
            Err(error) => Err(failed(&error)),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let key = JoinKey::random();
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            options
                .open(path)
                .and_then(|mut file| writeln!(file, "{key}"))
                .map_err(|error| failed(&error))?;
            Ok(key)
        }
        Err(error) => Err(failed(&error)),
    }
}

fn main() -> Result<(), String> {
    let args = Args::parse();
    let key = if args.bind.ip().is_loopback() {
        JoinKey::LOCAL_ONLY
    } else {
        let key = load_or_create_key(&args.key_file)?;
        println!("Players need the join code in {}", args.key_file.display());
        key
    };
    App::new()
        .add_plugins((
            MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(tick_duration() / 2)),
            LogPlugin {
                // Netcode and UDP write a line for every stray packet, so anyone could fill the
                // disk. The third reports every late input, which is normal on the internet.
                filter: format!(
                    "{DEFAULT_FILTER}lightyear_netcode=error,lightyear_udp=off,lightyear_debug=off"
                ),
                ..default()
            },
            TransformPlugin,
            InputPlugin,
            StatesPlugin,
            DiagnosticsPlugin,
        ))
        .add_plugins(GameServerPlugin {
            bind: args.bind,
            key,
        })
        .run();
    Ok(())
}
