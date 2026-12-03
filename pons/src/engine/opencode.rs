// SPDX-License-Identifier: MPL-2.0
//! OpenCode's child-session extension: one card per subagent session.
//!
//! OpenCode sends `opencode/session/child_update` when the client advertises
//! `_meta["opencode/child-session-updates"]`. Without the capability it projects
//! child updates into `session/update` with `_meta["opencode/child-session"]`
//! during the turn that started the child. Both shapes fold into the same card.

use super::*;
use crate::fold::ascii_line;

/// Prefix of the synthetic tool call pons gives an OpenCode child session.
const CARD_PREFIX: &str = "pons-subagent-";
/// The `_meta` key OpenCode puts on a projected child update.
const META: &str = "opencode/child-session";

/// The card an OpenCode child session folds into.
#[derive(Debug, Clone)]
pub(super) struct ChildCard {
    /// The root session the card belongs to.
    pub session: String,
    /// The card's tool call id.
    pub card: String,
    /// This child owns the card; nested children fold into an ancestor's.
    pub owns: bool,
    /// The child's work is still running; false after a terminal status.
    pub open: bool,
    /// The child that owns this card, for nested children.
    owner: String,
    /// The owner's terminal status while nested children keep the card open.
    done_status: Option<String>,
}

/// A child session as the extension or a projected update describes it.
#[derive(Debug, Clone)]
pub(super) struct ChildInfo {
    id: String,
    parent: Option<String>,
    depth: u64,
    title: Option<String>,
}

impl Engine {
    /// Handles one `opencode/session/child_update` notification.
    pub(super) fn on_opencode_child(
        &mut self,
        msg: &Value,
        raw: &[u8],
        now: Instant,
    ) -> Vec<Action> {
        let forward = || Action::ToClient {
            line: raw.to_vec(),
            synthesized: false,
        };
        if self.aside || !self.cfg.fold {
            return vec![forward()];
        }
        let Some(root) = msg.pointer("/params/rootSessionId").and_then(Value::as_str) else {
            return vec![Action::Note(
                "malformed OpenCode child update dropped (no rootSessionId); the client did not negotiate the extension".into(),
            )];
        };
        if self.closed.contains(root) || self.replaying.contains_key(root) {
            return Vec::new();
        }
        let Some(info) = extension_child(msg.get("params").unwrap_or(&Value::Null)) else {
            return vec![Action::Note(
                "malformed OpenCode child update dropped (no childSessionId); the client did not negotiate the extension".into(),
            )];
        };
        let session = self.sessions.entry(root.to_owned()).or_default();
        session.last_activity = Some(now);
        let mut out = self.ensure_child_card(root, &info, now);
        let Some(card) = self.opencode_children.get(&info.id).map(|c| c.card.clone()) else {
            return out;
        };
        let params = msg.get("params").unwrap_or(&Value::Null);
        match params.get("type").and_then(Value::as_str) {
            Some("status") => {
                let status = params
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if matches!(status, "completed" | "interrupted" | "failed") {
                    let owns = self.opencode_children.get(&info.id).is_some_and(|c| c.owns);
                    let owner = self
                        .opencode_children
                        .get(&info.id)
                        .map(|c| c.owner.clone())
                        .unwrap_or_else(|| info.id.clone());
                    if let Some(child) = self.opencode_children.get_mut(&info.id) {
                        child.open = false;
                        if child.owns {
                            child.done_status = Some(status.to_owned());
                        }
                    }
                    if owns {
                        if self.open_descendants(&info.id) {
                            out.push(Action::Note(format!(
                                "OpenCode child {} finished ({status}); card {card} stays open for its nested children",
                                info.id
                            )));
                        } else {
                            out.extend(self.finish_child_card(&card, status, now));
                        }
                    } else {
                        out.extend(self.finish_owner_if_done(&owner, status, now));
                    }
                } else if let Some(child) = self.opencode_children.get_mut(&info.id) {
                    child.open = true;
                }
            }
            Some("update") => {
                let Some(update) = params.get("update").filter(|u| u.is_object()) else {
                    return out;
                };
                if !self.cfg.subagent_text && is_child_text(update) {
                    return out;
                }
                let mut update = update.clone();
                strip_child_prefix(&mut update, &info);
                out.extend(
                    self.folds
                        .child_update(root, &card, &update, now)
                        .iter()
                        .map(synthesized),
                );
                if let Some(child) = self.opencode_children.get_mut(&info.id) {
                    child.open = true;
                }
                self.sessions
                    .entry(root.to_owned())
                    .or_default()
                    .in_flight
                    .insert(card);
            }
            _ => {}
        }
        out
    }

    /// Folds a child update that OpenCode projected into `session/update`
    /// because the client did not advertise the child-session capability.
    pub(super) fn on_projected_child(
        &mut self,
        sid: &str,
        info: &ChildInfo,
        msg: &Value,
        forward: Action,
        now: Instant,
    ) -> Vec<Action> {
        if self.aside || !self.cfg.fold {
            return vec![forward];
        }
        let Some(update) = msg.pointer("/params/update") else {
            return vec![forward];
        };
        self.sessions
            .entry(sid.to_owned())
            .or_default()
            .last_activity = Some(now);
        let mut out = self.ensure_child_card(sid, info, now);
        let Some(card) = self.opencode_children.get(&info.id).map(|c| c.card.clone()) else {
            return out;
        };
        if !self.cfg.subagent_text && is_child_text(update) {
            return out;
        }
        let mut update = update.clone();
        strip_child_prefix(&mut update, info);
        out.extend(
            self.folds
                .child_update(sid, &card, &update, now)
                .iter()
                .map(synthesized),
        );
        if let Some(child) = self.opencode_children.get_mut(&info.id) {
            child.open = true;
        }
        self.sessions
            .entry(sid.to_owned())
            .or_default()
            .in_flight
            .insert(card);
        out
    }

