//! The model through `atlas-brain`: the reviewed providers and key pool behind this crate's own
//! [`ModelSession`].
//!
//! An app in Rust (the desktop one) keeps its keys in its own secure store and implements [`Keys`]; its
//! [`Host`](crate::Host) then answers `provider` and `open_session` from a [`BrainModel`]. The phone doesn't need this:
//! its Kotlin key pool already calls `atlas-brain`, and reaches the runtime through `BotHost`.
//!
//! Only thinking comes from there. What a bot may *do* is decided by `atlas-rules` and the bot's own access, never by
//! `atlas-brain`'s tool marking, which is for display: it calls bookkeeping tools like `spawn_agent` "read" (P3-R12).

use crate::host::{BoxFuture, Clock, ModelError, ModelSession, Provider, StatusFn, ToolCall, ToolResult, Turn};
use atlas_brain::pool::route;
use atlas_brain::{CallFailure, Pool, RouterError, Session, SessionConfig};
use atlas_core::Secret;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

/// The app's AI services and keys. The rules for resting a key are `atlas_brain::pool`'s (`apply_rest`,
/// `apply_worked`); the app only stores the outcome.
pub trait Keys: Send + Sync + 'static {
    /// The service to think with now: the user's choice, or the next one with a ready key.
    fn active(&self) -> Option<atlas_brain::Provider>;
    /// A service by id.
    fn service(&self, id: &str) -> Option<atlas_brain::Provider>;
    /// The model to use on a service (its base address is the provider's own).
    fn model(&self, p: &atlas_brain::Provider) -> String {
        p.default_model.clone()
    }
    /// A ready key of a service, other than `except`.
    fn ready_key(&self, service: &str, except: &str) -> Option<Secret<String>>;
    /// A key failed with `code`: it rests, or is marked bad.
    fn rest(&self, service: &str, key: &str, code: u16, problem: &str, wait_ms: u64);
    /// A key worked.
    fn worked(&self, service: &str, key: &str);
    /// The next service with a ready key, other than `except`.
    fn fallback(&self, except: &str) -> Option<atlas_brain::Provider>;
    /// "Don't Switch Services" is on.
    fn dont_switch(&self) -> bool;
}

/// [`Keys`] as the router wants them.
struct Shared(Arc<dyn Keys>);

impl Pool for Shared {
    fn ready_key(&mut self, service_id: &str, except: &str) -> Option<String> {
        self.0.ready_key(service_id, except).map(|k| k.expose_secret().to_owned())
    }
    fn rest(&mut self, service_id: &str, key: &str, code: u16, problem: &str, wait_ms: u64) {
        self.0.rest(service_id, key, code, problem, wait_ms);
    }
    fn worked(&mut self, service_id: &str, key: &str) {
        self.0.worked(service_id, key);
    }
    fn fallback(&self, except: &str) -> Option<atlas_brain::Provider> {
        self.0.fallback(except)
    }
    fn dont_switch(&self) -> bool {
        self.0.dont_switch()
    }
}

/// Opens conversations for bots on the app's AI services.
#[derive(Clone)]
pub struct BrainModel {
    keys: Arc<dyn Keys>,
    clock: Arc<dyn Clock>,
    idle: Duration,
}

impl std::fmt::Debug for BrainModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrainModel").finish_non_exhaustive()
    }
}

impl BrainModel {
    /// With these keys. A call that hears nothing for two minutes counts as failed (then it's retried).
    pub fn new(keys: Arc<dyn Keys>, clock: Arc<dyn Clock>) -> Self {
        BrainModel { keys, clock, idle: Duration::from_secs(120) }
    }

    /// For [`Host::provider`](crate::Host::provider).
    pub fn provider(&self) -> Option<Provider> {
        self.keys.active().map(|p| Provider { id: p.id, name: p.name })
    }

    /// For [`Host::open_session`](crate::Host::open_session).
    pub fn open_session(&self, p: &Provider, brief: &str, tools: &[Value]) -> Result<Box<dyn ModelSession>, String> {
        let service = self.keys.service(&p.id).ok_or_else(|| format!("{} isn't set up.", p.name))?;
        let key = self.keys.ready_key(&p.id, "").ok_or_else(|| format!("No key for {}.", p.name))?;
        let session = Session::open(SessionConfig {
            provider: &service,
            api_key: key,
            model: self.keys.model(&service),
            base_url: service.base_url.clone(),
            history: &[],
            user: brief,
            media: &[],
            tools_gemini: Value::Array(tools.to_vec()),
        })
        .map_err(|f| f.message)?;
        Ok(Box::new(BrainSession {
            keys: self.keys.clone(),
            clock: self.clock.clone(),
            idle: self.idle,
            service,
            session: Arc::new(tokio::sync::Mutex::new(session)),
        }))
    }
}

struct BrainSession {
    keys: Arc<dyn Keys>,
    clock: Arc<dyn Clock>,
    idle: Duration,
    service: atlas_brain::Provider,
    /// The router starts one attempt after another, each needing the conversation; never two at once.
    session: Arc<tokio::sync::Mutex<Session>>,
}

/// Busy, offline or over a limit: worth trying again later (the same codes as both apps).
fn worth_retrying(f: &CallFailure) -> bool {
    f.offline || matches!(f.code, 429 | 500 | 502 | 503 | 504)
}

impl ModelSession for BrainSession {
    fn call(&mut self, system: String, status: StatusFn) -> BoxFuture<'_, Result<Turn, ModelError>> {
        Box::pin(async move {
            let key = self.session.lock().await.current_key().to_owned();
            let system: Arc<str> = system.into();
            let zone = jiff::tz::TimeZone::system().iana_name().map(str::to_owned);
            let r = route(
                &mut Shared(self.keys.clone()),
                &self.service,
                key,
                |_| {},
                |s: Option<&str>| status(s.map(str::to_owned)),
                tokio::time::sleep,
                |key: &str| {
                    let (session, system, zone) = (self.session.clone(), system.clone(), zone.clone());
                    let (key, now, idle) = (key.to_owned(), self.clock.now(), self.idle);
                    async move {
                        let mut s = session.lock().await;
                        s.set_key(key);
                        s.call(&system, idle, now, zone.as_deref()).await
                    }
                },
            )
            .await;
            match r {
                Ok(t) => Ok(Turn {
                    text: t.text,
                    calls: t.calls.into_iter().map(|c| ToolCall { name: c.name, args: c.args, id: c.id }).collect(),
                    usage: None,
                }),
                Err(RouterError::SwitchService { to, why }) => {
                    Err(ModelError::Switch { to: Provider { id: to.id, name: to.name }, message: why })
                }
                Err(RouterError::Failed(f)) if worth_retrying(&f) => Err(ModelError::Retryable(f.message)),
                Err(RouterError::Failed(f)) => Err(ModelError::Fatal(f.message)),
            }
        })
    }

    fn results(&mut self, results: Vec<ToolResult>) {
        let list: Vec<(atlas_brain::ToolCall, String)> = results
            .into_iter()
            .map(|r| (atlas_brain::ToolCall { name: r.call.name, args: r.call.args, id: r.call.id }, r.out))
            .collect();
        // no call is out between turns, so the conversation is always free here
        if let Ok(mut s) = self.session.try_lock() {
            s.push_results(&list);
        } else {
            tracing::error!("bots: tool results arrived while a call was out");
        }
    }
}
