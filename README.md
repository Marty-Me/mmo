# Social horizontal MMO (working title)

Step 1 of the prototype: players walk around together in one small zone. The
server decides where everyone is; clients only send the direction they want to go.

## Play on Windows

Unzip the prebuilt package and run `play.bat`. It opens a server and two game
windows, one of which walks by itself. Click the other window and walk with WASD
or the arrow keys. Close the server's console window to stop it.

## Build it yourself

Install [Rust](https://rustup.rs) (on Windows, accept the Visual Studio build
tools it asks for). Then, in separate terminals:

```
cargo run -p server
cargo run -p client
cargo run -p client -- --autowalk
```

The first build compiles the whole engine and takes a while. Later ones take seconds.
On Linux you also need the development packages for ALSA and udev
(`libasound2-dev libudev-dev` on Ubuntu).

To play from another computer on your network, start the server with
`--bind 0.0.0.0:5000` and the client with `--server <server's IP address>:5000`.
Do not open it to the internet yet: there are no accounts, so anyone could join
under any player id.

## Code

- `crates/shared`: movement rules, the zone and the network protocol, used by both sides
- `crates/server`: the game server, without a window
- `crates/client`: `net.rs` connects and predicts, `view.rs` draws and reads the keyboard

`cargo test --workspace` checks the rules and also runs a real server with real clients.

Built on [Bevy](https://bevy.org) 0.20 and
[Lightyear](https://github.com/cBournhonesque/lightyear) 0.31, which have to be
upgraded together.
