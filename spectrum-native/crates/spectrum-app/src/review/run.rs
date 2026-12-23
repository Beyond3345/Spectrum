//! The two checks the panel runs itself: Verify citations (the `.bib` files the document loads, each entry
//! looked up four at a time on Tokio) and the AI review (one read-only call to the main model, or one a part for a
//! long document, each part told the summary of the parts before; Stop keeps the parts done).

use futures::StreamExt;
use gpui_kit::Context;
use spectrum_ai::{ModelRole, StreamEvent};
use spectrum_references::review::{
    AiPlan, Finding, Verified, check_references, merge_part, verify_entries,
};

use super::{AiProgress, Check, ReviewPanel};
use crate::runtime::spawn_until_dropped;
use spectrum_i18n::Message as _;
use spectrum_i18n::research::Key as R;
use spectrum_ui::tr;

impl ReviewPanel {
    /// Verify citations, for the document Run reviews.
    pub(crate) fn start_verify(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.clone() else {
            self.end(Check::Verify, cx);
            return;
        };
        let expected_doc = doc.clone();
        let root = self.root.clone();
        let paths = cx.try_global::<crate::shell::Paths>().map(|p| p.0.clone());
        self.set_step(Check::Verify, tr(cx, R::ReviewLookingUp), cx);
        let locale = spectrum_ui::locale(cx);
        self.verify_task = Some(cx.spawn(async move |this, cx| {
            let work = spawn_until_dropped(async move {
                let (choice, resolver) = tokio::task::spawn_blocking(move || {
                    let choice = verify_entries(&root, &doc);
                    (
                        choice,
                        crate::research::services::load(paths.as_ref()).resolver,
                    )
                })
                .await
                .map_err(|e| e.to_string())?;
                let rows = check_references(&resolver, &choice.entries).await;
                Ok::<_, String>(Verified {
                    rows,
                    read: choice.read,
                })
            })
            .await;
            let verified = match work {
                Ok(Ok(v)) => Ok(v),
                Ok(Err(e)) => Err(R::ReviewLookupFailed.fill(locale, &[("error", &e)])),
                Err(e) => Err(R::ReviewLookupFailed.fill(locale, &[("error", &e)])),
            };
            let _ = this.update(cx, |this, cx| {
                if this.doc.as_deref() == Some(expected_doc.as_str()) {
                    this.set_verified(verified, cx);
                } else {
                    // another document is reviewed now: these results aren't its
                    this.end(Check::Verify, cx);
                }
            });
        }));
    }

    /// The AI review, told what the checks found (`findings`).
    pub(crate) fn start_ai(&mut self, findings: Vec<Finding>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.clone() else {
            self.end(Check::Ai, cx);
            return;
        };
        let root = self.root.clone();
        let source = self.source.clone();
        let effort = cx
            .try_global::<crate::shell::Paths>()
            .and_then(|p| spectrum_core::settings::load_app_settings(&p.0.settings_file()).ok())
            .map_or(spectrum_ai::Effort::Default, |s| ModelRole::Main.effort(&s));
        self.ai_progress = None;
        self.set_step(Check::Ai, tr(cx, R::ReviewAiStep), cx);
        let locale = spectrum_ui::locale(cx);
        self.ai_task = Some(cx.spawn(async move |this, cx| {
            let plan = cx
                .background_executor()
                .spawn(async move { AiPlan::read(&root, &doc) })
                .await;
            let plan = match plan {
                Ok(plan) => plan,
                Err(e) => {
                    let _ = this.update(cx, |this, cx| this.ai_failed(e, cx));
                    return;
                }
            };
            let count = plan.parts.len();
            let _ = this.update(cx, |this, _| {
                this.ai_progress = Some(AiProgress {
                    plan,
                    merged: None,
                    done: 0,
                });
            });
            for part in 0..count {
                let Ok(Some(mut request)) = this.update(cx, |this, cx| {
                    let progress = this.ai_progress.as_ref()?;
                    let line = progress.plan.part_line(part);
                    let summary = progress
                        .merged
                        .as_ref()
                        .map(|m| m.summary.clone())
                        .unwrap_or_default();
                    let request = progress.plan.request(part, &summary, &findings);
                    if part > 0 {
                        let step = R::ReviewAiPart.fill(locale, &[("part", &line)]);
                        this.set_step(Check::Ai, step, cx);
                    }
                    Some(request)
                }) else {
                    return;
                };
                request.effort = effort;
                let cancel = request.cancel.clone();
                let _ = this.update(cx, |this, _| this.ai_cancel = Some(cancel));
                let mut stream = source(ModelRole::Main, request);
                let mut text = String::new();
                let mut error = None;
                while let Some(event) = stream.next().await {
                    match event {
                        StreamEvent::TextDelta(t) => text.push_str(&t),
                        StreamEvent::Error(e) => {
                            error =
                                Some(R::ReviewRequestFailed.fill(locale, &[("error", &e.words())]));
                            break;
                        }
                        StreamEvent::Stop { .. } => break,
                        _ => {}
                    }
                }
                let carry_on = this
                    .update(cx, |this, cx| {
                        let Some(progress) = this.ai_progress.as_mut() else {
                            return false;
                        };
                        let read = match error {
                            Some(e) => Err(e),
                            None => progress.plan.read_answer(part, &text),
                        };
                        match read {
                            Ok(review) => {
                                progress.merged = Some(merge_part(progress.merged.take(), review));
                                progress.done += 1;
                                true
                            }
                            Err(e) if progress.done == 0 => {
                                this.ai_failed(e, cx);
                                false
                            }
                            Err(e) => {
                                this.finish_ai(e, cx);
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !carry_on {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| this.finish_ai(String::new(), cx));
        }));
    }

    fn ai_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.kept.results.ai = Some(Err(error));
        self.ai_progress = None;
        self.ai_cancel = None;
        self.ai_task = None;
        self.end(Check::Ai, cx);
        self.keep(cx);
    }

    /// The review as far as it got: `failed` says why the next part didn't come (empty: it finished, or Stop).
    pub(crate) fn finish_ai(&mut self, failed: String, cx: &mut Context<Self>) {
        let progress = self.ai_progress.take();
        self.ai_cancel = None;
        self.ai_task = None;
        self.kept.results.ai = Some(match progress {
            Some(AiProgress {
                plan,
                merged: Some(mut review),
                done,
            }) => {
                let mut limits = plan.parts_limit(done, &failed);
                limits.append(&mut review.limits);
                review.limits = limits;
                Ok(review)
            }
            _ if failed.is_empty() => Err(tr(cx, R::ReviewStopped).into()),
            _ => Err(failed),
        });
        self.end(Check::Ai, cx);
        self.keep(cx);
    }
}
