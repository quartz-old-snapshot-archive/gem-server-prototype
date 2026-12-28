# gem-server

Serve trusted quartz application gems over TCP. The portable Rust build
has no dependencies outside the standard library.

## Linux and other Rust hosts

```text
cargo build --release --locked --offline
./target/release/gem-server /srv/quartz/gems
```

The default address is 127.0.0.1:7042. For a private network, pass a second
argument with the server's private IPv4 address and port. Put that endpoint
on a line in the client's ~/Configuration/repositories.

Use a dedicated directory of trusted NAME.gem files. The server checks the
name against the manifest prefix and opens regular files at startup.
Publish by atomic replacement and restart to refresh the catalog.
The server handles one connection at a time with ten-second I/O timeouts.

Run as an unprivileged account with read-only access. Use a private network
or authenticated tunnel. The wire protocol has no encryption, signatures
or client authentication. Do not expose it to the public Internet.
This serves actual gem files. Keep depot for the recipe-only VPS design.

## Native quartz

The global gem is preinstalled. Start it with `gem-server ~/catalog` on a
network-enabled boot. The native application uses a granted catalog document.
Both builds share src/protocol.rs. See [the protocol](gem-server.md).

Keep this checkout beside quartz. From the quartz checkout, run
`cargo quartz sync-app gem-server` to import the sources and
`cargo quartz check-repository` to test two disposable guests.
The native Cargo manifest stays in quartz. The standalone manifest builds
the portable executable.
