//! # Provider catalog
//!
//! The built-in AI services, matching `Providers.kt` (phone) and `desktop/renderer/brain.js` (PC) in exact order,
//! IDs, base addresses and default models. The order is the order Atlas falls back in when a service runs out.
//!
//! Also holds key-shape guessing (`guess` / `key_target`) and the user's custom OpenAI-compatible services.

use serde::{Deserialize, Serialize};

/// Which wire dialect a provider speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Google Gemini REST (`generateContent`).
    Gemini,
    /// OpenAI Chat Completions (used by OpenAI, OpenRouter, Groq, Cerebras, DeepSeek, xAI, Ollama, etc.).
    OpenAi,
    /// Anthropic Messages API (`v1/messages`).
    Anthropic,
}

/// One AI service definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    /// Stable identifier (`gemini`, `openai`, `anthropic`, or `c_...` for user-added services).
    pub id: String,
    /// Display name shown to the user.
    pub name: String,
    /// Wire dialect this service speaks.
    pub style: Style,
    /// Base API URL (no trailing slash except Gemini's `models/` prefix).
    pub base_url: String,
    /// Default model ID supporting tool calling.
    pub default_model: String,
    /// Where the user can obtain a key.
    pub key_url: String,
    /// Key prefix hint for the settings UI.
    pub key_hint: String,
    /// One-line note for the Brain settings page.
    pub note: String,
    /// Whether this service was added by the user (or is the generic `custom` slot).
    pub custom: bool,
}

impl Provider {
    #[allow(clippy::too_many_arguments)]
    fn built_in_entry(
        id: &str,
        name: &str,
        style: Style,
        base_url: &str,
        default_model: &str,
        key_url: &str,
        key_hint: &str,
        note: &str,
        custom: bool,
    ) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            style,
            base_url: base_url.to_owned(),
            default_model: default_model.to_owned(),
            key_url: key_url.to_owned(),
            key_hint: key_hint.to_owned(),
            note: note.to_owned(),
            custom,
        }
    }

    /// Creates a user-defined OpenAI-compatible provider entry (`c_...`).
    pub fn custom_service(id: impl Into<String>, name: impl Into<String>, base_url: &str, model: &str) -> Self {
        let trimmed_name: String = name.into().trim().chars().take(40).collect();
        Self {
            id: id.into(),
            name: trimmed_name,
            style: Style::OpenAi,
            base_url: base_url.trim().trim_end_matches('/').to_owned(),
            default_model: model.trim().to_owned(),
            key_url: String::new(),
            key_hint: "your key".to_owned(),
            note: "Added by you".to_owned(),
            custom: true,
        }
    }

    /// Whether this provider has enough configuration to be called (built-in, or custom with a non-empty URL).
    pub fn reachable(&self, override_base_url: Option<&str>) -> bool {
        if !self.custom {
            return true;
        }
        !self.effective_base_url(override_base_url).is_empty()
    }

    /// Resolves the effective base URL, applying an override only for the generic `custom` provider (matching
    /// `Providers.baseUrl` in Kotlin).
    pub fn effective_base_url<'a>(&'a self, override_base_url: Option<&'a str>) -> &'a str {
        if self.id == "custom" {
            override_base_url.map_or("", |u| u.trim().trim_end_matches('/'))
        } else {
            self.base_url.as_str()
        }
    }
}

/// Gemini's default endpoint.
pub const GEMINI_ENDPOINT: &str = "https://generativelanguage.googleapis.com/v1beta/models/";
/// Gemini's default model.
pub const GEMINI_DEFAULT_MODEL: &str = "gemini-3.8-flash";

