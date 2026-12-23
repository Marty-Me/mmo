//! The authoritative game server. It owns every position; clients only send inputs.

use core::net::SocketAddr;
use core::time::Duration;

use bevy::prelude::*;
use lightyear::connection::client::Connected;
use lightyear::prelude::input::native::{ActionState, NativeStateSequence};
use lightyear::prelude::input::server::{InputValidationAppExt, authorize_controlled_targets};
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use shared::join_key::JoinKey;
use shared::movement::{self, MoveInput};
use shared::protocol::{Player, Position, ProtocolPlugin};
use shared::zone::SPAWN_POINTS;
use shared::{PROTOCOL_ID, tick_duration};

/// Joining takes well under a second. Whoever has not managed by then is not a player.
const JOIN_WITHIN: Duration = Duration::from_secs(10);
/// How many addresses may be busy joining at once. Beyond this the oldest are dropped.
const MAX_JOINING: usize = 64;

pub struct GameServerPlugin {
    /// Address and port to listen on.
    pub bind: SocketAddr,
    /// Only clients with the same key get in.
    pub key: JoinKey,
}

#[derive(Resource)]
struct ServerSettings {
    bind: SocketAddr,
    key: JoinKey,
}

/// When an address first sent us something, in time since the server started.
#[derive(Component)]
struct FirstHeard(Duration);

impl Plugin for GameServerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ServerPlugins {
            tick_duration: tick_duration(),
        });
        app.add_plugins(ProtocolPlugin);
        // Lightyear accepts inputs for any entity by default. Without this check a
        // modified client could steer somebody else's character.
        app.add_input_validator(authorize_controlled_targets::<NativeStateSequence<MoveInput>>);
        app.insert_resource(ServerSettings {
            bind: self.bind,
            key: self.key,
        });
        app.add_systems(Startup, start_listening);
        app.add_systems(FixedUpdate, move_players);
        app.add_systems(Update, drop_strangers);
        app.add_observer(prepare_link);
        app.add_observer(spawn_player);
        app.add_observer(log_departure);
    }
}

fn start_listening(mut commands: Commands, settings: Res<ServerSettings>) {
    let server = commands
        .spawn((
            Name::new("Server"),
            Endpoint::new(None),
            NetcodeServer::new(NetcodeConfig {
                protocol_id: PROTOCOL_ID,
                private_key: settings.key.bytes(),
                // Players connect to our public address, which this program cannot know. The
                // check is for keys shared between several servers, and ours belongs to one.
                server_addr_check: false,
                ..default()
            }),
            LocalAddr(settings.bind),
            ServerUdpIo,
        ))
        .id();
    commands.trigger(Start { entity: server });
    info!("Listening on {}", settings.bind);
}

fn prepare_link(link: On<Add<LinkOf>>, time: Res<Time<Real>>, mut commands: Commands) {
    commands
        .entity(link.entity)
        .insert((ReplicationSender, FirstHeard(time.elapsed())));
}

/// Lightyear remembers every address that sends it anything, and never forgets the ones that
/// do not get in. On the internet, scanners would slowly fill the memory that way.
fn drop_strangers(
    time: Res<Time<Real>>,
    joining: Query<(Entity, &FirstHeard), Without<Connected>>,
    mut commands: Commands,
) {
    let mut joining: Vec<_> = joining
        .iter()
        .map(|(link, heard)| (heard.0, link))
        .collect();
    joining.sort_unstable();
    let too_many = joining.len().saturating_sub(MAX_JOINING);
    for (index, (heard, link)) in joining.into_iter().enumerate() {
        if index < too_many || time.elapsed() - heard > JOIN_WITHIN {
            commands.entity(link).despawn();
        }
    }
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
