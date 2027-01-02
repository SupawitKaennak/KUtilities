//! AI assistant using shared local/cloud services and Windows credential storage.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, pick_list, row, scrollable, text, text_input},
};
use kutilities_ai_assistant::{self as ai, catalog, cloud, credentials};
use std::{fmt, sync::Arc};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerAction {
    Check,
    Start,
    Stop,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Local,
    OpenAi,
    Gemini,
    OpenRouter,
}
impl Provider {
    const ALL: [Self; 4] = [Self::Local, Self::OpenAi, Self::Gemini, Self::OpenRouter];
    fn key(self) -> &'static str {
        match self {
            Self::Local => "",
            Self::OpenAi => "openai",
            Self::Gemini => "gemini",
            Self::OpenRouter => "openrouter",
        }
    }
}
impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Local => "Ollama (local)",
                Self::OpenAi => "OpenAI",
                Self::Gemini => "Gemini",
                Self::OpenRouter => "OpenRouter",
            }
        )
    }
}
#[derive(Clone)]
pub enum Message {
    Opened,
    Provider(Provider),
    Key(String),
    LoadKey,
    KeyLoaded(Provider, Result<Option<String>, String>),
    SaveKey,
    KeySaved(Provider, Result<(), String>),
    LoadModels,
    ModelsLoaded(Provider, Result<Vec<String>, String>),
    Model(String),
    Prompt(String),
    Send,
    Answered(u64, Result<String, String>),
    CancelRequest,
    StopAll,
    Server(ServerAction),
    ServerDone(ServerAction, Result<(bool, bool), String>),
    ClearChat,
}
impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AssistantMessage([REDACTED])")
    }
}
pub struct State {
    provider: Provider,
    key: String,
    models: Vec<String>,
    model: Option<String>,
    prompt: String,
    chat: Vec<(String, String)>,
    pending: String,
    pub busy: bool,
    request_id: u64,
    request: Option<iced::task::Handle>,
    server: Arc<ai::LocalServer>,
    server_action: Option<ServerAction>,
    server_online: bool,
    server_managed: bool,
    stop_after_server: bool,
    status: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            provider: Provider::Local,
            key: String::new(),
            models: vec![],
            model: None,
            prompt: String::new(),
            chat: vec![],
            pending: String::new(),
            busy: false,
            request_id: 0,
            request: None,
            server: Arc::new(ai::LocalServer::default()),
            server_action: None,
            server_online: false,
            server_managed: false,
            stop_after_server: false,
            status: String::new(),
        }
    }
}
fn catalog_models(provider: Provider, key: String) -> Result<Vec<String>, String> {
    if provider == Provider::Local {
        return ai::models();
    }
    let source = match provider {
        Provider::OpenAi => catalog::CatalogProvider::Openai,
        Provider::Gemini => catalog::CatalogProvider::Gemini,
        Provider::OpenRouter => catalog::CatalogProvider::Openrouter,
        Provider::Local => unreachable!(),
    };
    Ok(catalog::list(source, key)?
        .into_iter()
        .map(|m| m.id)
        .collect())
}
async fn ask(
    provider: Provider,
    model: String,
    key: String,
    history: Vec<(String, String)>,
    prompt: String,
) -> Result<String, String> {
    let mut messages: Vec<_> = history.into_iter().rev().take(14).collect();
    messages.reverse();
    let mut messages = messages
        .into_iter()
        .map(|(role, content)| cloud::Message { role, content })
        .collect::<Vec<_>>();
    messages.push(cloud::Message {
        role: "user".into(),
        content: prompt,
    });
    if provider == Provider::Local {
        return ai::local_chat::ask(model, messages).await;
    }
    let source = match provider {
        Provider::OpenAi => cloud::Provider::Openai,
        Provider::Gemini => cloud::Provider::Gemini,
        Provider::OpenRouter => cloud::Provider::Openrouter,
        Provider::Local => unreachable!(),
    };
    cloud::ask_async(cloud::Request {
        provider: source,
        model,
        api_key: key,
        tool: "ai".into(),
        messages,
    })
    .await
}
impl State {
    pub fn requesting(&self) -> bool {
        self.request.is_some()
    }
    pub fn active(&self) -> bool {
        self.busy
            || self.server_managed
            || matches!(
                self.server_action,
                Some(ServerAction::Start | ServerAction::Stop)
            )
    }
    pub fn can_stop(&self) -> bool {
        self.requesting()
            || (!self.stop_after_server
                && (self.server_action == Some(ServerAction::Start)
                    || (self.server_managed && self.server_action != Some(ServerAction::Stop))))
    }
    pub fn poll_server(&self, page_open: bool) -> bool {
        self.server_managed || (page_open && self.provider == Provider::Local)
    }
    fn cancel_request(&mut self) {
        if let Some(handle) = self.request.take() {
            handle.abort();
            self.request_id = self.request_id.wrapping_add(1);
            self.busy = false;
            self.pending.clear();
            self.status = if self.provider == Provider::Local {
                "Request stopped locally"
            } else {
                "Stopped locally; the provider may still process or charge for the request"
            }
            .into();
        }
    }
    fn server_task(&mut self, action: ServerAction) -> Task<Message> {
        if self.server_action.is_some() {
            return Task::none();
        }
        if action == ServerAction::Start {
            self.status = "Starting Ollama…".into();
        }
        if action == ServerAction::Stop {
            self.status = "Stopping KUtilities-managed Ollama…".into();
        }
        self.server_action = Some(action);
        let server = Arc::clone(&self.server);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    match action {
                        ServerAction::Check => {}
                        ServerAction::Start => server.start()?,
                        ServerAction::Stop => server.stop_if_managed()?,
                    }
                    let status = server.status();
                    Ok((status.online, status.managed))
                })
                .await
                .map_err(|e| e.to_string())?
            },
            move |result| Message::ServerDone(action, result),
        )
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Opened => {
                let load = if self.provider == Provider::Local || !self.key.is_empty() {
                    Message::LoadModels
                } else {
                    Message::LoadKey
                };
                let server = if self.poll_server(true) {
                    self.server_task(ServerAction::Check)
                } else {
                    Task::none()
                };
                return Task::batch([self.update(load), server]);
            }
            Message::Provider(provider) if !self.busy => {
                self.provider = provider;
                self.key.clear();
                self.models.clear();
                self.model = None;
                self.status.clear();
                return self.update(if provider == Provider::Local {
                    Message::LoadModels
                } else {
                    Message::LoadKey
                });
            }
            Message::Key(value) if !self.busy => self.key = value,
            Message::LoadKey if !self.busy && self.provider != Provider::Local => {
                self.busy = true;
                let provider = self.provider;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            credentials::ai_key_load(provider.key().into())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::KeyLoaded(provider, result),
                );
            }
            Message::KeyLoaded(provider, result) => {
                self.busy = false;
                if provider == self.provider {
                    match result {
                        Ok(Some(key)) => {
                            self.key = key;
                            return self.update(Message::LoadModels);
                        }
                        Ok(None) => {
                            self.status = "Enter an API key and save to load models.".into()
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            Message::SaveKey if !self.busy && self.provider != Provider::Local => {
                self.busy = true;
                let provider = self.provider;
                let key = self.key.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            credentials::ai_key_save(provider.key().into(), key)
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |result| Message::KeySaved(provider, result),
                );
            }
            Message::KeySaved(provider, result) => {
                self.busy = false;
                if provider == self.provider {
                    match result {
                        Ok(()) if !self.key.is_empty() => {
                            self.status = "API key saved in Windows Credential Manager".into();
                            return self.update(Message::LoadModels);
                        }
                        Ok(()) => {
                            self.models.clear();
                            self.model = None;
                            self.status = "API key removed".into()
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            Message::LoadModels if !self.busy => {
                self.busy = true;
                self.status = "Loading models…".into();
                let provider = self.provider;
                let key = self.key.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || catalog_models(provider, key))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    move |result| Message::ModelsLoaded(provider, result),
                );
            }
            Message::ModelsLoaded(provider, result) => {
                self.busy = false;
                if provider == self.provider {
                    match result {
                        Ok(models) => {
                            self.model = models.first().cloned();
                            self.status = format!("{} models available", models.len());
                            self.models = models
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            Message::Model(model) if !self.busy && self.models.contains(&model) => {
                self.model = Some(model)
            }
            Message::Prompt(value) if !self.busy => self.prompt = value,
            Message::Send
                if !self.busy
                    && !self.prompt.trim().is_empty()
                    && !(self.provider == Provider::Local
                        && matches!(
                            self.server_action,
                            Some(ServerAction::Start | ServerAction::Stop)
                        )) =>
            {
                if let Some(model) = self.model.clone() {
                    if !self.models.contains(&model) {
                        self.status = "Select an available model".into();
                        return Task::none();
                    }
                    self.busy = true;
                    self.pending = self.prompt.clone();
                    let provider = self.provider;
                    let key = self.key.clone();
                    let history = self.chat.clone();
                    let prompt = self.pending.clone();
                    self.status = "Waiting for response…".into();
                    self.request_id = self.request_id.wrapping_add(1);
                    let id = self.request_id;
                    let (task, handle) =
                        Task::perform(ask(provider, model, key, history, prompt), move |result| {
                            Message::Answered(id, result)
                        })
                        .abortable();
                    self.request = Some(handle.abort_on_drop());
                    return task;
                }
            }
            Message::Answered(id, result) if id == self.request_id && self.request.is_some() => {
                self.request = None;
                self.busy = false;
                match result {
                    Ok(answer) => {
                        self.chat
                            .push(("user".into(), std::mem::take(&mut self.pending)));
                        self.chat.push(("assistant".into(), answer));
                        self.prompt.clear();
                        self.status.clear()
                    }
                    Err(e) => {
                        self.pending.clear();
                        self.status = e
                    }
                }
            }
            Message::CancelRequest => self.cancel_request(),
            Message::StopAll => {
                self.cancel_request();
                if self.server_action.is_some() {
                    if self.server_managed || self.server_action == Some(ServerAction::Start) {
                        self.stop_after_server = true;
                        self.status = "Stopping KUtilities-managed Ollama…".into();
                    }
                } else if self.server_managed {
                    return self.server_task(ServerAction::Stop);
                }
            }
            Message::Server(action) => {
                if action == ServerAction::Start && self.provider != Provider::Local {
                    return Task::none();
                }
                if action == ServerAction::Stop && !self.server_managed {
                    return Task::none();
                }
                return self.server_task(action);
            }
            Message::ServerDone(action, result) if self.server_action == Some(action) => {
                self.server_action = None;
                let mut started = false;
                match result {
                    Ok((online, managed)) => {
                        self.server_online = online;
                        self.server_managed = managed;
                        started = action == ServerAction::Start;
                        if action == ServerAction::Stop {
                            self.status = "KUtilities-managed Ollama stopped".into();
                        }
                    }
                    Err(error) => self.status = error,
                }
                if self.stop_after_server {
                    self.stop_after_server = false;
                    if action != ServerAction::Stop {
                        return self.server_task(ServerAction::Stop);
                    }
                }
                if started && self.provider == Provider::Local && !self.busy {
                    return self.update(Message::LoadModels);
                }
            }
            Message::ClearChat if !self.busy => self.chat.clear(),
            _ => {}
        }
        Task::none()
    }
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut chat = column![].spacing(9);
    for (role, content) in &state.chat {
        chat = chat.push(
            column![
                text(if role == "user" { "You" } else { "Assistant" }).size(11),
                text(content).size(13)
            ]
            .spacing(4),
        );
    }
    let load = button("Load models").style(ui::control).padding(8);
    let load = if state.busy {
        load
    } else {
        load.on_press(Message::LoadModels)
    };
    let send = button("Send").style(ui::control).padding(9);
    let send = if !state.busy
        && state.model.is_some()
        && !state.prompt.trim().is_empty()
        && !(state.provider == Provider::Local
            && matches!(
                state.server_action,
                Some(ServerAction::Start | ServerAction::Stop)
            )) {
        send.on_press(Message::Send)
    } else {
        send
    };
    let mut body=column![text("AI Assistant").size(18),pick_list(Provider::ALL.as_slice(),Some(state.provider),Message::Provider).style(crate::ui::select).menu_style(crate::ui::select_menu).padding(8),
        text(if state.provider==Provider::Local{"Requires Ollama and a locally installed model."}else{"Your prompt and recent conversation are sent to the selected provider. The API key is stored in Windows Credential Manager."}).size(11)].spacing(10);
    if state.provider != Provider::Local {
        let save = button("Save key & load models")
            .style(ui::control)
            .padding(8);
        let save = if state.busy {
            save
        } else {
            save.on_press(Message::SaveKey)
        };
        body = body.push(
            row![
                text_input("API key", &state.key)
                    .style(crate::ui::input)
                    .secure(true)
                    .on_input(Message::Key)
                    .on_submit(Message::SaveKey)
                    .padding(8)
                    .width(Length::Fill),
                save
            ]
            .spacing(8),
        );
    } else {
        let start = button("Start Ollama").style(ui::control).padding(8);
        let start = if state.server_action.is_none() && !state.server_online {
            start.on_press(Message::Server(ServerAction::Start))
        } else {
            start
        };
        let stop = button("Stop managed service").style(ui::control).padding(8);
        let stop = if state.server_action.is_none() && state.server_managed && !state.requesting() {
            stop.on_press(Message::Server(ServerAction::Stop))
        } else {
            stop
        };
        let refresh = button("Refresh status").style(ui::control).padding(8);
        let refresh = if state.server_action.is_none() {
            refresh.on_press(Message::Server(ServerAction::Check))
        } else {
            refresh
        };
        let status = if state.server_action == Some(ServerAction::Start) {
            "Starting…"
        } else if state.server_action == Some(ServerAction::Stop) {
            "Stopping…"
        } else if state.server_managed && state.server_online {
            "Ollama is running · managed by KUtilities"
        } else if state.server_online {
            "Port 11434 is available · external service"
        } else {
            "Ollama is not responding"
        };
        body = body
            .push(text(status).size(12))
            .push(row![start, stop, refresh].spacing(8))
            .push(
                text("Ollama · MIT license. Individual models may have separate licenses.")
                    .size(11),
            );
    }
    body = body
        .push(
            row![
                pick_list(state.models.as_slice(), state.model.clone(), Message::Model)
                    .style(crate::ui::select)
                    .menu_style(crate::ui::select_menu)
                    .placeholder("Select model")
                    .padding(8)
                    .width(Length::Fill),
                load
            ]
            .spacing(8),
        )
        .push(scrollable(chat).height(200))
        .push(
            row![
                text_input("Ask a question", &state.prompt)
                    .style(crate::ui::input)
                    .on_input(Message::Prompt)
                    .on_submit(Message::Send)
                    .padding(9)
                    .width(Length::Fill),
                send
            ]
            .spacing(8),
        );
    if state.requesting() {
        body = body.push(
            button("Stop request")
                .style(ui::control)
                .padding(8)
                .on_press(Message::CancelRequest),
        );
    }
    body.push(
        row![
            text(&state.status).size(11),
            iced::widget::Space::new().width(Length::Fill),
            button("Clear chat")
                .style(ui::control)
                .padding(8)
                .on_press(Message::ClearChat)
        ]
        .spacing(8),
    )
    .push(text("Stopping a cloud request ends local waiting; the provider may still process or charge for it.").size(11))
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secret_messages_are_redacted_in_debug() {
        assert!(!format!("{:?}", Message::Key("supersecret".into())).contains("supersecret"));
    }
    #[test]
    fn rejects_empty_local_prompt_before_invoking_ollama() {
        assert!(ai::ask("none", "").is_err());
    }
    #[test]
    fn cancelling_preserves_draft_and_ignores_late_answers() {
        let mut state = State::default();
        state.prompt = "original draft".into();
        state.pending = state.prompt.clone();
        state.busy = true;
        state.request_id = 42;
        let (_, handle) = Task::<Message>::none().abortable();
        state.request = Some(handle);
        let _ = state.update(Message::CancelRequest);
        assert!(!state.busy && !state.requesting());
        assert_eq!(state.prompt, "original draft");
        assert!(state.pending.is_empty());
        let _ = state.update(Message::Answered(42, Ok("late answer".into())));
        assert!(state.chat.is_empty());
        assert_eq!(state.prompt, "original draft");
    }
    #[test]
    fn emergency_stop_waits_for_managed_server_start() {
        let mut state = State::default();
        state.server_action = Some(ServerAction::Start);
        let _ = state.update(Message::StopAll);
        assert!(state.stop_after_server);
        let _ = state.update(Message::ServerDone(ServerAction::Start, Ok((true, true))));
        assert!(!state.stop_after_server);
        assert_eq!(state.server_action, Some(ServerAction::Stop));
    }
    #[test]
    fn external_server_cannot_be_stopped_from_this_manager() {
        let mut state = State::default();
        state.server_online = true;
        state.server_managed = false;
        let _ = state.update(Message::Server(ServerAction::Stop));
        assert_eq!(state.server_action, None);
        assert!(!state.can_stop());
    }
}
