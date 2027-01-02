//! How to research with a tree: three methods an assistant follows to check a person, read a record and find the next one (`docs/specs/assistant-ia-methode.md`).
//!
//! The same text goes through two doors: the skills of the protocol (`io.modelcontextprotocol/skills`, for the versions since 2026-07-28) and a tool, for the assistants that do not read them. No tree is read here.
//!
//! The rules of proof, the careful reading of handwriting and the ways round a dead end come from the ideas of the skill genealogy-research of Stas Kulesh (MIT licence, see `NOTICE`), written anew for Saga's tools.

use std::fmt;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::tools::{failure, success};

/// The tool that gives a method.
pub(super) const TOOL: &str = "research_method";
/// The name of the extension of the protocol.
pub(super) const EXTENSION: &str = "io.modelcontextprotocol/skills";
const MIME: &str = "text/markdown";

/// A method: its name, and its text with the rules they share.
struct Method {
    name: &'static str,
    text: &'static str,
}

macro_rules! method {
    ($name:literal) => {
        Method {
            name: $name,
            text: concat!(
                include_str!(concat!("method/", $name, ".md")),
                include_str!("method/rules.md")
            ),
        }
    };
}

const METHODS: [Method; 3] = [
    method!("check-person"),
    method!("read-record"),
    method!("find-next-record"),
];

impl Method {
    fn uri(&self) -> String {
        format!("skill://{}/SKILL.md", self.name)
    }

    /// The line `description:` at the head of the text.
    fn description(&self) -> &'static str {
        self.text
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .expect("the head of a method has its description")
    }

    /// What the protocol says of a skill: its head, and the size and sum of the text served.
    fn skill(&self) -> Value {
        let sum: String = Sha256::digest(self.text.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        json!({
            "uri": self.uri(),
            "frontmatter": {"name": self.name, "description": self.description()},
            "resources": [{
                "uri": self.uri(),
                "digest": format!("sha256:{sum}"),
                "size": self.text.len(),
            }],
        })
    }
}

fn at(params: &Value) -> Option<&'static Method> {
    let uri = params["uri"].as_str()?;
    METHODS.iter().find(|method| method.uri() == uri)
}

/// No method is at the address asked for.
#[derive(Debug)]
pub(super) struct UnknownAddress(Value);

impl fmt::Display for UnknownAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Nothing at this address: {}", self.0)
    }
}

impl std::error::Error for UnknownAddress {}

/// What a request for the skills gets: `None` when `name` is not such a request.
pub(super) fn answer(name: &str, params: &Value) -> Option<Result<Value, UnknownAddress>> {
    let found = |make: fn(&Method) -> Value| {
        at(params)
            .map(make)
            .ok_or_else(|| UnknownAddress(params["uri"].clone()))
    };
    let mut result = match name {
        "skills/list" => Ok(json!({"skills": METHODS.each_ref().map(Method::skill)})),
        "skills/get" => found(|method| json!({"skill": method.skill()})),
        "resources/list" => Ok(json!({"resources": METHODS.each_ref().map(|method| json!({
            "uri": method.uri(),
            "name": method.name,
            "description": method.description(),
            "mimeType": MIME,
            "size": method.text.len(),
        }))})),
        "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
        "resources/read" => found(
            |method| json!({"contents": [{"uri": method.uri(), "mimeType": MIME, "text": method.text}]}),
        ),
        _ => return None,
    };
    if let Ok(result) = &mut result {
        result["ttlMs"] = json!(0);
        result["cacheScope"] = json!("private");
    }
    Some(result)
}

/// The tool, for `tools/list`.
pub(super) fn tool() -> Value {
    let title = "Research method";
    let names = METHODS.each_ref().map(|method| method.name);
    json!({
        "name": TOOL,
        "title": title,
        "description": "How to check a person (check-person), read a record (read-record) or choose the next record to look for (find-next-record) in this tree, with the grades of proof to give. Read it before such a work, unless you have loaded the skill of this server with the same name: the text is the same.",
        "inputSchema": {"type": "object", "properties": {"method": {"type": "string", "enum": names}}, "required": ["method"]},
        "annotations": {"title": title, "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
    })
}

/// The result of the tool.
pub(super) fn call(arguments: &Value) -> Value {
    let asked = arguments["method"].as_str();
    match METHODS.iter().find(|method| Some(method.name) == asked) {
        Some(method) => success(&json!({"method": method.text}), None),
        None => failure(&format!(
            "“method” is one of: {}.",
            METHODS.each_ref().map(|method| method.name).join(", ")
        )),
    }
}
