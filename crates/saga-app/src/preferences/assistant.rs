//! How to connect an AI assistant to the open tree: what the page "AI assistant" of the Preferences says and gives to copy (`docs/specs/assistant-ia.md`). A Saga addition.
//!
//! Saga changes nothing in the other programs: the user pastes the text there, and the program then starts `saga mcp` itself (`saga_cli::mcp`).

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::i18n::tr;
use crate::start::updates::model::french;

/// The assistants the page explains.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Assistant {
    #[default]
    ClaudeCode,
    ClaudeApp,
    Antigravity,
    Codex,
    LmStudio,
}

/// How a terminal reads a path with spaces or quotation marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Posix,
    PowerShell,
}

impl Shell {
    /// The terminal the page names on this computer.
    pub fn here() -> Self {
        if cfg!(windows) {
            Shell::PowerShell
        } else {
            Shell::Posix
        }
    }

    fn quoted(self, text: &str) -> String {
        let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
        if !text.is_empty() && text.chars().all(plain) {
            return text.to_owned();
        }
        let inside = match self {
            Shell::Posix => text.replace('\'', r"'\''"),
            // PowerShell takes the curly quotation marks for straight ones.
            Shell::PowerShell => text
                .chars()
                .flat_map(|c| {
                    let twice = matches!(c, '\'' | '‘' | '’' | '‚' | '‛');
                    std::iter::repeat_n(c, if twice { 2 } else { 1 })
                })
                .collect(),
        };
        format!("'{inside}'")
    }
}

/// What an assistant starts: Saga's command line on a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub program: PathBuf,
    pub tree: PathBuf,
    /// Whether the assistant may propose changes.
    pub write: bool,
}

impl Server {
    fn arguments(&self) -> Vec<String> {
        let mut arguments = vec!["mcp".to_owned()];
        if self.write {
            arguments.push("--write".to_owned());
        }
        arguments.push(self.tree.display().to_string());
        arguments
    }

    /// The line to type in a terminal, after `add`, the command that adds a server to an assistant.
    fn line(&self, add: &str, shell: Shell) -> String {
        let end = match shell {
            Shell::Posix => "--",
            // npm installs the assistants as scripts, to which PowerShell does not pass a bare `--`.
            Shell::PowerShell => "'--'",
        };
        let program = shell.quoted(&self.program.display().to_string());
        let mut line = format!("{add} {end} {program}");
        for argument in self.arguments() {
            line.push(' ');
            line.push_str(&shell.quoted(&argument));
        }
        line
    }

    /// The text of the settings file of an assistant.
    fn settings(&self) -> String {
        let server = json!({
            "command": self.program.display().to_string(),
            "args": self.arguments(),
        });
        format!("{:#}", json!({"mcpServers": {"saga": server}}))
    }
}

/// Why the page has nothing to copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// No tree is open.
    Tree,
    /// The open tree is that of another computer, which shares it.
    HostTree,
    /// Saga's command line is not beside the application.
    CommandLine,
}

impl Missing {
    pub fn text(self) -> String {
        tr(match self {
            Missing::Tree => {
                "First open the tree to show to the assistant: Saga then prepares the text to copy, with its location."
            }
            Missing::HostTree => "This tree is on another computer: connect the assistant there.",
            Missing::CommandLine => {
                "Saga does not find its command line, which the assistant needs. Install Saga again, on a Mac in the folder Applications, then come back here."
            }
        })
    }
}

/// A step of the page. In its text, what is between two `**` is bold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    pub copy: Option<String>,
    pub hint: Option<String>,
}

impl Step {
    fn new(text: &str) -> Self {
        Step {
            text: tr(text),
            ..Step::default()
        }
    }
}

impl Assistant {
    pub const ALL: [Assistant; 5] = [
        Assistant::ClaudeCode,
        Assistant::ClaudeApp,
        Assistant::Antigravity,
        Assistant::Codex,
        Assistant::LmStudio,
    ];

    pub fn name(self) -> String {
        match self {
            Assistant::ClaudeCode => "Claude Code".to_owned(),
            Assistant::ClaudeApp => tr("Claude app"),
            Assistant::Antigravity => "Antigravity".to_owned(),
            Assistant::Codex => "OpenAI (Codex)".to_owned(),
            Assistant::LmStudio => "LM Studio".to_owned(),
        }
    }

    /// Where what the assistant reads goes.
    pub fn sent(self) -> String {
        let company = match self {
            Assistant::ClaudeCode | Assistant::ClaudeApp => "Anthropic",
            Assistant::Antigravity => "Google",
            Assistant::Codex => "OpenAI",
            Assistant::LmStudio => {
                return tr(
                    "The model works on this computer: what it reads of your tree is sent to no company.",
                );
            }
        };
        tr("What the assistant reads to answer you, images included, is sent to %s.")
            .replace("%s", company)
    }

