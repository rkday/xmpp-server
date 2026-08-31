use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};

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
    mut stream: TcpStream,
    peer: std::net::SocketAddr,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut buffer = [0; 4096];

    loop {
        let bytes_read = stream.read(&mut buffer).await?;
        if bytes_read == 0 {
            println!("connection closed by {peer}");
            return Ok(());
        }

        println!(
            "message from {peer}: {}",
            String::from_utf8_lossy(&buffer[..bytes_read])
        );

        return Ok(());
    }
}
