use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, BufStream, ReadBuf};
use tokio::net::TcpListener;
use tokio::net::TcpStream;
use xmpp_server::handle_connection;

struct LoggingTcpStream {
    stream: TcpStream,
    peer: std::net::SocketAddr,
}

impl LoggingTcpStream {
    fn new(stream: TcpStream, peer: std::net::SocketAddr) -> Self {
        Self { stream, peer }
    }
}

impl AsyncRead for LoggingTcpStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let bytes_before = buffer.filled().len();
        let result = Pin::new(&mut self.stream).poll_read(cx, buffer);
        if let Poll::Ready(Ok(())) = &result {
            let bytes = &buffer.filled()[bytes_before..];
            if !bytes.is_empty() {
                println!(
                    "received XML bytes from {}: {}",
                    self.peer,
                    String::from_utf8_lossy(bytes)
                );
            }
        }
        result
    }
}

impl AsyncWrite for LoggingTcpStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let result = Pin::new(&mut self.stream).poll_write(cx, bytes);
        if let Poll::Ready(Ok(bytes_written)) = &result {
            if *bytes_written != 0 {
                println!(
                    "sent XML bytes to {}: {}",
                    self.peer,
                    String::from_utf8_lossy(&bytes[..*bytes_written])
                );
            }
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("0.0.0.0:5222").await?;
    println!("listening on tcp://0.0.0.0:5222");

    loop {
        let (stream, peer) = listener.accept().await?;
        println!("connection from {peer}");

        tokio::spawn(async move {
            let stream = LoggingTcpStream::new(stream, peer);
            if let Err(error) = handle_connection(BufStream::new(stream), peer).await {
                eprintln!("connection error for {peer}: {error}");
            }
        });
    }
}
