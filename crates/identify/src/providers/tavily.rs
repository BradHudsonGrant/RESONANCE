//! Tavily web search, asked only for Bandcamp and SoundCloud pages and only with the user's own
//! key. Neither store allows its own search to be read, and a search API is how a track that
//! no catalogue holds is still found without the user opening a browser.

use resonance_core::identify::{Candidate, KnownTags};
use resonance_core::providers::ProviderKey;
use resonance_core::staging::title_with_mix;
use serde_json::{Value, json};

use crate::http::{HttpRequest, Secret};
use crate::provider::{
    IdentifyError, Lookup, MetadataProvider, Query, QueryKind, parse_json, text,
};
use crate::rate::RateLimit;

pub(crate) const ID: &str = "tavily";
const SEARCH: &str = "https://api.tavily.com/search";
/// Each search costs one credit of the free monthly allowance, and the best few results are
/// all a track needs.
const MAX_RESULTS: u64 = 5;
const STORE_DOMAINS: [&str; 2] = ["bandcamp.com", "soundcloud.com"];

pub struct Tavily;

impl MetadataProvider for Tavily {
    fn id(&self) -> &'static str {
        ID
    }

    fn answers(&self, kind: QueryKind) -> bool {
        kind == QueryKind::PageSearch
    }

    fn requires_key(&self, _kind: QueryKind) -> Option<ProviderKey> {
        Some(ProviderKey::Tavily)
    }

    fn key(&self) -> Option<ProviderKey> {
        Some(ProviderKey::Tavily)
    }

    fn rate_limit(&self) -> RateLimit {
        RateLimit::per_second(1)
    }

    /// Candidates that carry only the page address. The pipeline reads each page with the
    /// store's own provider, so nothing Tavily says about a page is used as a tag.
    fn lookup(
        &self,
        query: &Query<'_>,
        lookup: &Lookup<'_>,
    ) -> Result<Vec<Candidate>, IdentifyError> {
        let Query::PageSearch(known) = query else {
            return Ok(Vec::new());
        };
        let Some(terms) = search_terms(known) else {
            return Ok(Vec::new());
        };
        let Some(key) = lookup.key() else {
            return Err(IdentifyError::Refused {
                provider: ID,
                reason: "no API key",
            });
        };
        let body = json!({
            "query": terms,
            "max_results": MAX_RESULTS,
            "include_domains": STORE_DOMAINS,
        });
        let request =
            HttpRequest::post_json(SEARCH, body.to_string()).with_secret(Secret::Header {
                name: "Authorization",
                value: format!("Bearer {}", key.expose()),
            });
        let Some(body) = lookup.fetch(&request)? else {
            return Ok(Vec::new());
        };
        Ok(page_addresses(&parse_json(ID, &body)?)
            .into_iter()
            .map(|url| Candidate {
                provider: ID.to_owned(),
                url: Some(url),
                ..Candidate::default()
            })
            .collect())
    }
}

/// The artist and the full title with its mix, the way a store page names the track.
fn search_terms(known: &KnownTags) -> Option<String> {
    let artist = known.artist.as_deref()?.trim();
    let title = known.title.as_deref()?.trim();
    if artist.is_empty() || title.is_empty() {
        return None;
    }
    Some(format!(
        "{artist} {}",
        title_with_mix(title, known.mix.as_deref())
    ))
}

fn page_addresses(answer: &Value) -> Vec<String> {
    answer
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|result| text(result, "url"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_names_the_artist_and_the_full_title() {
        let known = KnownTags {
            artist: Some("Ada Marsh".to_owned()),
            title: Some("Blue Hour".to_owned()),
            mix: Some("Kit Rowe Edit".to_owned()),
            ..KnownTags::default()
        };
        assert_eq!(
            search_terms(&known).as_deref(),
            Some("Ada Marsh Blue Hour (Kit Rowe Edit)")
        );
        let untitled = KnownTags {
            title: None,
            ..known
        };
        assert_eq!(search_terms(&untitled), None);
    }

    #[test]
    fn only_result_addresses_are_kept() {
        let answer = json!({ "results": [
            { "url": "https://kitrowe.bandcamp.com/track/blue-hour", "title": "Blue Hour" },
            { "title": "no address" },
            { "url": "https://soundcloud.com/kitrowe/blue-hour-edit" }
        ]});
        assert_eq!(
            page_addresses(&answer),
            [
                "https://kitrowe.bandcamp.com/track/blue-hour",
                "https://soundcloud.com/kitrowe/blue-hour-edit"
            ]
        );
    }
}
