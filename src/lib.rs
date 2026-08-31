mod auth;
mod query_types;

pub use auth::{AuthBackend, AuthBackendError, StubAuthBackend};

use std::borrow::Cow;
use std::sync::Arc;
use tokio::io::{AsyncBufRead, AsyncWrite};
use tokio_xmpp::{
    parsers::{ns, stream_features::StreamFeatures},
    xmlstream::{accept_stream, StreamHeader, Timeouts},
};
use uuid::Uuid;

/// Accept an XMPP XML stream using the permissive development backend.
pub async fn handle_connection<Io>(
    stream: Io,
    peer: std::net::SocketAddr,
) -> Result<(), AuthBackendError>
where
    Io: AsyncBufRead + AsyncWrite + Send + Unpin + 'static,
{
    handle_connection_with_auth(stream, peer, Arc::new(StubAuthBackend)).await
}

/// Accept an XMPP XML stream and authenticate it with `backend`.
pub async fn handle_connection_with_auth<Io>(
    stream: Io,
    peer: std::net::SocketAddr,
    backend: Arc<dyn AuthBackend>,
) -> Result<(), AuthBackendError>
where
    Io: AsyncBufRead + AsyncWrite + Send + Unpin + 'static,
{
    let accepted = accept_stream(stream, ns::DEFAULT_NS, Timeouts::default()).await?;
    let incoming_header = accepted.header();
    println!("received packet from {peer}: stream header {incoming_header:?}");
    let server_domain = incoming_header
        .to
        .as_deref()
        .unwrap_or("localhost")
        .to_owned();

    let header = response_header(incoming_header);
    println!("sent packet to {peer}: stream header {header:?}");
    let pending_features = accepted.send_header(header).await?;

    let features = stream_features();
    println!("sent packet to {peer}: stream features {features:?}");
    let stream = pending_features
        .send_features::<tokio_xmpp::minidom::Element>(&features)
        .await?;

    auth::handle_stream(stream, backend, &server_domain, peer).await
}

pub(crate) fn response_header(incoming: StreamHeader<'_>) -> StreamHeader<'static> {
    let server_domain = incoming.to.as_deref().unwrap_or("localhost").to_owned();
    let client_address = incoming
        .from
        .as_deref()
        .map(|from| from.split('/').next().unwrap_or(from).to_owned());

    StreamHeader {
        from: Some(Cow::Owned(server_domain)),
        to: client_address.map(Cow::Owned),
        id: Some(Cow::Owned(Uuid::new_v4().to_string())),
    }
}

fn stream_features() -> StreamFeatures {
    StreamFeatures {
        sasl_mechanisms: ["PLAIN".to_owned()].into_iter().collect(),
        ..StreamFeatures::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_header_uses_domain_and_bare_client_address() {
        let response = response_header(StreamHeader {
            from: Some(Cow::Borrowed("alice@example.test/resource")),
            to: Some(Cow::Borrowed("example.test")),
            id: None,
        });

        assert_eq!(response.from.as_deref(), Some("example.test"));
        assert_eq!(response.to.as_deref(), Some("alice@example.test"));
        assert!(response.id.as_deref().is_some_and(|id| !id.is_empty()));
    }

    #[test]
    fn response_header_defaults_to_localhost_without_domain_or_client() {
        let response = response_header(StreamHeader::default());

        assert_eq!(response.from.as_deref(), Some("localhost"));
        assert_eq!(response.to, None);
        assert!(response.id.as_deref().is_some_and(|id| !id.is_empty()));
    }

    #[test]
    fn stream_features_advertise_placeholder_plain_authentication() {
        let features = stream_features();

        assert!(features.sasl_mechanisms.contains("PLAIN"));
        assert!(features.bind.is_none());
        assert!(features.starttls.is_none());
    }
}
