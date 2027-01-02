//! # Tool registry (tools as data)
//!
//! One registry of tool definitions, convertible into Gemini, OpenAI, and Anthropic wire formats.
//! Each tool is marked [`ToolAccess::Read`] or [`ToolAccess::Write`] (marking only; enforcing permission tiers belongs
//! to later M2 capability work, per `docs/process/REWRITE-SWARM.md` section p3).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Whether a tool only reads state or can change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolAccess {
    /// Observes information without changing user state or sending external actions.
    Read,
    /// Creates, modifies, deletes, navigates, or sends an external action.
    Write,
}

/// One tool definition in provider-neutral form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDef {
    /// Function name called by the model.
    pub name: String,
    /// Description shown to the model.
    pub description: String,
    /// JSON Schema object for parameters, or `None` for zero-argument tools (Gemini refuses empty `properties`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
    /// Whether this tool only reads or can write.
    pub access: ToolAccess,
}

impl ToolDef {
    /// Declares a tool with parameters.
    pub fn new(name: impl Into<String>, description: impl Into<String>, access: ToolAccess, parameters: Value) -> Self {
        Self { name: name.into(), description: description.into(), parameters: Some(parameters), access }
    }

    /// Declares a zero-argument tool.
    pub fn no_params(name: impl Into<String>, description: impl Into<String>, access: ToolAccess) -> Self {
        Self { name: name.into(), description: description.into(), parameters: None, access }
    }

    fn schema_or_empty_object(&self) -> Value {
        self.parameters
            .clone()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({ "type": "object", "properties": {} }))
    }

    /// Converts this definition into a Gemini `functionDeclarations` entry.
    pub fn to_gemini(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("name".into(), Value::String(self.name.clone()));
        obj.insert("description".into(), Value::String(self.description.clone()));
        if let Some(params) = &self.parameters {
            obj.insert("parameters".into(), params.clone());
        }
        Value::Object(obj)
    }

    /// Converts this definition into an OpenAI Chat Completions `tools` entry.
    pub fn to_openai(&self) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.schema_or_empty_object(),
            }
        })
    }

    /// Converts this definition into an Anthropic Messages `tools` entry.
    pub fn to_anthropic(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "input_schema": self.schema_or_empty_object(),
        })
    }
}

/// Ordered collection of tool definitions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolRegistry {
    tools: Vec<ToolDef>,
}

impl ToolRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self { tools: Vec::new() }
    }

    /// Builds a registry from a list of tool definitions.
    pub fn from_defs(tools: Vec<ToolDef>) -> Self {
        Self { tools }
    }

    /// Adds or replaces a tool definition by name.
    pub fn register(&mut self, def: ToolDef) {
        if let Some(existing) = self.tools.iter_mut().find(|t| t.name == def.name) {
            *existing = def;
        } else {
            self.tools.push(def);
        }
    }

    /// Looks up a tool by name.
    pub fn get(&self, name: &str) -> Option<&ToolDef> {
        self.tools.iter().find(|t| t.name == name)
    }

    /// All registered tools in declaration order.
    pub fn all(&self) -> &[ToolDef] {
        &self.tools
    }

    /// Returns only read-only tools.
    pub fn read_only(&self) -> Vec<&ToolDef> {
        self.tools.iter().filter(|t| t.access == ToolAccess::Read).collect()
    }

    /// Renders declarations for Gemini.
    pub fn to_gemini_array(&self) -> Value {
        Value::Array(self.tools.iter().map(ToolDef::to_gemini).collect())
    }

    /// Renders declarations for OpenAI-compatible services.
    pub fn to_openai_array(&self) -> Value {
        Value::Array(self.tools.iter().map(ToolDef::to_openai).collect())
    }

    /// Renders declarations for Anthropic.
    pub fn to_anthropic_array(&self) -> Value {
        Value::Array(self.tools.iter().map(ToolDef::to_anthropic).collect())
    }

    /// Parses a Gemini-style JSON array of tool declarations into a [`ToolRegistry`], marking each tool
    /// [`ToolAccess::Read`] or [`ToolAccess::Write`] via [`classify_access`].
    /// Preserves declaration order and duplicate names (`P3-R12` H12).
    pub fn from_gemini_declarations(decls: &Value) -> Result<Self, String> {
        let Some(arr) = decls.as_array() else {
            return Err("tool declarations must be a JSON array".to_owned());
        };
        let mut reg = Self::new();
        for item in arr {
            let Some(name) = item.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                return Err("tool declaration missing non-empty name".to_owned());
            };
            let description = item.get("description").and_then(Value::as_str).unwrap_or("").to_owned();
            let parameters = item.get("parameters").filter(|v| !v.is_null()).cloned();
            let access = classify_access(name);
            reg.tools.push(ToolDef { name: name.to_owned(), description, parameters, access });
        }
        Ok(reg)
    }
}

