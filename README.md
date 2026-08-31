## xmpp-server

A minimal Tokio TCP server that listens on port `5222`, accepts an XMPP XML stream, prints the
first XML element it receives from each connection, and then closes that connection.

Run it with:

```sh
cargo run
```

The server uses the requested domain as its response `from` value and generates a unique stream
ID. It logs the received stream header, sent stream header, sent stream features, and first
received XML element. It then closes the connection. Authentication and other protocol handling
are not implemented yet; `PLAIN` is advertised only as a placeholder so clients receive valid
stream features.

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
