use crate::query_types::IqDispatcher;
use async_trait::async_trait;
use futures::{SinkExt, StreamExt};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::io::{AsyncBufRead, AsyncWrite};
use tokio_xmpp::{
    parsers::{
        bind::{BindFeature, BindQuery, BindResponse},
        iq::Iq,
        jid::FullJid,
        ns,
        sasl::{self, DefinedCondition, Mechanism},
        stream_features::StreamFeatures,
    },
    xmlstream::{ReadError, XmlStream},
};
use uuid::Uuid;

/// An error returned by an authentication backend.
pub type AuthBackendError = Box<dyn std::error::Error + Send + Sync>;

/// Pluggable credential validation for XMPP SASL authentication.
#[async_trait]
pub trait AuthBackend: Send + Sync {
    /// Return whether the supplied username and password are valid.
    async fn authenticate(&self, username: &str, password: &str) -> Result<bool, AuthBackendError>;
}

/// Development authentication backend that accepts every username/password pair.
#[derive(Debug, Clone, Copy, Default)]
pub struct StubAuthBackend;

#[async_trait]
impl AuthBackend for StubAuthBackend {
    async fn authenticate(
        &self,
        _username: &str,
        _password: &str,
    ) -> Result<bool, AuthBackendError> {
        Ok(true)
    }
}

type Element = tokio_xmpp::minidom::Element;
type ServerStream<Io> = XmlStream<Io, Element>;

pub(crate) async fn handle_stream<Io>(
    mut stream: ServerStream<Io>,
    backend: Arc<dyn AuthBackend>,
    server_domain: &str,
    peer: std::net::SocketAddr,
) -> Result<(), AuthBackendError>
where
    Io: AsyncBufRead + AsyncWrite + Unpin,
{
    while let Some(message) = stream.next().await {
        let message = match message {
            Ok(message) => message,
            Err(ReadError::StreamFooterReceived) => break,
            Err(error) => return Err(error.into()),
        };
        println!("message from {peer}: {message:?}");

        let Some(auth) = sasl_auth(&message)? else {
            // Authentication is the only pre-authentication stream element we
            // implement. Keep the old server behaviour for other packets.
            break;
        };

        if auth.mechanism != Mechanism::Plain {
            send_sasl_failure(&mut stream, DefinedCondition::InvalidMechanism).await?;
            continue;
        }

        let Some((username, password)) = parse_plain_credentials(&auth.data) else {
            send_sasl_failure(&mut stream, DefinedCondition::IncorrectEncoding).await?;
            continue;
        };

        let authenticated = backend.authenticate(username, password).await;
        let authenticated = match authenticated {
            Ok(authenticated) => authenticated,
            Err(error) => {
                eprintln!("authentication backend failed for {username}: {error}");
                send_sasl_failure(&mut stream, DefinedCondition::TemporaryAuthFailure).await?;
                continue;
            }
        };

        if !authenticated {
            send_sasl_failure(&mut stream, DefinedCondition::NotAuthorized).await?;
            continue;
        }

        stream = accept_authenticated_stream(stream, peer).await?;
        handle_authenticated_stream(&mut stream, username, server_domain, peer).await?;
        break;
    }

    Ok(())
}

fn sasl_auth(element: &Element) -> Result<Option<sasl::Auth>, AuthBackendError> {
    if element.name() != "auth" || element.ns() != ns::SASL {
        return Ok(None);
    }

    Ok(Some(sasl::Auth::try_from(element.clone())?))
}

fn parse_plain_credentials(data: &[u8]) -> Option<(&str, &str)> {
    let fields: Vec<_> = data.split(|byte| *byte == 0).collect();
    if fields.len() != 3 || !fields[0].is_empty() {
        return None;
    }

    // PLAIN is exactly authzid NUL authcid NUL passwd. The stub and backend
    // authenticate the authcid; authorization identities are not implemented.
    Some((
        std::str::from_utf8(fields[1]).ok()?,
        std::str::from_utf8(fields[2]).ok()?,
    ))
}

