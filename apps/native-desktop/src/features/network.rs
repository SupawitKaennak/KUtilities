//! Network diagnostics backed by the existing Rust networking crate.
use crate::ui;
use iced::{
    Element, Length, Task,
    widget::{button, column, row, scrollable, text, text_input},
};
pub(crate) mod firewall;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Diagnostics,
    Firewall,
}

#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Dns,
    Ping,
    Trace,
    Tcp,
    Tls,
    PingMany,
}
#[derive(Clone)]
pub enum Message {
    Tab(Tab),
    RefreshAdapters,
    AdaptersLoaded(Result<Vec<kutilities_network_tools::firewall::Adapter>, String>),
    Firewall(firewall::Message),
    Host(String),
    Port(String),
    Targets(String),
    Run(Operation),
    Finished(Result<String, String>),
}
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NetworkMessage([redacted])")
    }
}
pub struct State {
    tab: Tab,
    firewall: firewall::State,
    adapters: Vec<kutilities_network_tools::firewall::Adapter>,
    adapters_busy: bool,
    adapters_loaded: bool,
    adapters_error: String,
    pub host: String,
    pub port: String,
    pub targets: String,
    pub result: String,
    pub busy: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            tab: Tab::Diagnostics,
            firewall: firewall::State::default(),
            adapters: Vec::new(),
            adapters_busy: false,
            adapters_loaded: false,
            adapters_error: String::new(),
            host: "localhost".into(),
            port: "443".into(),
            targets: String::new(),
            result: String::new(),
            busy: false,
        }
    }
}
fn perform(op: Operation, host: String, port: String, targets: String) -> Result<String, String> {
    use kutilities_network_tools as net;
    let host = host.trim();
    match op {
        Operation::Dns => net::dns(host),
        Operation::Ping => net::ping(host),
        Operation::Trace => net::traceroute(host),
        Operation::Tcp | Operation::Tls => {
            let port = port
                .trim()
                .parse::<u16>()
                .map_err(|_| "Enter a port between 1 and 65535".to_string())?;
            if port == 0 {
                return Err("Enter a port between 1 and 65535".into());
            }
            if matches!(op, Operation::Tcp) {
                net::tcp(host, port)
            } else {
                net::tls_certificate(host, port)
            }
        }
        Operation::PingMany => {
            let hosts: Vec<String> = targets
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            let results = net::ping_many(hosts)?;
            Ok(results
                .into_iter()
                .map(|p| {
                    format!(
                        "{} · {} · {} ms\n{}",
                        p.host,
                        if p.success { "OK" } else { "Failed" },
                        p.elapsed_ms,
                        p.output
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
    }
}
impl State {
    pub fn running(&self) -> bool {
        self.busy || self.adapters_busy || self.firewall.busy
    }
    pub fn initialize(&mut self) -> Task<Message> {
        if self.tab == Tab::Firewall {
            self.firewall.initialize().map(Message::Firewall)
        } else if !self.adapters_loaded && !self.adapters_busy {
            self.update(Message::RefreshAdapters)
        } else {
            Task::none()
        }
    }
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tab(tab) => {
                self.tab = tab;
                return self.initialize();
            }
            Message::RefreshAdapters if !self.adapters_busy => {
                self.adapters_busy = true;
                self.adapters_loaded = true;
                self.adapters_error.clear();
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(kutilities_network_tools::firewall::adapters)
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::AdaptersLoaded,
                );
            }
            Message::RefreshAdapters => {}
            Message::AdaptersLoaded(result) => {
                self.adapters_busy = false;
                match result {
                    Ok(adapters) => self.adapters = adapters,
                    Err(e) => {
                        self.adapters.clear();
                        self.adapters_error = e
                    }
                }
            }
            Message::Firewall(message) => {
                return self.firewall.update(message).map(Message::Firewall);
            }
            Message::Host(value) => self.host = value,
            Message::Port(value) => self.port = value,
            Message::Targets(value) => self.targets = value,
            Message::Run(op) if !self.busy => {
                self.busy = true;
                self.result.clear();
                let (host, port, targets) =
                    (self.host.clone(), self.port.clone(), self.targets.clone());
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || perform(op, host, port, targets))
                            .await
                            .map_err(|e| format!("Diagnostic task failed: {e}"))?
                    },
                    Message::Finished,
                );
            }
            Message::Run(_) => {}
            Message::Finished(result) => {
                self.busy = false;
                self.result = match result {
                    Ok(text) => text,
                    Err(error) => format!("Error: {error}"),
                };
            }
        }
        Task::none()
    }
}
fn diagnostics(state: &State) -> Element<'_, Message> {
    let run = |label: &'static str, op| {
        let b = button(label).style(ui::control).padding(9);
        if state.busy {
            b
        } else {
            b.on_press(Message::Run(op))
        }
    };
    let mut adapters = column![].spacing(5);
    for adapter in &state.adapters {
        adapters = adapters.push(
            iced::widget::container(
                column![
                    text(&adapter.name).size(12),
                    text(format!(
                        "{} · {} · {}",
                        if adapter.mac.is_empty() {
                            "—"
                        } else {
                            &adapter.mac
                        },
                        adapter.status,
                        adapter.speed
                    ))
                    .size(11),
                    text(&adapter.description).size(10)
                ]
                .spacing(3),
            )
            .padding(8)
            .style(ui::panel),
        );
    }
    let body = column![
        text("Network diagnostics").size(16),
        text("Check DNS, Ping, Traceroute, TCP and TLS certificates.").size(12),
        row![
            text_input("Host or IP", &state.host).style(crate::ui::input)
                .on_input(Message::Host)
                .padding(10)
                .width(Length::Fill),
            text_input("Port", &state.port).style(crate::ui::input)
                .on_input(Message::Port)
                .padding(10)
                .width(100)
        ]
        .spacing(8),
        row![
            run("DNS", Operation::Dns),
            run("Ping", Operation::Ping),
            run("Traceroute", Operation::Trace),
            run("TCP", Operation::Tcp),
            run("TLS", Operation::Tls)
        ]
        .spacing(6),
        text("Ping multiple targets (up to 16, separated by commas or spaces)").size(12),
        row![
            text_input("192.168.1.1, 1.1.1.1", &state.targets).style(crate::ui::input)
                .on_input(Message::Targets)
                .padding(10)
                .width(Length::Fill),
            run("Ping all", Operation::PingMany)
        ]
        .spacing(8),
        text(if state.busy { "Running…" } else { "Results" }).size(13),
        scrollable(
            text(if state.result.is_empty() {
                "—"
            } else {
                &state.result
            })
            .size(12)
        )
        .height(180),
        row![
            text("Adapters and MAC addresses")
                .size(15)
                .width(Length::Fill),
            button(if state.adapters_busy {
                "Loading…"
            } else {
                "Refresh adapters"
            })
            .style(ui::control)
            .padding(8)
            .on_press_maybe((!state.adapters_busy).then_some(Message::RefreshAdapters))
        ]
        .spacing(8),
        scrollable(adapters).height(160),
        text(&state.adapters_error).size(11)
    ]
    .spacing(12);
    scrollable(body).height(560).into()
}
pub fn view(state: &State) -> Element<'_, Message> {
    column![
        row![
            button("Diagnostics")
                .style(ui::control)
                .padding(8)
                .on_press(Message::Tab(Tab::Diagnostics)),
            button("Firewall")
                .style(ui::control)
                .padding(8)
                .on_press(Message::Tab(Tab::Firewall))
        ]
        .spacing(8),
        match state.tab {
            Tab::Diagnostics => diagnostics(state),
            Tab::Firewall => firewall::view(&state.firewall).map(Message::Firewall),
        }
    ]
    .spacing(10)
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_tabs_keeps_diagnostic_results_and_marks_firewall_loading() {
        let mut state = State::default();
        state.result = "previous result".into();
        let _ = state.update(Message::Tab(Tab::Firewall));
        assert!(state.running());
        let _ = state.update(Message::Tab(Tab::Diagnostics));
        assert_eq!(state.result, "previous result");
    }
    #[test]
    fn failed_adapter_refresh_does_not_show_stale_information() {
        let mut state = State::default();
        state
            .adapters
            .push(kutilities_network_tools::firewall::Adapter {
                name: "sample".into(),
                description: String::new(),
                status: String::new(),
                mac: String::new(),
                speed: String::new(),
            });
        let _ = state.update(Message::AdaptersLoaded(Err("unavailable".into())));
        assert!(state.adapters.is_empty());
        assert_eq!(state.adapters_error, "unavailable");
    }
    #[test]
    fn debug_messages_redact_network_input() {
        let message = Message::Host("sensitive-host".into());
        assert!(!format!("{message:?}").contains("sensitive-host"));
    }
    #[test]
    fn tcp_connects_to_a_local_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || listener.accept().unwrap());
        assert!(
            perform(
                Operation::Tcp,
                "127.0.0.1".into(),
                port.to_string(),
                String::new()
            )
            .is_ok()
        );
        server.join().unwrap();
    }

    #[test]
    fn dns_localhost_and_invalid_inputs() {
        assert!(
            !perform(
                Operation::Dns,
                "localhost".into(),
                String::new(),
                String::new()
            )
            .unwrap()
            .is_empty()
        );
        assert!(
            perform(
                Operation::Dns,
                "x & echo".into(),
                String::new(),
                String::new()
            )
            .is_err()
        );
        assert!(
            perform(
                Operation::Tcp,
                "localhost".into(),
                "0".into(),
                String::new()
            )
            .is_err()
        );
        assert!(
            perform(
                Operation::PingMany,
                String::new(),
                String::new(),
                String::new()
            )
            .is_err()
        );
    }
}
