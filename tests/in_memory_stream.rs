use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt, BufStream, DuplexStream};
use tokio::time::{timeout, Duration};
use xmpp_server::handle_connection;

const STREAM_HEADER: &[u8] = br#"<stream:stream to="example.test" xmlns="jabber:client" xmlns:stream="http://etherx.jabber.org/streams" version="1.0">"#;
const MESSAGE: &[u8] = br#"<message xmlns="jabber:client"><body>hello</body></message>"#;

fn peer() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5222)
}

async fn read_until<R: AsyncRead + Unpin>(
    stream: &mut R,
    marker: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let mut output = Vec::new();
    let mut buffer = [0; 1024];

    loop {
        let bytes_read = timeout(Duration::from_secs(1), stream.read(&mut buffer)).await??;
        if bytes_read == 0 {
            return Err("stream closed before expected XML marker".into());
        }

        output.extend_from_slice(&buffer[..bytes_read]);
        if output.windows(marker.len()).any(|window| window == marker) {
            return Ok(output);
        }
    }
}

async fn start_server() -> (
    DuplexStream,
    tokio::task::JoinHandle<Result<(), Box<dyn std::error::Error + Send + Sync>>>,
) {
    let (client, server) = tokio::io::duplex(8192);
    let task = tokio::spawn(handle_connection(BufStream::new(server), peer()));
    (client, task)
}

#[tokio::test]
async fn performs_handshake_and_closes_after_first_message() {
    let (mut client, task) = start_server().await;

    client.write_all(STREAM_HEADER).await.unwrap();
    let response = read_until(&mut client, b"</stream:features>")
        .await
        .unwrap();
    let response = String::from_utf8(response).unwrap();

    assert!(response.contains("from='example.test'"));
    assert!(response.contains("id='"));
    assert!(response.contains("<mechanism>PLAIN</mechanism>"));

    client.write_all(MESSAGE).await.unwrap();
    assert!(task.await.unwrap().is_ok());

    let mut byte = [0; 1];
    assert_eq!(client.read(&mut byte).await.unwrap(), 0);
}

#[tokio::test]
async fn accepts_stream_footer_without_tcp() {
    let (mut client, task) = start_server().await;

    client.write_all(STREAM_HEADER).await.unwrap();
    read_until(&mut client, b"</stream:features>")
        .await
        .unwrap();
    client.write_all(b"</stream:stream>").await.unwrap();

    assert!(task.await.unwrap().is_ok());
}
