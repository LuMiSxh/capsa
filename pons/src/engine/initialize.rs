// SPDX-License-Identifier: MPL-2.0
//! Handles `initialize`: detects native subagent support and asks for subagent updates.

use super::*;

impl Engine {
    /// Handles the client's `initialize`: notes its capabilities and, when pons folds
    /// subagents, asks the agent for the child updates it can fold.
    pub(super) fn on_initialize(&mut self, msg: Value, raw: &[u8]) -> Vec<Action> {
        self.init_id = msg.get("id").map(Value::to_string);
        self.client_notices = present(msg.pointer("/params/clientCapabilities/session/notices"));
        let mut out = Vec::new();
        let client_subagents = present(msg.pointer("/params/clientCapabilities/subagents"));
        // The Claude adapter speaks the ACP subagents RFD, so the client can
        // render those children itself. OpenCode has its own child-session
        // extension instead; the client advertising the RFD does not make
        // OpenCode send RFD updates, so pons keeps folding them.
        let native_subagents = self.cfg.harness == Harness::Claude && client_subagents;
        let native_opencode = self.cfg.harness == Harness::OpenCode
            && present(
                msg.pointer("/params/clientCapabilities")
                    .and_then(|caps| caps.get("_meta"))
                    .and_then(|meta| meta.get("opencode/child-session-updates")),
            );
        if client_subagents && self.cfg.harness == Harness::OpenCode && !native_opencode {
            out.push(Action::Note(
                "the client advertises subagents, but OpenCode uses its own child sessions: keeping pons' cards".into(),
            ));
        }
        let native = native_subagents || native_opencode;
        if native {
            out.push(Action::Note(if self.cfg.force_features {
                "the client renders subagents natively; --force-features keeps pons' subagent features on".into()
            } else {
                self.aside = true;
                "the client renders subagents natively: stepping aside (folding, background cards, finished entries, roster, notices and the cancel filter are off; --force-features keeps them)".into()
            }));
        }
        let mut msg = msg;
        let on = self.cfg.fold && !self.aside;
        let mut changed = false;
        if on {
            match self.cfg.harness {
                Harness::Claude => {
                    let had = msg
                        .pointer("/params/clientCapabilities/_meta/subagent-transcript")
                        .and_then(Value::as_bool)
                        == Some(true);
                    if had {
                        self.forwards_text = true;
                    }
                    if self.cfg.subagent_text && !native && inject_transcript(&mut msg) {
                        self.forwards_text = true;
                        changed = true;
                        out.push(Action::Note(
                            "asked the adapter to forward subagent text: added clientCapabilities._meta[\"subagent-transcript\"] = true to initialize (--no-subagent-text disables)".into(),
                        ));
                    }
                }
                Harness::OpenCode => {
                    self.forwards_text = self.cfg.subagent_text;
                    if !native && inject_opencode_children(&mut msg) {
                        changed = true;
                        let text = if self.cfg.subagent_text {
                            "child text is folded too"
                        } else {
                            "child text is dropped (--no-subagent-text)"
                        };
                        out.push(Action::Note(format!(
                            "asked OpenCode to forward child session updates: added clientCapabilities._meta[\"opencode/child-session-updates\"] = true to initialize; {text}"
                        )));
                    }
                }
            }
        }
        if changed {
            out.push(Action::ToAgent(msg.to_string().into_bytes()));
        } else {
            out.push(Action::ToAgent(raw.to_vec()));
        }
        if on {
            self.folds.set_text_visible(self.forwards_text);
        }
        out
    }
}
