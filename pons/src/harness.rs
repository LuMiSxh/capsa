// SPDX-License-Identifier: MPL-2.0
//! Which ACP agent pons is proxying: the Claude adapter or OpenCode's ACP server.

use std::path::Path;

/// The agent behind the ACP connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum Harness {
    /// `@agentclientprotocol/claude-agent-acp`.
    Claude,
    /// `opencode acp`.
    OpenCode,
}

impl Harness {
    /// Returns the name used in flags, logs and the README.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
        }
    }

    /// Guesses the harness from an explicit agent command. Anything unknown is
    /// treated as the Claude adapter, which is what pons proxied before OpenCode.
    pub fn infer(program: &Path) -> Self {
        let stem = program
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        if stem.eq_ignore_ascii_case("opencode") {
            return Self::OpenCode;
        }
        Self::Claude
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_opencode_from_its_program_name_only() {
        assert_eq!(
            Harness::infer(Path::new("/opt/homebrew/bin/opencode")),
            Harness::OpenCode
        );
        assert_eq!(Harness::infer(Path::new("opencode.exe")), Harness::OpenCode);
        assert_eq!(
            Harness::infer(Path::new("/bin/claude-agent-acp")),
            Harness::Claude
        );
        assert_eq!(Harness::infer(Path::new("/bin/wrapper")), Harness::Claude);
    }
}
