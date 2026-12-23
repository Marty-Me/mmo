//! Runs a real server and real clients over loopback UDP, without windows.

use core::net::{Ipv4Addr, SocketAddr};
use core::time::Duration;
use std::collections::VecDeque;
use std::net::UdpSocket;
use std::time::Instant;

use ::client::net::{ClientNetPlugin, WantedMove};
use ::server::GameServerPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use lightyear::prelude::input::native::InputMarker;
use lightyear::prelude::{LinkOf, PeerId};
use shared::join_key::JoinKey;
use shared::movement::MoveInput;
use shared::protocol::{Player, Position};
use shared::zone::SPAWN_POINTS;

const RIGHT: MoveInput = MoveInput { x: 1, z: 0 };
const STILL: MoveInput = MoveInput { x: 0, z: 0 };

struct Game {
    server: App,
    clients: Vec<App>,
    address: SocketAddr,
}

fn headless() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::input::InputPlugin,
        StatesPlugin,
        bevy::diagnostic::DiagnosticsPlugin,
    ));
    app
}

fn start(mut app: App) -> App {
    app.finish();
    app.cleanup();
    app
}

fn new_server(address: SocketAddr) -> App {
    new_server_with_key(address, JoinKey::LOCAL_ONLY)
}

fn new_server_with_key(bind: SocketAddr, key: JoinKey) -> App {
    let mut app = headless();
    app.add_plugins(GameServerPlugin { bind, key });
    start(app)
}

fn new_client(address: SocketAddr, client_id: u64) -> App {
    new_client_with_key(address, client_id, JoinKey::LOCAL_ONLY)
}

fn new_client_with_key(server: SocketAddr, client_id: u64, key: JoinKey) -> App {
    let mut app = headless();
    app.add_plugins(ClientNetPlugin {
        server,
        client_id,
        key,
    });
    start(app)
}

fn free_address() -> SocketAddr {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    socket.local_addr().unwrap()
}

impl Game {
    fn new(client_ids: &[u64]) -> Self {
        let address = free_address();
        Self {
            server: new_server(address),
            clients: client_ids
                .iter()
                .map(|&id| new_client(address, id))
                .collect(),
            address,
        }
    }

    fn update(&mut self) {
        self.server.update();
        for client in &mut self.clients {
            client.update();
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    fn run_for(&mut self, duration: Duration) {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            self.update();
        }
    }

    fn run_until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "timed out waiting until {what}");
            self.update();
        }
    }

    fn run_until_everyone_sees(&mut self, count: usize) {
        self.run_until("everyone sees everyone", |world| {
            world
                .clients
                .iter_mut()
                .chain([&mut world.server])
                .all(|app| players(app).len() == count)
        });
    }
}

/// Player ids and positions, sorted by id.
fn players(app: &mut App) -> Vec<(u64, Vec2)> {
    let world = app.world_mut();
    let mut players: Vec<_> = world
        .query::<(&Player, &Position)>()
        .iter(world)
        .map(|(player, position)| (player.0.to_bits(), position.0))
        .collect();
    players.sort_by_key(|&(id, _)| id);
    players
}

fn position_of(app: &mut App, id: u64) -> Vec2 {
    let id = PeerId::Netcode(id).to_bits();
    let found = players(app).into_iter().find(|player| player.0 == id);
    found.expect("player is missing").1
}

fn assert_close(a: Vec2, b: Vec2) {
    assert!(a.distance(b) < 0.01, "{a} and {b} differ");
}

#[test]
fn both_screens_agree_with_the_server() {
    let mut world = Game::new(&[1, 2]);
    world.run_until_everyone_sees(2);
    let start = position_of(&mut world.server, 1);
    let other_start = position_of(&mut world.server, 2);

    world.clients[0].world_mut().resource_mut::<WantedMove>().0 = RIGHT;
    world.run_until("player 1 walked", |world| {
        position_of(&mut world.server, 1).distance(start) > 2.0
    });
    world.clients[0].world_mut().resource_mut::<WantedMove>().0 = STILL;
    world.run_for(Duration::from_secs(1));

    let end = position_of(&mut world.server, 1);
    assert_close(position_of(&mut world.clients[0], 1), end);
    assert_close(position_of(&mut world.clients[1], 1), end);
    assert_close(position_of(&mut world.server, 2), other_start);
    assert_close(position_of(&mut world.clients[0], 2), other_start);
}

#[test]
fn cannot_steer_another_player() {
    let mut world = Game::new(&[1, 2]);
    world.run_until_everyone_sees(2);
    let victim_start = position_of(&mut world.server, 2);
    let own_start = position_of(&mut world.server, 1);

    // A modified client that claims both characters as its own.
    let cheater = world.clients[0].world_mut();
    let characters: Vec<Entity> = cheater
        .query_filtered::<Entity, With<Player>>()
        .iter(cheater)
        .collect();
    assert_eq!(characters.len(), 2);
    for character in characters {
        cheater
            .entity_mut(character)
            .insert(InputMarker::<MoveInput>::default());
    }
    cheater.resource_mut::<WantedMove>().0 = RIGHT;

    world.run_until("the cheater's own character walked", |world| {
        position_of(&mut world.server, 1).distance(own_start) > 1.0
    });
    assert_eq!(position_of(&mut world.server, 2), victim_start);
}

#[test]
fn leaving_removes_the_character() {
    let mut world = Game::new(&[1, 2]);
    world.run_until_everyone_sees(2);
    // Dropping the app closes its socket, like a crash or a lost connection.
    world.clients.pop();
    world.run_until_everyone_sees(1);
}

