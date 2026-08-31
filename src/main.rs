use futures::StreamExt;
use std::borrow::Cow;
use tokio::io::BufStream;
use tokio::net::{TcpListener, TcpStream};
use tokio_xmpp::{
    parsers::{ns, stream_features::StreamFeatures},
    xmlstream::{accept_stream, StreamHeader, Timeouts},
};
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("0.0.0.0:5222").await?;
    println!("listening on tcp://0.0.0.0:5222");

    loop {
        let (stream, peer) = listener.accept().await?;
        println!("connection from {peer}");

        tokio::spawn(async move {
            if let Err(error) = handle_connection(stream, peer).await {
                eprintln!("connection error for {peer}: {error}");
            }
        });
    }
}

async fn handle_connection(
    stream: TcpStream,
    peer: std::net::SocketAddr,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let accepted =
        accept_stream(BufStream::new(stream), ns::DEFAULT_NS, Timeouts::default()).await?;
    println!(
        "received packet from {peer}: stream header {:?}",
        accepted.header()
    );

    let server_domain = accepted
        .header()
        .to
        .as_deref()
        .unwrap_or("localhost")
        .to_owned();
    let client_address = accepted
        .header()
        .from
        .as_deref()
        .map(|from| from.split('/').next().unwrap_or(from).to_owned());
    let header = StreamHeader {
        from: Some(Cow::Owned(server_domain)),
        to: client_address.map(Cow::Owned),
        id: Some(Cow::Owned(Uuid::new_v4().to_string())),
    };
    println!("sent packet to {peer}: stream header {header:?}");
    let pending_features = accepted.send_header(header).await?;

    let features = StreamFeatures {
        sasl_mechanisms: ["PLAIN".to_owned()].into_iter().collect(),
        ..StreamFeatures::default()
    };
    println!("sent packet to {peer}: stream features {features:?}");
    let mut stream = pending_features
        .send_features::<tokio_xmpp::minidom::Element>(&features)
        .await?;

    if let Some(message) = stream.next().await {
        println!("message from {peer}: {message:?}");
    }

    Ok(())
}
