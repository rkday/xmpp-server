mod disco;

use crate::AuthBackendError;
use std::str::FromStr;
use tokio_xmpp::minidom::Element;
use tokio_xmpp::parsers::{
    iq::{Iq, IqHeader, IqPayload},
    jid::Jid,
    ns,
    stanza_error::{DefinedCondition, ErrorType, StanzaError},
};

/// Dispatches authenticated IQ requests to the query type that owns their
/// payload namespace.
pub(crate) struct IqDispatcher {
    server_jid: Jid,
}

impl IqDispatcher {
    pub(crate) fn new(server_domain: &str) -> Result<Self, AuthBackendError> {
        Ok(Self {
            server_jid: Jid::from_str(server_domain)?,
        })
    }

    /// Return a response for an IQ request, or `None` for a result/error that
    /// must not be treated as a new request.
    pub(crate) fn dispatch(&self, iq: Iq) -> Result<Option<Iq>, AuthBackendError> {
        let (header, payload) = iq.split();
        let IqHeader { from, id, .. } = header;

        let response = match payload {
            IqPayload::Get(payload) => self.dispatch_get(from, id, payload),
            IqPayload::Set(payload) => {
                Some(self.error(from, id, payload, DefinedCondition::FeatureNotImplemented))
            }
            IqPayload::Result(_) | IqPayload::Error(_) => None,
        };

        Ok(response)
    }

    fn dispatch_get(&self, from: Option<Jid>, id: String, payload: Element) -> Option<Iq> {
        if payload.is("query", ns::DISCO_INFO) {
            return Some(match disco::info(&payload) {
                Ok(response) => self.result(from, id, response),
                Err(_) => self.error(from, id, payload, DefinedCondition::BadRequest),
            });
        }

        if payload.is("query", ns::DISCO_ITEMS) {
            return Some(match disco::items(&payload) {
                Ok(response) => self.result(from, id, response),
                Err(_) => self.error(from, id, payload, DefinedCondition::BadRequest),
            });
        }

        Some(self.error(from, id, payload, DefinedCondition::FeatureNotImplemented))
    }

    fn result(&self, request_from: Option<Jid>, id: String, payload: Element) -> Iq {
        Iq::assemble(
            IqHeader {
                from: Some(self.server_jid.clone()),
                to: request_from,
                id,
            },
            IqPayload::Result(Some(payload)),
        )
    }

    fn error(
        &self,
        request_from: Option<Jid>,
        id: String,
        payload: Element,
        condition: DefinedCondition,
    ) -> Iq {
        Iq::Error {
            from: Some(self.server_jid.clone()),
            to: request_from,
            id,
            payload: Some(payload),
            error: StanzaError {
                type_: ErrorType::Cancel,
                by: None,
                defined_condition: condition,
                texts: Default::default(),
                other: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_xmpp::parsers::{
        disco::{DiscoInfoResult, DiscoItemsResult},
        iq::Iq,
    };

    fn parse_iq(xml: &str) -> Iq {
        let element: Element = xml.parse().unwrap();
        Iq::try_from(element).unwrap()
    }

    #[test]
    fn dispatches_info_query_with_correlated_addressing() {
        let dispatcher = IqDispatcher::new("example.test").unwrap();
        let response = dispatcher
            .dispatch(parse_iq(
                r#"<iq xmlns='jabber:client' type='get' from='alice@example.test/laptop' to='example.test' id='info-1'><query xmlns='http://jabber.org/protocol/disco#info'/></iq>"#,
            ))
            .unwrap()
            .unwrap();

        let Iq::Result {
            from,
            to,
            id,
            payload: Some(payload),
        } = response
        else {
            panic!("expected an IQ result");
        };
        let result = DiscoInfoResult::try_from(payload).unwrap();

        assert_eq!(from.unwrap().to_string(), "example.test");
        assert_eq!(to.unwrap().to_string(), "alice@example.test/laptop");
        assert_eq!(id, "info-1");
        assert_eq!(result.identities.len(), 1);
        assert!(result.features.contains(ns::DISCO_INFO));
    }

    #[test]
    fn dispatches_items_query_to_an_empty_result() {
        let dispatcher = IqDispatcher::new("example.test").unwrap();
        let response = dispatcher
            .dispatch(parse_iq(
                r#"<iq xmlns='jabber:client' type='get' id='items-1'><query xmlns='http://jabber.org/protocol/disco#items'/></iq>"#,
            ))
            .unwrap()
            .unwrap();

        let Iq::Result {
            id,
            payload: Some(payload),
            ..
        } = response
        else {
            panic!("expected an IQ result");
        };
        let result = DiscoItemsResult::try_from(payload).unwrap();

        assert_eq!(id, "items-1");
        assert!(result.items.is_empty());
    }

    #[test]
    fn rejects_an_unknown_query_without_losing_the_original_payload() {
        let dispatcher = IqDispatcher::new("example.test").unwrap();
        let response = dispatcher
            .dispatch(parse_iq(
                r#"<iq xmlns='jabber:client' type='get' id='unknown-1'><query xmlns='urn:example:unknown'/></iq>"#,
            ))
            .unwrap()
            .unwrap();

        let Iq::Error {
            id,
            payload: Some(payload),
            error,
            ..
        } = response
        else {
            panic!("expected an IQ error");
        };

        assert_eq!(id, "unknown-1");
        assert_eq!(payload.ns(), "urn:example:unknown");
        assert_eq!(
            error.defined_condition,
            DefinedCondition::FeatureNotImplemented
        );
    }

    #[test]
    fn ignores_iq_results_and_errors_instead_of_dispatching_them() {
        let dispatcher = IqDispatcher::new("example.test").unwrap();

        assert!(dispatcher
            .dispatch(parse_iq(
                r#"<iq xmlns='jabber:client' type='result' id='response-1'/>"#,
            ))
            .unwrap()
            .is_none());
    }
}