/// The 15 built-in phone providers, in the exact fallback order of `Providers.kt`.
pub fn built_in() -> Vec<Provider> {
    vec![
        Provider::built_in_entry(
            "gemini",
            "Gemini",
            Style::Gemini,
            GEMINI_ENDPOINT,
            GEMINI_DEFAULT_MODEL,
            "https://aistudio.google.com/apikey",
            "AIza…",
            "Google. Free tier with limits; the best all-rounder for Atlas",
            false,
        ),
        Provider::built_in_entry(
            "openai",
            "OpenAI",
            Style::OpenAi,
            "https://api.openai.com/v1",
            "gpt-6-sol",
            "https://platform.openai.com/api-keys",
            "sk-…",
            "Paid",
            false,
        ),
        Provider::built_in_entry(
            "anthropic",
            "Claude",
            Style::Anthropic,
            "https://api.anthropic.com/v1",
            "claude-sonnet-5-5",
            "https://console.anthropic.com/settings/keys",
            "sk-ant-…",
            "Paid",
            false,
        ),
        Provider::built_in_entry(
            "openrouter",
            "OpenRouter",
            Style::OpenAi,
            "https://openrouter.ai/api/v1",
            "openrouter/auto",
            "https://openrouter.ai/keys",
            "sk-or-…",
            "Many models behind one key; some free",
            false,
        ),
        Provider::built_in_entry(
            "groq",
            "Groq",
            Style::OpenAi,
            "https://api.groq.com/openai/v1",
            "openai/gpt-oss-120b",
            "https://console.groq.com/keys",
            "gsk_…",
            "Very fast; free tier with limits",
            false,
        ),
        Provider::built_in_entry(
            "cerebras",
            "Cerebras",
            Style::OpenAi,
            "https://api.cerebras.ai/v1",
            "gpt-oss-120b",
            "https://cloud.cerebras.ai",
            "your key",
            "Very fast; $5 trial credit for 30 days, then paid",
            false,
        ),
        Provider::built_in_entry(
            "sambanova",
            "SambaNova",
            Style::OpenAi,
            "https://api.sambanova.ai/v1",
            "gpt-oss-120b",
            "https://cloud.sambanova.ai",
            "your key",
            "Fast; free tier of 20 requests a day",
            false,
        ),
        Provider::built_in_entry(
            "cohere",
            "Cohere",
            Style::OpenAi,
            "https://api.cohere.ai/compatibility/v1",
            "command-a-plus-05-2026",
            "https://dashboard.cohere.com/api-keys",
            "your key",
            "Free trial key: 1,000 calls a month",
            false,
        ),
        Provider::built_in_entry(
            "mistral",
            "Mistral",
            Style::OpenAi,
            "https://api.mistral.ai/v1",
            "mistral-large-latest",
            "https://console.mistral.ai",
            "your key",
            "Paid (the API needs billing turned on)",
            false,
        ),
        Provider::built_in_entry(
            "zai",
            "Z.AI (GLM)",
            Style::OpenAi,
            "https://api.z.ai/api/paas/v4",
            "glm-5.3",
            "https://z.ai/model-api",
            "your key",
            "GLM models; paid",
            false,
        ),
        Provider::built_in_entry(
            "fireworks",
            "Fireworks",
            Style::OpenAi,
            "https://api.fireworks.ai/inference/v1",
            "accounts/fireworks/models/kimi-k2-instruct-0905",
            "https://fireworks.ai",
            "your key",
            "Open models; paid",
            false,
        ),
        Provider::built_in_entry(
            "ovh",
            "OVHcloud AI",
            Style::OpenAi,
            "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
            "Qwen3.5-397B-A17B",
            "https://endpoints.ai.cloud.ovh.net",
            "your key",
            "European hosting; paid",
            false,
        ),
        Provider::built_in_entry(
            "deepseek",
            "DeepSeek",
            Style::OpenAi,
            "https://api.deepseek.com/v1",
            "deepseek-chat",
            "https://platform.deepseek.com/api_keys",
            "sk-…",
            "Cheap; paid",
            false,
        ),
        Provider::built_in_entry(
            "xai",
            "xAI Grok",
            Style::OpenAi,
            "https://api.x.ai/v1",
            "grok-4.7",
            "https://console.x.ai",
            "xai-…",
            "Paid",
            false,
        ),
        Provider::built_in_entry(
            "custom",
            "Other (OpenAI-compatible)",
            Style::OpenAi,
            "",
            "",
            "",
            "your key",
            "Any service that speaks the OpenAI chat format",
            true,
        ),
    ]
}

/// Finds a provider by ID in `list`.
pub fn by_id<'a>(list: &'a [Provider], id: &str) -> Option<&'a Provider> {
    list.iter().find(|p| p.id == id)
}

/// Guesses which service a pasted key belongs to from its prefix. Only unambiguous prefixes are matched.
/// Matches `Providers.guess` and `brain.js`'s `guess`.
pub fn guess_provider(key: &str) -> Option<&'static str> {
    let k = key.trim();
    if k.starts_with("AIza") {
        Some("gemini")
    } else if k.starts_with("sk-ant-") {
        Some("anthropic")
    } else if k.starts_with("sk-or-") {
        Some("openrouter")
    } else if k.starts_with("gsk_") {
        Some("groq")
    } else if k.starts_with("xai-") {
        Some("xai")
    } else if k.starts_with("sk-") {
        Some("openai")
    } else {
        None
    }
}

/// Decides which provider ID a pasted key should be filed under.
/// Matches `Providers.keyTarget`: unambiguous shapes route to their own service; generic `sk-` keys stay on the
/// currently shown OpenAI-compatible provider if one is open.
pub fn key_target<'a>(list: &[Provider], key: &str, shown_id: &'a str) -> &'a str {
    let Some(g) = guess_provider(key) else {
        return shown_id;
    };
    let shown = by_id(list, shown_id);
    if g == "openai" && shown.is_some_and(|p| p.id != "openai" && p.style == Style::OpenAi) {
        shown_id
    } else {
        // Static strings from `guess_provider` outlive `'a`.
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_matches_kotlin_order_and_ids() {
        let list = built_in();
        let ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "gemini",
                "openai",
                "anthropic",
                "openrouter",
                "groq",
                "cerebras",
                "sambanova",
                "cohere",
                "mistral",
                "zai",
                "fireworks",
                "ovh",
                "deepseek",
                "xai",
                "custom",
            ]
        );
    }

    #[test]
    fn guess_and_target_match_kotlin() {
        let list = built_in();
        assert_eq!(guess_provider("AIzaSy123"), Some("gemini"));
        assert_eq!(guess_provider("sk-ant-api03-1"), Some("anthropic"));
        assert_eq!(guess_provider("sk-or-v1-1"), Some("openrouter"));
        assert_eq!(guess_provider("gsk_abc"), Some("groq"));
        assert_eq!(guess_provider("xai-abc"), Some("xai"));
        assert_eq!(guess_provider("sk-proj-abc"), Some("openai"));
        assert_eq!(guess_provider("random-key"), None);

        assert_eq!(key_target(&list, "sk-ds-123", "deepseek"), "deepseek");
        assert_eq!(key_target(&list, "sk-proj-123", "gemini"), "openai");
        assert_eq!(key_target(&list, "AIzaSy123", "deepseek"), "gemini");
        assert_eq!(key_target(&list, "mystery", "groq"), "groq");
    }
}
