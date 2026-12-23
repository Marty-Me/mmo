//! Connection, input and prediction. Works without a window, which the tests rely on.

use core::net::{Ipv4Addr, SocketAddr};
use core::time::Duration;

use bevy::prelude::*;
use lightyear::frame_interpolation::{FrameInterpolate, FrameInterpolationPlugin};
use lightyear::netcode::client_plugin::NetcodeConfig;
use lightyear::prelude::client::input::InputSystems;
use lightyear::prelude::client::*;
use lightyear::prelude::input::native::{ActionState, InputMarker};
use lightyear::prelude::*;
use shared::movement::{self, MoveInput};
use shared::protocol::{Player, Position, ProtocolPlugin};
use shared::{DEV_PRIVATE_KEY, PROTOCOL_ID, tick_duration};

const RETRY_EVERY: Duration = Duration::from_secs(2);

/// The direction the player wants to walk in. Whatever reads the keyboard writes this.
#[derive(Resource, Default)]
pub struct WantedMove(pub MoveInput);

pub struct ClientNetPlugin {
    pub server: SocketAddr,
    /// Must be unique among connected players.
    pub client_id: u64,
}

#[derive(Resource)]
struct ConnectionSettings {
    server: SocketAddr,
    client_id: u64,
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
    let client = commands
        .spawn((
            Name::new("Connection"),
            Client,
            ReplicationReceiver,
            Link::default(),
            // Port 0 lets the system pick a free one, so several clients fit on one computer.
            LocalAddr(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))),
            PeerAddr(settings.server),
            NetcodeClient::new(
                Authentication::Manual {
                    server_addr: settings.server,
                    client_id: settings.client_id,
                    private_key: DEV_PRIVATE_KEY,
                    protocol_id: PROTOCOL_ID,
                },
                NetcodeConfig {
                    client_timeout_secs: 3,
                    token_expire_secs: -1,
                    ..default()
                },
            )?,
            UdpIo::default(),
        ))
        .id();
    commands.trigger(Connect { entity: client });
    Ok(())
}

/// Keeps trying, so it does not matter whether the server or the client starts first.
fn retry_connection(
    time: Res<Time<Real>>,
    offline: Query<Entity, (With<Client>, With<Disconnected>)>,
    mut waited: Local<Duration>,
    mut commands: Commands,
) {
    let Ok(client) = offline.single() else {
        *waited = Duration::ZERO;
        return;
    };
    *waited += time.delta();
    if *waited >= RETRY_EVERY {
        *waited = Duration::ZERO;
        commands.trigger(Connect { entity: client });
    }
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
