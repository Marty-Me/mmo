//! Connection, input and prediction. Works without a window, which the tests rely on.

use core::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use core::time::Duration;

use bevy::prelude::*;
use lightyear::frame_interpolation::{FrameInterpolate, FrameInterpolationPlugin};
use lightyear::netcode::client_plugin::NetcodeConfig;
use lightyear::prelude::client::input::InputSystems;
use lightyear::prelude::client::*;
use lightyear::prelude::input::native::{ActionState, InputMarker};
use lightyear::prelude::*;
use shared::join_key::JoinKey;
use shared::movement::{self, MoveInput};
use shared::protocol::{Player, Position, ProtocolPlugin};
use shared::{PROTOCOL_ID, tick_duration};

const RETRY_EVERY: Duration = Duration::from_secs(2);

/// The direction the player wants to walk in. Whatever reads the keyboard writes this.
#[derive(Resource, Default)]
pub struct WantedMove(pub MoveInput);

pub struct ClientNetPlugin {
    pub server: SocketAddr,
    /// Must be unique among connected players.
    pub client_id: u64,
    /// Must be the same as the server's.
    pub key: JoinKey,
}

#[derive(Resource)]
struct ConnectionSettings {
    server: SocketAddr,
    client_id: u64,
    key: JoinKey,
}

impl ConnectionSettings {
    /// Has new encryption keys every time, so make one for each attempt to connect.
    fn new_session(&self) -> Result<NetcodeClient> {
        Ok(NetcodeClient::new(
            Authentication::Manual {
                server_addr: self.server,
                client_id: self.client_id,
                private_key: self.key.bytes(),
                protocol_id: PROTOCOL_ID,
            },
            NetcodeConfig {
                client_timeout_secs: 3,
                // Never, because the two computers' clocks may differ.
                token_expire_secs: -1,
                ..default()
            },
        )?)
    }
}

impl Plugin for ClientNetPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ClientPlugins {
            tick_duration: tick_duration(),
        });
        app.add_plugins(ProtocolPlugin);
        app.add_plugins(FrameInterpolationPlugin);
        app.insert_resource(PredictionManager::default());
        app.init_resource::<WantedMove>();
        app.insert_resource(ConnectionSettings {
            server: self.server,
            client_id: self.client_id,
            key: self.key,
        });
        app.add_systems(Startup, start_connection);
        app.add_systems(Update, retry_connection);
        app.add_systems(
            FixedPreUpdate,
            write_input.in_set(InputSystems::WriteClientInputs),
        );
        app.add_systems(FixedUpdate, predict_own_movement);
        app.add_observer(take_control);
    }
}

fn start_connection(mut commands: Commands, settings: Res<ConnectionSettings>) -> Result {
    // Port 0 lets the system pick a free one, so several clients fit on one computer.
    let local: SocketAddr = match settings.server {
        SocketAddr::V4(_) => (Ipv4Addr::UNSPECIFIED, 0).into(),
        SocketAddr::V6(_) => (Ipv6Addr::UNSPECIFIED, 0).into(),
    };
    let client = commands
        .spawn((
            Name::new("Connection"),
            Client,
            ReplicationReceiver,
            Link::default(),
            LocalAddr(local),
            PeerAddr(settings.server),
            settings.new_session()?,
            UdpIo::default(),
        ))
        .id();
    commands.trigger(Connect { entity: client });
    Ok(())
}

/// Keeps trying, so it does not matter whether the server or the client starts first.
fn retry_connection(
    time: Res<Time<Real>>,
    settings: Res<ConnectionSettings>,
    offline: Query<Entity, (With<Client>, With<Disconnected>)>,
    mut waited: Local<Duration>,
    mut commands: Commands,
) -> Result {
    let Ok(client) = offline.single() else {
        *waited = Duration::ZERO;
        return Ok(());
    };
    *waited += time.delta();
    if *waited >= RETRY_EVERY {
        *waited = Duration::ZERO;
        commands.entity(client).insert(settings.new_session()?);
        commands.trigger(Connect { entity: client });
    }
    Ok(())
}

fn take_control(
    controlled: On<Add<(Player, Controlled)>>,
    own: Query<
        (),
        (
            With<Player>,
            With<Controlled>,
            Without<InputMarker<MoveInput>>,
        ),
    >,
    mut commands: Commands,
) {
    if own.contains(controlled.entity) {
        commands
            .entity(controlled.entity)
            .insert((InputMarker::<MoveInput>::default(), FrameInterpolate));
    }
}

fn write_input(
    wanted: Res<WantedMove>,
    mut own: Query<&mut ActionState<MoveInput>, With<InputMarker<MoveInput>>>,
) {
    for mut action in &mut own {
        action.0 = wanted.0;
    }
}

/// The same step as on the server. Lightyear replays it when the server disagrees.
fn predict_own_movement(
    time: Res<Time<Fixed>>,
    mut own: Query<(&mut Position, &ActionState<MoveInput>), With<Predicted>>,
) {
    for (mut position, input) in &mut own {
        let next = movement::step(position.0, input.0, time.delta_secs());
        position.set_if_neq(Position(next));
    }
}