    /// What the user copies to connect the assistant.
    pub fn to_copy(self, server: &Server, shell: Shell) -> String {
        match self {
            Assistant::ClaudeCode => server.line("claude mcp add --scope user saga", shell),
            Assistant::Codex => server.line("codex mcp add saga", shell),
            Assistant::ClaudeApp | Assistant::Antigravity | Assistant::LmStudio => {
                server.settings()
            }
        }
    }

    /// The command that disconnects the assistant: Claude Code keeps the old server when it is added again.
    fn remove(self) -> Option<&'static str> {
        match self {
            Assistant::ClaudeCode => Some("claude mcp remove --scope user saga"),
            Assistant::Codex => Some("codex mcp remove saga"),
            Assistant::ClaudeApp | Assistant::Antigravity | Assistant::LmStudio => None,
        }
    }

    /// What to do, once.
    pub fn steps(self, server: &Server, shell: Shell) -> Vec<Step> {
        let copy = Some(self.to_copy(server, shell));
        let line = Step {
            copy: copy.clone(),
            hint: self.remove().map(|remove| {
                tr("Already connected? To change the tree or what it may do, first type **%s**.")
                    .replace("%s", remove)
            }),
            ..Step::new(match shell {
                Shell::Posix => "Open the Terminal, paste this line and press Enter.",
                Shell::PowerShell => "Open PowerShell, paste this line and press Enter.",
            })
        };
        let file = Step {
            copy,
            hint: Some(tr(
                "Does the file already hold other tools? Add only the part **\"saga\"** beside them, in **\"mcpServers\"**, in place of the one that may be there.",
            )),
            ..Step::new("Open it, paste this text and save.")
        };
        match self {
            Assistant::ClaudeCode => vec![
                line,
                Step::new("Type **claude**, then **/mcp**: **saga** must be in the list."),
            ],
            Assistant::ClaudeApp => vec![
                Step::new(
                    "In the Claude app: **Settings › Developer › Edit Config**. The file to change appears.",
                ),
                file,
                Step::new("Quit Claude completely, then open it again."),
            ],
            Assistant::Antigravity => vec![
                Step::new(
                    "In Antigravity, under **MCP Servers**, click **Copy Config File Path**: it is the file **~/.gemini/config/mcp_config.json**.",
                ),
                file,
            ],
            Assistant::Codex => vec![
                line,
                Step::new("Type **codex**, then **/mcp**: **saga** must be in the list."),
            ],
            Assistant::LmStudio => vec![
                Step::new(
                    "In LM Studio, open the tab **Program**, then **Install › Edit mcp.json**.",
                ),
                Step {
                    text: tr("Paste this text and save."),
                    ..file
                },
                Step::new("Choose a model that can use tools, and read images for your records."),
            ],
        }
    }

    /// What one must have, under the steps.
    pub fn needs(self) -> Option<String> {
        Some(tr(match self {
            Assistant::ClaudeCode => {
                "Claude Code must be installed, with an Anthropic account that gives access to it: the guide explains how. The same line serves the Code tab of the Claude app."
            }
            Assistant::Codex => {
                "Codex must be installed, with an OpenAI account. The ChatGPT app for computers shares this setting; ChatGPT in a browser or on a phone cannot open your tree."
            }
            Assistant::LmStudio => {
                "This takes a powerful computer. A small model is wrong more often."
            }
            Assistant::ClaudeApp | Assistant::Antigravity => return None,
        }))
    }
}

/// What is chosen on the page; kept as long as the window is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub assistant: Assistant,
    pub write: bool,
    /// The last text copied: its button says so.
    pub copied: Option<String>,
}

impl Default for Choice {
    fn default() -> Self {
        Choice {
            assistant: Assistant::default(),
            write: true,
            copied: None,
        }
    }
}

/// Saga's command line, which the packages put beside the application `exe`. `None` when it is not there, or when macOS runs the application from a temporary place, which the next start changes.
pub fn program_beside(exe: &Path) -> Option<PathBuf> {
    if exe
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation")
    {
        return None;
    }
    let program = exe.with_file_name(format!("saga{}", std::env::consts::EXE_SUFFIX));
    program.is_file().then_some(program)
}

/// The page of the guide, in the language of the interface.
pub fn guide() -> &'static str {
    if french() {
        "https://github.com/guiyomh/saga-genealogy/blob/main/docs/guide/fr/assistant-ia.md"
    } else {
        "https://github.com/guiyomh/saga-genealogy/blob/main/docs/guide/en/ai-assistant.md"
    }
}
