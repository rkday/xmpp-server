## xmpp-server

A minimal Tokio TCP server that listens on port `5222`, accepts an XMPP XML stream, and handles a
basic SASL authentication flow.

Run it with:

```sh
cargo run
```

The server uses the requested domain as its response `from` value and generates a unique stream
ID. It advertises SASL `PLAIN`, validates the authcid/password through an `AuthBackend`, sends the
SASL result, resets the stream, advertises resource binding, and replies to a bind request. The
default `StubAuthBackend` accepts any username/password pair and is intended for development only;
applications can use `handle_connection_with_auth` with their own backend.

After binding, the server keeps the authenticated connection open and logs later stanzas, but does
not route or answer them yet.

`PLAIN` sends passwords in cleartext, so this development flow should only be used over a trusted
local connection until TLS is added. The executable also logs raw TCP XML chunks in both directions
to make protocol debugging easier; those logs include the base64-encoded authentication payload.

## Coverage

Coverage uses `cargo-llvm-cov` with stable Rust. Install `cargo-llvm-cov` first:

```sh
bash scripts/coverage.sh
```

The check prints a text report with missing lines and requires 100% total line coverage. It
excludes the TCP listener entry point in `src/main.rs`; connection handling remains covered by
the tests.

Run the unit and in-memory integration tests with:

```sh
cargo test
```