/// Classifies a tool name as [`ToolAccess::Read`] or [`ToolAccess::Write`].
/// Delegates to `atlas_rules::bots::capability_of` (plus the read-only `SelfAware` phone tools). Core bot tools
/// (`"core"`) are treated as [`ToolAccess::Write`] because `"core"` means "always allowed for bots", not
/// "read-only" (`Bots.kt:829` excludes `"core"` from `readOnly`), and unknown tools fail closed to
/// [`ToolAccess::Write`] (`P3-R12`).
pub fn classify_access(name: &str) -> ToolAccess {
    if matches!(name, "about_atlas" | "self_status" | "whats_around" | "check_updates") {
        return ToolAccess::Read;
    }
    match atlas_rules::bots::capability_of(name) {
        ("core", _) | (_, true) => ToolAccess::Write,
        (_, false) => ToolAccess::Read,
    }
}

/// Returns the core phone tool registry with [`ToolAccess::Read`] / [`ToolAccess::Write`] markings (matching
/// `Tools.kt`). Enforcing permission tiers belongs to later M2 capability work.
pub fn default_phone_tools() -> ToolRegistry {
    let mut reg = ToolRegistry::new();
    let entries: &[(&str, &str, Option<Value>)] = &[
        (
            "set_reminder",
            "Log a reminder.",
            Some(json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "Short title" },
                    "alert": { "type": "string", "enum": ["alarm", "notification"], "description": "Alert kind" },
                    "when": { "type": "string", "description": "When, as said or 'YYYY-MM-DD HH:MM'" },
                    "duration_min": { "type": "integer", "description": "How long it takes, in minutes" },
                    "repeat": { "type": "string", "enum": ["none", "daily", "weekdays", "weekly"], "description": "How it repeats" },
                    "notes": { "type": "string", "description": "Optional details" }
                },
                "required": ["title"]
            })),
        ),
        (
            "update_reminder",
            "Change a logged reminder.",
            Some(json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Reminder id" },
                    "action": { "type": "string", "enum": ["done", "cancel", "delete", "move", "rename", "make_alarm", "make_notification"], "description": "What to do" },
                    "when": { "type": "string", "description": "New time for move" },
                    "title": { "type": "string", "description": "New title for rename" }
                },
                "required": ["id", "action"]
            })),
        ),
        (
            "remember",
            "Save a lasting fact or preference.",
            Some(json!({
                "type": "object",
                "properties": { "text": { "type": "string", "description": "The fact, in a short sentence" } },
                "required": ["text"]
            })),
        ),
        (
            "read_log",
            "Look things up in the user's Log.",
            Some(json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Words to search for" },
                    "limit": { "type": "integer", "description": "How many entries at most" }
                }
            })),
        ),
        (
            "forget",
            "Delete a saved memory.",
            Some(json!({
                "type": "object",
                "properties": { "id": { "type": "string", "description": "The memory's id" } },
                "required": ["id"]
            })),
        ),
        (
            "open_app",
            "Open an installed app by name.",
            Some(json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The app's name" },
                    "use_screen": { "type": "boolean", "description": "Bots only: allow screen use" }
                },
                "required": ["name"]
            })),
        ),
        (
            "open_link",
            "Open a web link or app link.",
            Some(json!({
                "type": "object",
                "properties": { "url": { "type": "string", "description": "The link" } },
                "required": ["url"]
            })),
        ),
        ("read_screen", "Read what's on the phone's screen now.", None),
        (
            "tap",
            "Tap a numbered element from the most recent screen.",
            Some(json!({
                "type": "object",
                "properties": { "element": { "type": "integer", "description": "Element number" } },
                "required": ["element"]
            })),
        ),
        (
            "long_press",
            "Press and hold a numbered element.",
            Some(json!({
                "type": "object",
                "properties": { "element": { "type": "integer", "description": "Element number" } },
                "required": ["element"]
            })),
        ),
        (
            "type_text",
            "Type text into a text field.",
            Some(json!({
                "type": "object",
                "properties": {
                    "element": { "type": "integer", "description": "Field element number" },
                    "text": { "type": "string", "description": "What to type" },
                    "press_enter": { "type": "boolean", "description": "Press enter afterwards" }
                },
                "required": ["text"]
            })),
        ),
        (
            "scroll",
            "Scroll the screen or a list.",
            Some(json!({
                "type": "object",
                "properties": {
                    "direction": { "type": "string", "enum": ["down", "up", "left", "right"], "description": "Direction" },
                    "element": { "type": "integer", "description": "Scrollable element number" }
                },
                "required": ["direction"]
            })),
        ),
        (
            "press_key",
            "Press a phone key.",
            Some(json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string", "enum": ["back", "home", "recents", "notifications", "enter"], "description": "The key" }
                },
                "required": ["key"]
            })),
        ),
        (
            "web_search",
            "Search the internet directly.",
            Some(json!({
                "type": "object",
                "properties": { "query": { "type": "string", "description": "What to search for" } },
                "required": ["query"]
            })),
        ),
        (
            "read_page",
            "Read a web page directly and get its text.",
            Some(json!({
                "type": "object",
                "properties": { "url": { "type": "string", "description": "The page's address" } },
                "required": ["url"]
            })),
        ),
        (
            "change_setting",
            "See, change or put back Atlas's own settings.",
            Some(json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "change", "undo"], "description": "What to do" },
                    "setting": { "type": "string", "description": "Which setting" },
                    "value": { "type": "string", "description": "The new value" }
                },
                "required": ["action"]
            })),
        ),
        (
            "start_focus",
            "Start a focus session.",
            Some(json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "What they're doing" },
                    "minutes": { "type": "integer", "description": "Planned length in minutes" },
                    "id": { "type": "string", "description": "Optional reminder id" }
                },
                "required": ["title"]
            })),
        ),
        (
            "on_laptop",
            "Do something on the user's laptop.",
            Some(json!({
                "type": "object",
                "properties": { "task": { "type": "string", "description": "What to do on the laptop" } },
                "required": ["task"]
            })),
        ),
        (
            "deploy_bot",
            "Send Atlas Bot to get a bigger job done in the background.",
            Some(json!({
                "type": "object",
                "properties": {
                    "goal": { "type": "string", "description": "The job in one clear sentence" },
                    "details": { "type": "string", "description": "Details for the bot" },
                    "voice_memo": { "type": "boolean", "description": "Also send a voice memo" },
                    "specialist": { "type": "string", "description": "Optional specialist bot name" }
                },
                "required": ["goal"]
            })),
        ),
        (
            "save_skill",
            "Save a reusable skill.",
            Some(json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Short name" },
                    "when": { "type": "string", "description": "When to use it" },
                    "steps": { "type": "string", "description": "Steps, one per line" },
                    "inputs": { "type": "string", "description": "Optional inputs" },
                    "checks": { "type": "string", "description": "Optional checks" },
                    "output": { "type": "string", "description": "Optional output format" },
                    "permissions": { "type": "string", "description": "Optional permissions" }
                },
                "required": ["name", "when", "steps"]
            })),
        ),
        (
            "set_routine",
            "Set up a scheduled routine.",
            Some(json!({
                "type": "object",
                "properties": {
                    "goal": { "type": "string", "description": "What the bot should do" },
                    "schedule": { "type": "string", "description": "When, in plain words" },
                    "name": { "type": "string", "description": "Optional short name" },
                    "specialist": { "type": "string", "description": "Optional specialist bot name" }
                },
                "required": ["goal", "schedule"]
            })),
        ),
        (
            "wait",
            "Wait for something to load.",
            Some(json!({
                "type": "object",
                "properties": { "seconds": { "type": "integer", "description": "1 to 15" } },
                "required": ["seconds"]
            })),
        ),
    ];
    for &(name, description, ref parameters) in entries {
        reg.register(ToolDef {
            name: name.to_owned(),
            description: description.to_owned(),
            parameters: parameters.clone(),
            access: classify_access(name),
        });
    }
    reg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_to_all_three_dialects() {
        let mut reg = ToolRegistry::new();
        reg.register(ToolDef::no_params("read_screen", "Read the screen.", ToolAccess::Read));
        reg.register(ToolDef::new(
            "tap",
            "Tap an element.",
            ToolAccess::Write,
            json!({"type": "object", "properties": {"element": {"type": "integer"}}, "required": ["element"]}),
        ));

        assert_eq!(reg.read_only().len(), 1);
        let gem = reg.to_gemini_array();
        assert!(gem[0].get("parameters").is_none());
        assert_eq!(gem[1]["parameters"]["required"][0], "element");

        let oai = reg.to_openai_array();
        assert_eq!(oai[0]["type"], "function");
        assert_eq!(oai[0]["function"]["parameters"]["type"], "object");

        let ant = reg.to_anthropic_array();
        assert_eq!(ant[0]["input_schema"]["type"], "object");
        assert_eq!(ant[1]["name"], "tap");
    }

    #[test]
    fn classify_access_defaults_fail_closed_to_write() {
        for read_tool in [
            "about_atlas",
            "self_status",
            "whats_around",
            "check_updates",
            "read_log",
            "read_screen",
            "web_search",
            "calendar_events",
            "find_contact",
            "get_location",
            "email_read",
            "trade_quote",
        ] {
            assert_eq!(classify_access(read_tool), ToolAccess::Read, "{read_tool} should be Read");
        }
        for core_tool in atlas_rules::bots::CORE {
            assert_eq!(classify_access(core_tool), ToolAccess::Write, "core tool {core_tool} should be Write");
        }
        for write_tool in ["tap", "deploy_bot", "mcp__demo__ping", "unknown_future_tool"] {
            assert_eq!(classify_access(write_tool), ToolAccess::Write, "{write_tool} should be Write");
        }
    }

    #[test]
    fn parses_gemini_declarations_and_default_phone_tools() {
        let reg = default_phone_tools();
        assert!(reg.all().len() >= 22);
        assert_eq!(reg.get("read_screen").unwrap().parameters, None);
        assert_eq!(reg.get("read_log").unwrap().access, ToolAccess::Read);
        assert_eq!(reg.get("set_reminder").unwrap().access, ToolAccess::Write);

        let gem = reg.to_gemini_array();
        let reparsed = ToolRegistry::from_gemini_declarations(&gem).unwrap();
        assert_eq!(reparsed.all().len(), reg.all().len());
        assert_eq!(reparsed.get("read_screen").unwrap().access, ToolAccess::Read);
        assert!(ToolRegistry::from_gemini_declarations(&json!({})).is_err());
    }
}
