## xmpp-server

A minimal Tokio TCP server that listens on port `5222`, prints the first message it receives
from each connection, and then closes that connection.

Run it with:

```sh
cargo run
```

The server accepts multiple connections concurrently. It currently treats the first read from a
connection as a message and does not implement XMPP protocol handling yet.
