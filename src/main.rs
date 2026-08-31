use tokio::io::BufStream;
use tokio::net::TcpListener;
use xmpp_server::handle_connection;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("0.0.0.0:5222").await?;
    println!("listening on tcp://0.0.0.0:5222");

    loop {
        let (stream, peer) = listener.accept().await?;
        println!("connection from {peer}");

        tokio::spawn(async move {
            if let Err(error) = handle_connection(BufStream::new(stream), peer).await {
                eprintln!("connection error for {peer}: {error}");
            }
        });
    }
}
