//! `saga mcp`: how to research with a tree, given to the assistant as skills and by the tool `research_method` (`docs/specs/assistant-ia-methode.md`).

use std::io::BufReader;
use std::path::Path;

use saga_cli::mcp::{Shown, serve};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const METHODS: [&str; 3] = ["check-person", "read-record", "find-next-record"];

/// The answers to requests; the tree is not there, for nothing here needs one.
fn talk(write: bool, requests: &[Value]) -> Vec<Value> {
    let input: String = requests.iter().map(|m| format!("{m}\n")).collect();
    let mut out = Vec::new();
    serve(
        Path::new("no such tree.saga"),
        Shown::default(),
        write,
        &mut BufReader::new(input.as_bytes()),
        &mut out,
    )
    .expect("streams");
    String::from_utf8(out)
        .expect("utf-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("one message per line"))
        .collect()
}

/// The answer to a request of the version of 2026-07-28.
fn modern(method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28"});
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    talk(false, &[request]).remove(0)
}

fn older(method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    talk(false, &[request]).remove(0)
}

/// The result of `research_method`.
fn told(method: &str) -> Value {
    older(
        "tools/call",
        json!({"name": "research_method", "arguments": {"method": method}}),
    )["result"]
        .clone()
}

/// The text `research_method` gives.
fn text(method: &str) -> String {
    let result = told(method);
    assert_eq!(result["isError"], json!(false), "{result}");
    let said: Value =
        serde_json::from_str(result["content"][0]["text"].as_str().expect("text")).expect("json");
    said["method"].as_str().expect("the method").to_owned()
}

/// Whatever the version of the protocol and the rights, the rules come first and nothing is cut.
#[test]
fn the_instructions_hold_the_rules_of_proof() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}});
    let discover = json!({"jsonrpc": "2.0", "id": 2, "method": "server/discover", "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}});
    for write in [false, true] {
        let answers = talk(write, &[hello.clone(), discover.clone()]);
        let told = answers[0]["result"]["instructions"].as_str().unwrap();
        assert_eq!(answers[1]["result"]["instructions"], json!(told));
        for rule in [
            "proven (",
            "and nothing against it",
            "probable (",
            "to verify (",
            "contradicted (",
            "are one source",
            "Never link or merge people on a name",
            "each is proven apart",
            "Ask before sending names to a web site",
        ] {
            assert!(told.contains(rule), "{rule}: {told}");
        }
        let length = told.chars().count();
        assert!(length <= 2048, "{length} characters");
        let first: String = told.chars().take(512).collect();
        assert!(first.contains("research_method"), "{first}");
        let agreement = if write {
            "save_changes with what they accept"
        } else {
            "Nothing can be changed"
        };
        assert!(first.contains(agreement), "{first}");
    }
}

/// The skills are announced, listed and read, with the size and the sum of what is read.
#[test]
fn the_methods_are_skills() {
    let server = modern("server/discover", json!({}));
    let can = &server["result"]["capabilities"];
    assert_eq!(
        can["extensions"]["io.modelcontextprotocol/skills"],
        json!({})
    );
    assert_eq!(can["resources"], json!({}));
    let list = modern("skills/list", json!({}))["result"].clone();
    assert_eq!(list["resultType"], json!("complete"));
    assert_eq!(list["cacheScope"], json!("private"));
    assert_eq!(list["ttlMs"], json!(0));
    let skills = list["skills"].as_array().unwrap();
    let names: Vec<&Value> = skills.iter().map(|s| &s["frontmatter"]["name"]).collect();
    assert_eq!(names, METHODS);
    let resources = modern("resources/list", json!({}))["result"]["resources"].clone();
    for (at, skill) in skills.iter().enumerate() {
        let name = METHODS[at];
        assert_eq!(skill["uri"], json!(format!("skill://{name}/SKILL.md")));
        assert_eq!(resources[at]["uri"], skill["uri"]);
        let one = modern("skills/get", json!({"uri": skill["uri"]}));
        assert_eq!(&one["result"]["skill"], skill);

        let read = modern("resources/read", json!({"uri": skill["uri"]}))["result"].clone();
        assert_eq!(read["contents"].as_array().unwrap().len(), 1);
        assert_eq!(read["contents"][0]["uri"], skill["uri"]);
        let body = read["contents"][0]["text"].as_str().unwrap();
        let description = skill["frontmatter"]["description"].as_str().unwrap();
        let head = format!("---\nname: {name}\ndescription: {description}\n---\n");
        assert!(body.starts_with(&head), "{body}");
        // A colon and a space would make another field of YAML.
        assert!(!description.contains(": "), "{description}");
        assert!(description.chars().count() <= 1024);
        let sum: String = Sha256::digest(body.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            skill["resources"],
            json!([{"uri": skill["uri"], "digest": format!("sha256:{sum}"), "size": body.len()}])
        );
        assert_eq!(text(name), body, "the tool gives the same text");
    }
}

#[test]
fn an_unknown_address_is_refused() {
    for request in ["skills/get", "resources/read"] {
        for params in [json!({"uri": "skill://delete-all/SKILL.md"}), json!({})] {
            let answer = modern(request, params);
            assert_eq!(answer["error"]["code"], json!(-32602), "{answer}");
        }
    }
}

/// The versions with a handshake know no skills: they get what they got, and the tool.
#[test]
fn an_older_protocol_has_the_tool_only() {
    let hello = older("initialize", json!({"protocolVersion": "2025-11-25"}));
    assert_eq!(hello["result"]["capabilities"], json!({"tools": {}}));
    for request in ["skills/list", "resources/list", "resources/read"] {
        assert_eq!(
            older(request, json!({}))["error"]["code"],
            json!(-32601),
            "{request}"
        );
    }
}

#[test]
fn an_unknown_method_is_refused_with_the_list() {
    for asked in ["merge-everyone", ""] {
        let result = told(asked);
        assert_eq!(result["isError"], json!(true));
        let why = result["content"][0]["text"].as_str().unwrap();
        assert!(METHODS.iter().all(|name| why.contains(name)), "{why}");
    }
}

/// A method names only tools that Saga has, and holds the four grades and the rules they share.
#[test]
fn the_methods_name_tools_that_exist() {
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let tools = talk(true, &[list])[0]["result"]["tools"].clone();
    let tools: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    for method in METHODS {
        let text = text(method);
        // Between backquotes: the tools, and one list of `list_todo` with its argument.
        let named: Vec<&str> = text
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|word| !["list", "line_ends", "notes"].contains(word))
            .collect();
        assert!(named.len() > 5, "{method}: {named:?}");
        for name in named {
            assert!(tools.contains(&name), "{method}: {name}");
        }
        for grade in ["Proven", "Probable", "To verify", "Contradicted"] {
            assert!(text.contains(&format!("**{grade}**")), "{method}: {grade}");
        }
        for rule in [
            "the tree says otherwise than the event's own record",
            "to a web site, ask the user",
            "may be incomplete",
        ] {
            assert!(text.contains(rule), "{method}: {rule}");
        }
    }
}
