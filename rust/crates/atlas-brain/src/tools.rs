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
        self.parameters.clone().unwrap_or_else(|| json!({ "type": "object", "properties": {} }))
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
}