    /// Returns the OpenCode child a normal `session/update` belongs to, if any.
    pub(super) fn projected_child(&self, msg: &Value) -> Option<ChildInfo> {
        projected_child(msg)
    }

    /// Makes sure `info` has a card, creating a synthetic one for a top-level
    /// child. Returns the card's initial tool call and the log note.
    fn ensure_child_card(&mut self, root: &str, info: &ChildInfo, now: Instant) -> Vec<Action> {
        if self.opencode_children.contains_key(&info.id) {
            return Vec::new();
        }
        let (session, card, owns, owner) = if info.depth > 1 {
            match info
                .parent
                .as_ref()
                .and_then(|id| self.opencode_children.get(id))
            {
                Some(parent) => (
                    parent.session.clone(),
                    parent.card.clone(),
                    false,
                    parent.owner.clone(),
                ),
                None => (root.to_owned(), card_id(&info.id), true, info.id.clone()),
            }
        } else {
            (root.to_owned(), card_id(&info.id), true, info.id.clone())
        };
        self.opencode_children.insert(
            info.id.clone(),
            ChildCard {
                session: session.clone(),
                card: card.clone(),
                owns,
                open: true,
                owner,
                done_status: None,
            },
        );
        self.sessions
            .entry(session.clone())
            .or_default()
            .in_flight
            .insert(card.clone());
        let mut out = Vec::new();
        if owns {
            let title = info
                .title
                .as_deref()
                .map(ascii_line)
                .filter(|title| !title.is_empty());
            if let Some(update) =
                self.folds
                    .open_background_card(&session, &card, title.as_deref(), now)
            {
                out.push(Action::Note(format!(
                    "background subagent {card} launched, card kept open"
                )));
                out.push(synthesized(&update));
            }
        } else {
            out.push(Action::Note(format!(
                "OpenCode child {} at depth {} folds into card {card}",
                info.id, info.depth
            )));
        }
        out
    }

    /// Tells whether any nested child of `owner` is still open.
    fn open_descendants(&self, owner: &str) -> bool {
        self.opencode_children
            .iter()
            .any(|(id, child)| id != owner && child.owner == owner && child.open)
    }

    /// Finishes the owner's card once the owner and all nested children are done.
    fn finish_owner_if_done(&mut self, owner: &str, fallback: &str, now: Instant) -> Vec<Action> {
        let Some(child) = self.opencode_children.get(owner) else {
            return Vec::new();
        };
        if child.open {
            return vec![Action::Note(format!(
                "OpenCode child {owner} finished ({fallback}); its card stays open while the owner runs"
            ))];
        }
        let status = child
            .done_status
            .clone()
            .unwrap_or_else(|| fallback.to_owned());
        let card = child.card.clone();
        if self.open_descendants(owner) {
            return vec![Action::Note(format!(
                "OpenCode child {owner} finished ({fallback}); card {card} stays open for its nested children"
            ))];
        }
        self.finish_child_card(&card, &status, now)
    }

    /// Finishes an OpenCode child's card; the extension reported its status.
    fn finish_child_card(&mut self, card: &str, status: &str, now: Instant) -> Vec<Action> {
        let failed = status != "completed";
        let reason = if failed {
            "child stopped"
        } else {
            "child completed"
        };
        let Some(finished) = self.folds.finish_child(card, failed, reason, now) else {
            return vec![Action::Note(format!(
                "OpenCode child card {card} finished ({status}), but the card is gone"
            ))];
        };
        self.finished(vec![finished])
    }
}

/// The child an `opencode/session/child_update` params object describes.
fn extension_child(params: &Value) -> Option<ChildInfo> {
    Some(ChildInfo {
        id: params.get("childSessionId")?.as_str()?.to_owned(),
        parent: params
            .get("parentSessionId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        depth: params.get("depth").and_then(Value::as_u64).unwrap_or(1),
        title: params
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// The child a projected `session/update` describes, if it carries OpenCode's
/// `_meta["opencode/child-session"]`.
fn projected_child(msg: &Value) -> Option<ChildInfo> {
    let update = msg.pointer("/params/update")?;
    let meta = update
        .get("_meta")
        .and_then(|meta| meta.get(META))
        .or_else(|| msg.pointer("/params/_meta").and_then(|meta| meta.get(META)))?;
    Some(ChildInfo {
        id: meta.get("id")?.as_str()?.to_owned(),
        parent: meta
            .get("parentID")
            .and_then(Value::as_str)
            .map(str::to_owned),
        depth: meta.get("depth").and_then(Value::as_u64).unwrap_or(1),
        title: meta.get("title").and_then(Value::as_str).map(str::to_owned),
    })
}

/// Returns the synthetic card id for a child session.
fn card_id(child: &str) -> String {
    format!("{CARD_PREFIX}{child}")
}

/// Removes OpenCode's `<child title>: ` prefix from a top-level child's tool
/// title; the card title already names the child. Nested children keep it.
fn strip_child_prefix(update: &mut Value, info: &ChildInfo) {
    if info.depth > 1 {
        return;
    }
    let Some(title) = info.title.as_deref().filter(|title| !title.is_empty()) else {
        return;
    };
    let prefix = format!("{title}: ");
    if let Some(Value::String(text)) = update.get_mut("title")
        && let Some(rest) = text.strip_prefix(&prefix)
    {
        *text = rest.to_owned();
    }
}

/// Tells whether an update is child text, which `--no-subagent-text` drops.
fn is_child_text(update: &Value) -> bool {
    matches!(
        update.get("sessionUpdate").and_then(Value::as_str),
        Some("agent_message_chunk" | "agent_thought_chunk")
    )
}
