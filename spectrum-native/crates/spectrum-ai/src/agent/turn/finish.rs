//! Verify: how a turn ends.

#[allow(
    clippy::wildcard_imports,
    reason = "a part of the turn's own module, split off by size"
)]
use super::*;

impl Run<'_> {
    /// One compile of the proposals as they are, as a step.
    pub(super) async fn build(&mut self) -> Option<(bool, Vec<String>)> {
        let fresh = |state: &State| {
            state
                .last_build
                .clone()
                .filter(|b| b.version == state.proposals.version)
        };
        if fresh(&self.ctx.state.lock()).is_none() {
            let at = Instant::now();
            let named = |ok: bool, ms: Option<u64>, show: Option<Shown>| Step {
                tool: "compile".into(),
                about: None,
                ok,
                ms,
                show,
                paused: false,
            };
            self.say(AgentEvent::Step {
                id: "build".into(),
                status: StepStatus::Started,
                step: named(false, None, None),
            });
            let built = self.ctx.build(None, None, Vec::new()).await;
            let ok = built.as_ref().is_ok_and(|b| b.answer["ok"] == true);
            let text = match &built {
                Ok(built) => crate::agent::build::build_shown(&built.answer),
                Err(error) => error.message.clone(),
            };
            let ms = u64::try_from(at.elapsed().as_millis()).unwrap_or(u64::MAX);
            let step = named(
                ok,
                Some(ms),
                Some(Shown {
                    text: Some(cut(&text, MAX_SHOWN)),
                    ..Shown::default()
                }),
            );
            self.steps.push(step.clone());
            self.say(AgentEvent::Step {
                id: "build".into(),
                status: if ok {
                    StepStatus::Done
                } else {
                    StepStatus::Failed
                },
                step,
            });
            if let Err(error) = built {
                return Some((false, vec![error.message]));
            }
        }
        fresh(&self.ctx.state.lock()).map(|b| (b.ok, b.errors))
    }

    /// Verify: a turn that changed something ends with a compile when asked to; then how it all went.
    pub(super) async fn verify(
        mut self,
        end: End,
        conversation: Option<&mut Conversation>,
    ) -> TurnResult {
        let any_change = !self.ctx.state.lock().proposals.changed.is_empty();
        let build = if self.turn.verify && any_change && end.incomplete != Some(Incomplete::Stopped)
        {
            self.build().await
        } else {
            None
        };
        let unsent = self.waiting();
        let usage = (self.counted > 0).then(|| self.summed());
        let state = self.ctx.state.into_inner();
        let changes = state
            .proposals
            .finished()
            .into_iter()
            .map(|(rel, d)| ProposedChange {
                path: rel.clone(),
                kind: if d.deleted {
                    ProposedKind::Deleted
                } else if d.original.is_none() {
                    ProposedKind::Created
                } else {
                    ProposedKind::Modified
                },
                original: d.original.clone(),
                proposed: d.content.clone(),
                before_hash: d.original.as_ref().map(|o| file_hash(o.as_bytes())),
                after_hash: (!d.deleted).then(|| file_hash(d.content.as_bytes())),
            })
            .collect();
        if let Some(conversation) = conversation {
            let (allowed, waiting) = self.allowed.into_inner();
            conversation.messages = self.messages;
            conversation.partial.clone_from(&state.proposals.partial);
            conversation.key = self.model.key();
            conversation.ended = end.incomplete;
            conversation.open = state.proposals.drafts.keys().cloned().collect();
            conversation.mcp_allowed = allowed;
            conversation.mcp_waiting = waiting;
        }
        if let Some(own) = &self.own_state {
            let _ = std::fs::remove_dir_all(own);
        }
        let ask = state.asked.filter(|_| end.incomplete.is_none());
        if let Some(ask) = &ask {
            (self.ctx.emit)(AgentEvent::Question(ask.clone()));
        }
        TurnResult {
            ok: end.ok,
            reply: end.reply,
            changes,
            todos: state.todos,
            steps: self.steps,
            says: self.says,
            ms: u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX),
            incomplete: end.incomplete,
            usage,
            build,
            unsent,
            ask,
            plan: state.entries,
            instructions: state.suggested,
        }
    }
}