#[test]
fn client_rejoins_after_a_server_restart() {
    let mut world = Game::new(&[1]);
    world.run_until_everyone_sees(1);

    world.server = headless();
    world.run_until("the client noticed", |world| {
        players(&mut world.clients[0]).is_empty()
    });
    world.server = new_server(world.address);
    world.run_until_everyone_sees(1);
}

#[test]
fn only_the_right_key_gets_in() {
    let address = free_address();
    let key = JoinKey::random();
    let mut world = Game {
        server: new_server_with_key(address, key),
        clients: vec![
            new_client_with_key(address, 1, key),
            new_client_with_key(address, 2, JoinKey::random()),
            new_client_with_key(address, 3, JoinKey::LOCAL_ONLY),
        ],
        address,
    };
    world.run_until("the invited player is in", |world| {
        players(&mut world.clients[0]).len() == 1
    });
    // Long enough for the others to try again.
    world.run_for(Duration::from_secs(5));
    assert_eq!(players(&mut world.server).len(), 1);
    assert_eq!(position_of(&mut world.clients[0], 1), SPAWN_POINTS[0]);
    assert!(players(&mut world.clients[1]).is_empty());
    assert!(players(&mut world.clients[2]).is_empty());
}

/// Forwards one client's traffic to `server`, 50 ms late each way and without every 20th
/// packet. The client connects to the returned address, as it would to a home router.
fn slow_route_to(server: SocketAddr) -> SocketAddr {
    let outside = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let inside = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = outside.local_addr().unwrap();
    outside.set_nonblocking(true).unwrap();
    inside.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let mut client = None;
        let mut on_the_way = VecDeque::new();
        let mut received = 0;
        let mut buffer = [0; 2048];
        // Runs until the test program ends.
        loop {
            for (socket, to_server) in [(&outside, true), (&inside, false)] {
                while let Ok((length, sender)) = socket.recv_from(&mut buffer) {
                    if to_server {
                        client = Some(sender);
                    }
                    received += 1;
                    if received % 20 != 0 {
                        let packet = buffer[..length].to_vec();
                        on_the_way.push_back((Instant::now(), to_server, packet));
                    }
                }
            }
            while on_the_way
                .front()
                .is_some_and(|(sent, ..)| sent.elapsed() >= Duration::from_millis(50))
            {
                let (_, to_server, packet) = on_the_way.pop_front().unwrap();
                if to_server {
                    let _ = inside.send_to(&packet, server);
                } else if let Some(client) = client {
                    let _ = outside.send_to(&packet, client);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    address
}

#[test]
fn playable_over_a_slow_connection_that_loses_packets() {
    let address = free_address();
    let key = JoinKey::random();
    let mut world = Game {
        server: new_server_with_key(address, key),
        clients: vec![
            new_client_with_key(slow_route_to(address), 1, key),
            new_client_with_key(address, 2, key),
        ],
        address,
    };
    world.run_until_everyone_sees(2);
    world.run_for(Duration::from_secs(1));
    let start = position_of(&mut world.clients[0], 1);

    world.clients[0].world_mut().resource_mut::<WantedMove>().0 = RIGHT;
    // Less than the 100 ms it takes to hear back from the server.
    world.run_for(Duration::from_millis(80));
    assert_ne!(position_of(&mut world.clients[0], 1), start, "felt the lag");
    world.run_for(Duration::from_secs(1));
    world.clients[0].world_mut().resource_mut::<WantedMove>().0 = STILL;
    world.run_for(Duration::from_secs(2));

    let end = position_of(&mut world.server, 1);
    assert!(end.distance(start) > 2.0, "only got from {start} to {end}");
    assert_close(position_of(&mut world.clients[0], 1), end);
    assert_close(position_of(&mut world.clients[1], 1), end);
}

/// The server listens on every address, so the one players use is not the one it is bound to.
#[test]
fn can_join_through_another_address_of_the_server() {
    // Connecting a UDP socket sends nothing, it only picks the address of this computer.
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    probe.connect(("192.0.2.1", 9)).unwrap();
    let own_ip = probe.local_addr().unwrap().ip();
    assert!(!own_ip.is_loopback(), "this test needs a network");

    let port = free_address().port();
    let key = JoinKey::random();
    let address = SocketAddr::new(own_ip, port);
    let mut world = Game {
        server: new_server_with_key((Ipv4Addr::UNSPECIFIED, port).into(), key),
        clients: vec![new_client_with_key(address, 1, key)],
        address,
    };
    world.run_until_everyone_sees(1);
}

#[test]
fn strangers_get_no_answer_and_are_forgotten() {
    let mut world = Game::new(&[1]);
    world.run_until_everyone_sees(1);
    let strangers: Vec<_> = (0..100)
        .map(|_| {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            socket.set_nonblocking(true).unwrap();
            socket
        })
        .collect();
    for junk in [&[0; 1200][..], &[5; 40], &[255], &[]] {
        for stranger in &strangers {
            stranger.send_to(junk, world.address).unwrap();
        }
        world.run_for(Duration::from_millis(200));
    }
    let links = |world: &mut Game| {
        let server = world.server.world_mut();
        server.query::<&LinkOf>().iter(server).count()
    };
    let remembered = links(&mut world);
    assert!((2..=65).contains(&remembered), "{remembered} links");

    world.run_until("the strangers are forgotten", |world| links(world) == 1);
    assert_eq!(players(&mut world.server).len(), 1);
    for stranger in &strangers {
        assert!(stranger.recv(&mut [0; 1500]).is_err(), "got an answer");
    }
}
