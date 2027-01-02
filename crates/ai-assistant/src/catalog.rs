use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashSet, io::Read, time::Duration};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_PAGES: usize = 10;
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogProvider {
    Openai,
    Gemini,
    Openrouter,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
}

fn endpoint(provider: &CatalogProvider) -> &'static str {
    match provider {
        CatalogProvider::Openai => "https://api.openai.com/v1/models",
        CatalogProvider::Gemini => "https://generativelanguage.googleapis.com/v1beta/models",
        CatalogProvider::Openrouter => "https://openrouter.ai/api/v1/models/user",
    }
}
fn parse_page(
    provider: &CatalogProvider,
    body: &Value,
) -> Result<(Vec<ModelEntry>, Option<String>), String> {
    let items = body
        .get(if matches!(provider, CatalogProvider::Gemini) {
            "models"
        } else {
            "data"
        })
        .and_then(Value::as_array)
        .ok_or("Invalid model catalog response")?;
    let mut models = Vec::new();
    for item in items {
        if matches!(provider, CatalogProvider::Gemini)
            && !item
                .get("supportedGenerationMethods")
                .and_then(Value::as_array)
                .is_some_and(|methods| {
                    methods
                        .iter()
                        .any(|v| v.as_str() == Some("generateContent"))
                })
        {
            continue;
        }
        if matches!(provider, CatalogProvider::Openrouter)
            && item
                .pointer("/architecture/output_modalities")
                .and_then(Value::as_array)
                .is_some_and(|v| !v.iter().any(|m| m.as_str() == Some("text")))
        {
            continue;
        }
        let raw = item
            .get(if matches!(provider, CatalogProvider::Gemini) {
                "name"
            } else {
                "id"
            })
            .and_then(Value::as_str)
            .unwrap_or("");
        let id = if matches!(provider, CatalogProvider::Gemini) {
            raw.strip_prefix("models/").unwrap_or(raw)
        } else {
            raw
        };
        if id.trim().is_empty() || id.len() > 200 || id.chars().any(char::is_control) {
            continue;
        }
        let label = if matches!(provider, CatalogProvider::Gemini) {
            item.get("displayName")
        } else {
            item.get("name")
        }
        .and_then(Value::as_str)
        .unwrap_or(id);
        let name = if label.len() > 300 || label.chars().any(char::is_control) {
            id
        } else {
            label
        };
        models.push(ModelEntry {
            id: id.into(),
            name: name.into(),
        });
    }
    let next = if matches!(provider, CatalogProvider::Gemini) {
        body.get("nextPageToken")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    } else {
        None
    };
    Ok((models, next))
}
pub fn list(provider: CatalogProvider, api_key: String) -> Result<Vec<ModelEntry>, String> {
    let key = api_key.trim();
    if key.is_empty() || key.len() > 4096 || key.chars().any(char::is_control) {
        return Err("Invalid API key".into());
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Cannot initialize HTTPS client")?;
    let mut token: Option<String> = None;
    let mut seen = HashSet::new();
    let mut models = Vec::new();
    for _ in 0..MAX_PAGES {
        let mut url =
            reqwest::Url::parse(endpoint(&provider)).map_err(|_| "Invalid catalog endpoint")?;
        if matches!(provider, CatalogProvider::Gemini) {
            let mut query = url.query_pairs_mut();
            query.append_pair("pageSize", "1000");
            if let Some(t) = &token {
                query.append_pair("pageToken", t);
            }
        }
        let request = client.get(url);
        let request = if matches!(provider, CatalogProvider::Gemini) {
            request.header("x-goog-api-key", key)
        } else {
            request.bearer_auth(key)
        };
        let response = request.send().map_err(|e| {
            if e.is_timeout() {
                "Model request timed out"
            } else {
                "Unable to connect to the provider"
            }
        })?;
        if !response.status().is_success() {
            return Err(format!(
                "Model list returned HTTP {}. Check your API key and model-list permissions.",
                response.status().as_u16()
            ));
        }
        let mut bytes = Vec::new();
        response
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Unable to read model list")?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Model list is too large".into());
        }
        let body: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid model catalog response")?;
        let (page, next) = parse_page(&provider, &body)?;
        models.extend(page);
        match next {
            None => {
                models.sort_by(|a, b| a.id.to_lowercase().cmp(&b.id.to_lowercase()));
                models.dedup_by(|a, b| a.id == b.id);
                return Ok(models);
            }
            Some(t) => {
                if t.len() > 4096 || !seen.insert(t.clone()) {
                    return Err("Invalid model catalog pagination".into());
                }
                token = Some(t)
            }
        }
    }
    Err("Model catalog has too many pages".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn maps_openai_ids_and_rejects_malformed_responses() {
        let (m, next) = parse_page(
            &CatalogProvider::Openai,
            &json!({"data":[{"id":"gpt-x"},{"id":""}]}),
        )
        .unwrap();
        assert_eq!(
            m,
            vec![ModelEntry {
                id: "gpt-x".into(),
                name: "gpt-x".into()
            }]
        );
        assert!(next.is_none());
        assert!(parse_page(&CatalogProvider::Openai, &json!({})).is_err())
    }
    #[test]
    fn google_filters_generation_models_and_exposes_page_token() {
        let (m,next)=parse_page(&CatalogProvider::Gemini,&json!({"models":[{"name":"models/gemini-x","displayName":"Gemini X","supportedGenerationMethods":["generateContent"]},{"name":"models/embed","supportedGenerationMethods":["embedContent"]}],"nextPageToken":"next"})).unwrap();
        assert_eq!(
            m,
            vec![ModelEntry {
                id: "gemini-x".into(),
                name: "Gemini X".into()
            }]
        );
        assert_eq!(next.as_deref(), Some("next"))
    }
    #[test]
    fn router_excludes_explicit_non_text_output() {
        let (m,_)=parse_page(&CatalogProvider::Openrouter,&json!({"data":[{"id":"x/chat","name":"Chat","architecture":{"output_modalities":["text"]}},{"id":"x/audio","architecture":{"output_modalities":["audio"]}}]})).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].id, "x/chat")
    }
    #[test]
    fn only_fixed_provider_https_endpoints_are_used() {
        for p in [
            CatalogProvider::Openai,
            CatalogProvider::Gemini,
            CatalogProvider::Openrouter,
        ] {
            assert!(endpoint(&p).starts_with("https://"))
        }
    }
}
