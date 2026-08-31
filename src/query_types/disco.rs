use tokio_xmpp::minidom::Element;
use tokio_xmpp::parsers::{
    disco::{DiscoInfoQuery, DiscoInfoResult, DiscoItemsQuery, DiscoItemsResult, Identity},
    ns,
};

pub(super) fn info(payload: &Element) -> Result<Element, tokio_xmpp::FromElementError> {
    let query = DiscoInfoQuery::try_from(payload.clone())?;
    let result = DiscoInfoResult {
        node: query.node,
        identities: vec![Identity {
            category: "account".to_owned(),
            type_: "registered".to_owned(),
            lang: None,
            name: None,
        }],
        features: [ns::DISCO_INFO.to_owned()].into_iter().collect(),
        extensions: Vec::new(),
    };

    Ok(result.into())
}

pub(super) fn items(payload: &Element) -> Result<Element, tokio_xmpp::FromElementError> {
    let query = DiscoItemsQuery::try_from(payload.clone())?;
    let result = DiscoItemsResult {
        node: query.node,
        items: Vec::new(),
        rsm: None,
    };

    Ok(result.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_minimal_info_response() {
        let request: Element = r#"<query xmlns='http://jabber.org/protocol/disco#info'/>"#
            .parse()
            .unwrap();
        let response = info(&request).unwrap();
        let response = DiscoInfoResult::try_from(response).unwrap();

        assert_eq!(response.identities.len(), 1);
        assert_eq!(response.identities[0].category, "account");
        assert_eq!(response.identities[0].type_, "registered");
        assert_eq!(
            response.features,
            [ns::DISCO_INFO.to_owned()].into_iter().collect()
        );
        assert!(response.extensions.is_empty());
    }

    #[test]
    fn builds_empty_items_response() {
        let request: Element = r#"<query xmlns='http://jabber.org/protocol/disco#items'/>"#
            .parse()
            .unwrap();
        let response = items(&request).unwrap();
        let response = DiscoItemsResult::try_from(response).unwrap();

        assert!(response.items.is_empty());
        assert!(response.rsm.is_none());
    }

    #[test]
    fn preserves_discovery_node() {
        let request: Element =
            r#"<query xmlns='http://jabber.org/protocol/disco#items' node='server'/>"#
                .parse()
                .unwrap();
        let response = DiscoItemsResult::try_from(items(&request).unwrap()).unwrap();

        assert_eq!(response.node.as_deref(), Some("server"));
    }
}
