//! The authoritative game server. It owns every position; clients only send inputs.

use core::net::SocketAddr;

use bevy::prelude::*;
use lightyear::connection::client::Connected;
use lightyear::prelude::input::native::{ActionState, NativeStateSequence};
use lightyear::prelude::input::server::{InputValidationAppExt, authorize_controlled_targets};
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use shared::movement::{self, MoveInput};
use shared::protocol::{Player, Position, ProtocolPlugin};
use shared::zone::SPAWN_POINTS;
use shared::{DEV_PRIVATE_KEY, PROTOCOL_ID, tick_duration};

pub struct GameServerPlugin {
    /// Address and port to listen on.
    pub bind: SocketAddr,
}

#[derive(Resource)]
struct BindAddress(SocketAddr);

impl Plugin for GameServerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ServerPlugins {
            tick_duration: tick_duration(),
        });
        app.add_plugins(ProtocolPlugin);
        // Lightyear accepts inputs for any entity by default. Without this check a
        // modified client could steer somebody else's character.
        app.add_input_validator(authorize_controlled_targets::<NativeStateSequence<MoveInput>>);
        app.insert_resource(BindAddress(self.bind));
        app.add_systems(Startup, start_listening);
        app.add_systems(FixedUpdate, move_players);
        app.add_observer(prepare_link);
        app.add_observer(spawn_player);
        app.add_observer(log_departure);
    }
}

fn start_listening(mut commands: Commands, bind: Res<BindAddress>) {
    let server = commands
        .spawn((
            Name::new("Server"),
            Endpoint::new(None),
            NetcodeServer::new(NetcodeConfig {
                protocol_id: PROTOCOL_ID,
                private_key: DEV_PRIVATE_KEY,
                ..default()
            }),
            LocalAddr(bind.0),
            ServerUdpIo,
        ))
        .id();
    commands.trigger(Start { entity: server });
    info!("Listening on {}", bind.0);
}

fn prepare_link(link: On<Add<LinkOf>>, mut commands: Commands) {
    commands.entity(link.entity).insert(ReplicationSender);
}

fn spawn_player(
    connection: On<Add<Connected>>,
    clients: Query<&RemoteId, With<ClientOf>>,
    mut joined: Local<usize>,
    mut commands: Commands,
) {
    let Ok(&RemoteId(peer)) = clients.get(connection.entity) else {
        return;
    };
    let spawn = SPAWN_POINTS[*joined % SPAWN_POINTS.len()];
    *joined += 1;
    commands.spawn((
        Player(peer),
        Position(spawn),
        Replicate::to_clients(NetworkTarget::All),
        PredictionTarget::to_clients(NetworkTarget::Single(peer)),
        InterpolationTarget::to_clients(NetworkTarget::AllExceptSingle(peer)),
        // The character disappears when its player disconnects.
        ControlledBy {
            owner: connection.entity,
            lifetime: Lifetime::SessionBased,
        },
    ));
    info!("{peer:?} joined at {spawn}");
}

fn log_departure(player: On<Remove<Player>>, players: Query<&Player>) {
    if let Ok(Player(peer)) = players.get(player.entity) {
        info!("{peer:?} left");
    }
}

fn move_players(
    time: Res<Time<Fixed>>,
    mut players: Query<(&mut Position, &ActionState<MoveInput>)>,
) {
    for (mut position, input) in &mut players {
        let next = movement::step(position.0, input.0, time.delta_secs());
        position.set_if_neq(Position(next));
    }
}