async fn send_sasl_failure<Io>(
    stream: &mut ServerStream<Io>,
    condition: DefinedCondition,
) -> Result<(), std::io::Error>
where
    Io: AsyncBufRead + AsyncWrite + Unpin,
{
    let failure: Element = sasl::Failure {
        defined_condition: condition,
        texts: BTreeMap::new(),
    }
    .into();
    stream.send(&failure).await
}

async fn accept_authenticated_stream<Io>(
    stream: ServerStream<Io>,
    peer: std::net::SocketAddr,
) -> Result<ServerStream<Io>, AuthBackendError>
where
    Io: AsyncBufRead + AsyncWrite + Unpin,
{
    let success: Element = sasl::Success { data: Vec::new() }.into();
    let accepted = stream.accept_reset(&success).await?;
    let incoming_header = accepted.header();
    println!("received packet from {peer}: authenticated stream header {incoming_header:?}");

    let header = crate::response_header(incoming_header);
    let pending_features = accepted.send_header(header).await?;
    let features = authenticated_stream_features();
    println!("sent packet to {peer}: authenticated stream features {features:?}");

    Ok(pending_features.send_features::<Element>(&features).await?)
}

async fn handle_authenticated_stream<Io>(
    stream: &mut ServerStream<Io>,
    username: &str,
    domain: &str,
    peer: std::net::SocketAddr,
) -> Result<(), AuthBackendError>
where
    Io: AsyncBufRead + AsyncWrite + Unpin,
{
    let dispatcher = IqDispatcher::new(domain)?;
    let Some(message) = stream.next().await else {
        return Ok(());
    };
    let message = match message {
        Ok(message) => message,
        Err(ReadError::StreamFooterReceived) => return Ok(()),
        Err(error) => return Err(error.into()),
    };

    let (from, id, payload) = match Iq::try_from(message.clone()) {
        Ok(Iq::Set {
            from, id, payload, ..
        }) => (from, id, payload),
        _ => {
            println!("message from {peer}: {message:?}");
            return Ok(());
        }
    };

    let bind = BindQuery::try_from(payload)?;
    let resource = bind
        .resource
        .unwrap_or_else(|| format!("resource-{}", Uuid::new_v4().simple()));
    let full_jid = format!("{username}@{domain}/{resource}");
    let jid = FullJid::new(&full_jid)?;
    let response = Iq::from_result(id, Some(BindResponse { jid }));
    let response: Element = response.into();
    stream.send(&response).await?;

    // Keep the authenticated stream alive. A complete session will continue
    // with presence and stanzas; routing those stanzas is future work, but
    // dropping the connection here makes clients remain in "Connecting".
    let _ = from;
    while let Some(message) = stream.next().await {
        let message = match message {
            Ok(message) => message,
            Err(ReadError::StreamFooterReceived) => return Ok(()),
            Err(error) => return Err(error.into()),
        };

        let iq = match Iq::try_from(message.clone()) {
            Ok(iq) => iq,
            Err(_) => {
                println!("message from {peer}: {}", element_xml(&message));
                continue;
            }
        };

        if let Some(response) = dispatcher.dispatch(iq)? {
            let response: Element = response.into();
            stream.send(&response).await?;
        }
    }

    Ok(())
}

fn element_xml(element: &Element) -> String {
    let mut xml = Vec::new();
    if element.write_to(&mut xml).is_ok() {
        String::from_utf8_lossy(&xml).into_owned()
    } else {
        format!("{element:?}")
    }
}

fn authenticated_stream_features() -> StreamFeatures {
    StreamFeatures {
        bind: Some(BindFeature { required: true }),
        ..StreamFeatures::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_credentials_with_empty_authorization_identity() {
        assert_eq!(
            parse_plain_credentials(b"\0alice\0secret"),
            Some(("alice", "secret"))
        );
    }

    #[test]
    fn rejects_malformed_plain_credentials() {
        assert_eq!(parse_plain_credentials(b"alice\0secret"), None);
        assert_eq!(parse_plain_credentials(b"\0alice"), None);
        assert_eq!(parse_plain_credentials(b"\0alice\0secret\0extra"), None);
        assert_eq!(parse_plain_credentials(b"admin\0alice\0secret"), None);
    }
}
