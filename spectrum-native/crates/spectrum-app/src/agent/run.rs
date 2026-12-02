//! One turn of the Spectrum agent off the UI thread: the provider's model read from Settings (or a test's),
//! the host gathered, `run_turn` on Tokio, its events handed to the panel as they come. The conversation is
//! kept from turn to turn for an hour (AG14), so Continue goes on in the same run.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use spectrum_ai::agent::ClientModel;
use spectrum_ai::agent::{AgentEvent, Conversation, Model, Turn, TurnResult, run_turn};
use spectrum_ai::{CancellationToken, LlmClient, ModelRole};
use spectrum_core::AppPaths;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::host::AppHost;
use crate::instructions::ProjectLink;

/// A kept conversation goes on for an hour after its last turn, as 2.8's run store kept a run.
const KEPT_FOR: Duration = Duration::from_hours(1);

/// Messages sent while a turn runs, read by the model between its steps.
pub type SteerQueue = Arc<Mutex<Vec<String>>>;

/// What a turn needs from the panel, gathered on the UI thread.
pub struct Start {
    pub turn: Turn,
    pub model: Option<Arc<dyn Model>>,
    /// The thread's own model from the model menu, instead of Settings' (AG3).
    pub model_id: Option<String>,
    pub paths: Option<AppPaths>,
    pub link: Option<ProjectLink>,
    pub conversation: Option<Conversation>,
    pub cancel: CancellationToken,
    pub steer: SteerQueue,
    /// The language its errors are in.
    pub locale: spectrum_ui::Locale,
}

/// A turn's end: its result and the conversation to keep.
pub struct Ended {
    pub result: TurnResult,
    pub conversation: Option<Conversation>,
}

/// A thread's conversation, while it may go on.
#[derive(Default)]
pub struct Kept {
    pub conversation: Option<Conversation>,
    at: Option<Instant>,
}

impl Kept {
    pub fn keep(&mut self, conversation: Option<Conversation>) {
        self.conversation = conversation;
        self.at = Some(Instant::now());
    }

    /// The conversation, unless it is over an hour old.
    pub fn take(&mut self) -> Option<Conversation> {
        let fresh = self.at.is_some_and(|at| at.elapsed() < KEPT_FOR);
        self.at = None;
        self.conversation.take().filter(|_| fresh)
    }
}

/// The provider Settings name for the Main role, keys from the keystore. Blocking.
fn provider_model(
    paths: Option<&AppPaths>,
    model_id: Option<String>,
    locale: spectrum_ui::Locale,
) -> Result<Arc<dyn Model>, String> {
    use spectrum_ui::Message as _;
    use spectrum_ui::i18n::agents::Key as T;
    let paths = paths.ok_or_else(|| T::NoSettings.text(locale).to_owned())?;
    let settings = spectrum_core::settings::load_app_settings(&paths.settings_file())
        .map_err(|e| e.notice().detail)?;
    let keys = spectrum_core::keystore::KeyStore::new(
        spectrum_core::keystore::SystemSecretStore::new(paths),
    );
    let mut config = spectrum_ai::role_config(&settings, ModelRole::Main, &keys)
        .map_err(|e| e.notice().detail)?;
    if let Some(id) = model_id.filter(|id| !id.trim().is_empty()) {
        config.model = id;
    }
    if config.model.trim().is_empty() {
        return Err(T::ChooseModel.text(locale).to_owned());
    }
    Ok(Arc::new(ClientModel {
        client: LlmClient::new(),
        config,
    }))
}

/// Starts a turn on Tokio; its events come on the receiver, its end from the returned future.
pub fn start(
    start: Start,
) -> (
    UnboundedReceiver<AgentEvent>,
    impl std::future::Future<Output = Result<Ended, String>>,
) {
    let (tx, rx) = unbounded_channel();
    let Start {
        turn,
        model,
        model_id,
        paths,
        link,
        mut conversation,
        cancel,
        steer,
        locale,
    } = start;
    let mut turn = turn;
    let ended = crate::runtime::spawn_tokio(async move {
        let root: PathBuf = turn.project_root.clone().unwrap_or_default();
        let doc = turn.context.main_file.clone();
        let mcp_paths = paths.clone();
        let gathered = tokio::task::spawn_blocking(move || {
            let model = match model {
                Some(model) => Ok(model),
                None => provider_model(paths.as_ref(), model_id, locale),
            };
            (
                model,
                AppHost::gather(root, doc, link.as_ref(), paths.as_ref()),
            )
        })
        .await
        .map_err(|e| e.to_string())?;
        let (model, host) = gathered;
        let model = model?;
        // the tools of the user's MCP servers that are on (AG47), each started isolated as it is needed
        if !turn.read_only
            && turn.extra_tools.is_empty()
            && let Some(paths) = &mcp_paths
        {
            // the app's one engine, so the hosts a call was refused show in Settings (AG50)
            let servers = crate::settings::mcp::servers(paths);
            let (tools, notes) = servers.server_tools().await;
            turn.extra_tools = tools;
            for message in notes {
                let _ = tx.send(AgentEvent::Notice { message });
            }
        }
        let take = move || {
            std::mem::take(
                &mut *steer
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            )
        };
        let result = run_turn(
            model.as_ref(),
            &host,
            turn,
            conversation.as_mut(),
            Some(tx),
            cancel,
            &take,
        )
        .await;
        Ok(Ended {
            result,
            conversation,
        })
    });
    (rx, async move { ended.await.map_err(|e| e.to_string())? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_conversation_goes_on_once_and_not_after_an_hour() {
        let mut kept = Kept::default();
        assert!(kept.take().is_none());
        kept.keep(Some(Conversation::default()));
        assert!(kept.take().is_some());
        assert!(kept.take().is_none(), "taken once");
        kept.keep(Some(Conversation::default()));
        kept.at = Instant::now().checked_sub(KEPT_FOR + Duration::from_secs(1));
        assert!(kept.take().is_none(), "over an hour old");
    }
}
