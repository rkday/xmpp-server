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
