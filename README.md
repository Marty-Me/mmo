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
On Linux you also need the development packages for ALSA, udev and Wayland
(`libasound2-dev libudev-dev libwayland-dev` on Ubuntu).

## Play with others

1. Whoever hosts runs `host.bat`, or `server --bind 0.0.0.0:5000`. The first start
   writes a join code to `join-code.txt`, next to where it was started.
2. The computer has to be reachable on **UDP** port 5000: allow it in the firewall and,
   for players elsewhere, forward it in the router.
3. Send each player the server's address and the code, privately. They run `join.bat`,
   or `client --server <address>:5000 --key <code>`. The host joins the same way, with
   the address `127.0.0.1`.

Without the code nobody gets in, and traffic is encrypted. It is one code for everybody,
though: anyone who has it could pretend to be another player or read their traffic, so
only invite people you trust. To shut someone out, delete `join-code.txt`, restart the
server and send the others the new code. Nothing here stops an attacker from flooding the
server with traffic. Accounts will replace the code later.

## Code

- `crates/shared`: movement rules, the zone and the network protocol, used by both sides
- `crates/server`: the game server, without a window
- `crates/client`: `net.rs` connects and predicts, `view.rs` draws and reads the keyboard

`cargo test --workspace` checks the rules and also runs a real server with real clients.

Built on [Bevy](https://bevy.org) 0.20 and
[Lightyear](https://github.com/cBournhonesque/lightyear) 0.31, which have to be
upgraded together.
