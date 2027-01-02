//! Native performance dashboard. Samples stay in memory and exist only while the app runs.
mod graph;
use crate::ui;
use graph::{Graph, History};
use iced::{
    Color, Element, Length, Task,
    widget::{
        Space, button, canvas, column, container, mouse_area, pick_list, row, scrollable, text,
    },
};
use std::{
    collections::{HashMap, HashSet},
    fmt,
    time::Instant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Cpu,
    Memory,
    Disk,
    Network,
    Gpu,
}
impl Kind {
    fn color(self) -> Color {
        match self {
            Self::Cpu => Color::from_rgb8(35, 174, 219),
            Self::Memory => Color::from_rgb8(70, 132, 245),
            Self::Disk => Color::from_rgb8(154, 203, 65),
            Self::Network => Color::from_rgb8(225, 75, 128),
            Self::Gpu => Color::from_rgb8(190, 79, 206),
        }
    }
}
#[derive(Clone, Debug)]
struct Channel {
    key: String,
    label: String,
    value: Option<f32>,
}
#[derive(Clone, Debug)]
pub struct Metric {
    key: String,
    title: String,
    description: String,
    kind: Kind,
    channels: Vec<Channel>,
    details: Vec<(String, String)>,
}
#[derive(Clone, Debug)]
pub struct Sample {
    at: Instant,
    metrics: Vec<Metric>,
}
fn ch(prefix: &str, name: &str, label: &str, value: Option<f32>) -> Channel {
    Channel {
        key: format!("{prefix}:{name}"),
        label: label.into(),
        value: value.filter(|v| v.is_finite() && *v >= 0.0),
    }
}
fn gb(v: u64) -> String {
    format!("{:.1} GB", v as f64 / 1_073_741_824.0)
}
fn rate(v: Option<f64>) -> String {
    v.filter(|x| x.is_finite() && *x >= 0.0)
        .map(|x| format!("{:.2} MB/s", x / 1_000_000.0))
        .unwrap_or_else(|| "Unavailable".into())
}
fn percent(value: u64, total: u64) -> Option<f32> {
    (total > 0).then_some((value as f64 * 100.0 / total as f64).clamp(0.0, 100.0) as f32)
}
fn uptime(v: u64) -> String {
    format!(
        "{}:{:02}:{:02}:{:02}",
        v / 86400,
        (v / 3600) % 24,
        (v / 60) % 60,
        v % 60
    )
}
fn sample() -> Sample {
    let data = kutilities_system_monitor::performance_snapshot();
    let mut cpu = vec![ch("cpu", "overall", "Overall", Some(data.cpu_percent))];
    cpu.extend(data.cpu_cores.iter().enumerate().map(|(i, v)| {
        ch(
            "cpu",
            &format!("core-{i}"),
            &format!("CPU {}", i + 1),
            Some(*v),
        )
    }));
    let mut metrics = vec![
        Metric {
            key: "cpu".into(),
            title: "CPU".into(),
            description: data.cpu_name,
            kind: Kind::Cpu,
            channels: cpu,
            details: vec![
                ("Utilization".into(), format!("{:.1}%", data.cpu_percent)),
                (
                    "Speed".into(),
                    format!("{:.2} GHz", data.cpu_speed_mhz as f64 / 1000.0),
                ),
                (
                    "Logical processors".into(),
                    data.cpu_cores.len().to_string(),
                ),
                ("Up time".into(), uptime(data.uptime_seconds)),
            ],
        },
        Metric {
            key: "memory".into(),
            title: "Memory".into(),
            description: format!("{} / {}", gb(data.used_memory), gb(data.total_memory)),
            kind: Kind::Memory,
            channels: vec![
                ch(
                    "memory",
                    "used",
                    "In use",
                    percent(data.used_memory, data.total_memory),
                ),
                ch(
                    "memory",
                    "available",
                    "Available",
                    percent(data.available_memory, data.total_memory),
                ),
            ],
            details: vec![
                ("In use".into(), gb(data.used_memory)),
                ("Available".into(), gb(data.available_memory)),
                ("Total".into(), gb(data.total_memory)),
            ],
        },
    ];
    if data.physical_disks.is_empty() {
        for volume in &data.disks {
            let key = format!("volume:{}", volume.mount);
            metrics.push(Metric {
                key: key.clone(),
                title: format!("Disk ({})", volume.mount),
                description: volume.name.clone(),
                kind: Kind::Disk,
                channels: vec![
                    ch(&key, "active", "Active time", None),
                    ch(&key, "read", "Read", None),
                    ch(&key, "write", "Write", None),
                ],
                details: vec![
                    ("Active time".into(), "Unavailable".into()),
                    ("Read".into(), "Unavailable".into()),
                    ("Write".into(), "Unavailable".into()),
                    ("Volume capacity".into(), gb(volume.total)),
                    ("Volume free".into(), gb(volume.available)),
                ],
            });
        }
    }
    for d in data.physical_disks {
        let key = format!("disk:{}", d.id);
        let selected: Vec<_> = data
            .disks
            .iter()
            .filter(|v| d.volumes.iter().any(|m| m.eq_ignore_ascii_case(&v.mount)))
            .collect();
        let capacity = if selected.is_empty() {
            "Unavailable".into()
        } else {
            gb(selected.iter().map(|v| v.total).sum())
        };
        let free = if selected.is_empty() {
            "Unavailable".into()
        } else {
            gb(selected.iter().map(|v| v.available).sum())
        };
        metrics.push(Metric {
            key: key.clone(),
            title: format!("Disk {}", d.id),
            description: d.volumes.join(" · "),
            kind: Kind::Disk,
            channels: vec![
                ch(
                    &key,
                    "active",
                    "Active time",
                    d.active_percent.map(|v| v as f32),
                ),
                ch(
                    &key,
                    "read",
                    "Read",
                    d.read_bytes_per_second.map(|v| (v / 1_000_000.0) as f32),
                ),
                ch(
                    &key,
                    "write",
                    "Write",
                    d.write_bytes_per_second.map(|v| (v / 1_000_000.0) as f32),
                ),
            ],
            details: vec![
                (
                    "Active time".into(),
                    d.active_percent
                        .map(|v| format!("{v:.1}%"))
                        .unwrap_or_else(|| "Unavailable".into()),
                ),
                (
                    "Response time".into(),
                    d.response_time_ms
                        .map(|v| format!("{v:.1} ms"))
                        .unwrap_or_else(|| "Unavailable".into()),
                ),
                ("Read".into(), rate(d.read_bytes_per_second)),
                ("Write".into(), rate(d.write_bytes_per_second)),
                ("Volume capacity".into(), capacity),
                ("Volume free".into(), free),
            ],
        });
    }
    for n in data.networks {
        let key = format!("net:{}", n.name);
        metrics.push(Metric {
            key: key.clone(),
            title: "Network".into(),
            description: n.name,
            kind: Kind::Network,
            channels: vec![
                ch(
                    &key,
                    "receive",
                    "Receive",
                    Some((n.received_per_second / 1_000_000.0) as f32),
                ),
                ch(
                    &key,
                    "send",
                    "Send",
                    Some((n.sent_per_second / 1_000_000.0) as f32),
                ),
            ],
            details: vec![
                ("Receive".into(), rate(Some(n.received_per_second))),
                ("Send".into(), rate(Some(n.sent_per_second))),
            ],
        });
    }
    for (index, g) in data.gpus.into_iter().enumerate() {
        let key = format!("gpu:{index}:{}", g.name);
        let shared = g
            .shared_used_bytes
            .zip(g.shared_total_bytes)
            .and_then(|(used, total)| percent(used, total));
        metrics.push(Metric {
            key: key.clone(),
            title: format!("GPU {index}"),
            description: g.name,
            kind: Kind::Gpu,
            channels: vec![
                ch(&key, "util", "Utilization", Some(g.percent)),
                ch(&key, "3d", "3D", g.engine_3d.map(|v| v as f32)),
                ch(&key, "copy", "Copy", g.engine_copy.map(|v| v as f32)),
                ch(&key, "encode", "Video Encode", g.encoder_percent),
                ch(&key, "decode", "Video Decode", g.decoder_percent),
                ch(
                    &key,
                    "dedicated",
                    "Dedicated GPU memory",
                    percent(g.used_mb, g.total_mb),
                ),
                ch(&key, "shared", "Shared GPU memory", shared),
            ],
            details: vec![
                ("GPU utilization".into(), format!("{:.1}%", g.percent)),
                (
                    "Dedicated GPU memory".into(),
                    format!(
                        "{:.1} / {:.1} GB",
                        g.used_mb as f64 / 1024.0,
                        g.total_mb as f64 / 1024.0
                    ),
                ),
                (
                    "Shared GPU memory".into(),
                    g.shared_used_bytes
                        .zip(g.shared_total_bytes)
                        .map(|(a, b)| format!("{} / {}", gb(a), gb(b)))
                        .unwrap_or_else(|| "Unavailable".into()),
                ),
                (
                    "Temperature".into(),
                    g.temperature_c
                        .map(|v| format!("{v:.0} °C"))
                        .unwrap_or_else(|| "Unavailable".into()),
                ),
                (
                    "Driver".into(),
                    g.driver_version.unwrap_or_else(|| "Unavailable".into()),
                ),
                (
                    "PCI bus".into(),
                    g.pci_bus_id.unwrap_or_else(|| "Unavailable".into()),
                ),
            ],
        });
    }
    Sample {
        at: Instant::now(),
        metrics,
    }
}
macro_rules! choices {($name:ident {$($variant:ident => $label:literal),+ $(,)?})=>{
    #[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum $name {$($variant),+}
    impl $name {const ALL:&'static [Self]=&[$(Self::$variant),+]; fn next(self)->Self {let i=Self::ALL.iter().position(|v|*v==self).unwrap_or(0);Self::ALL[(i+1)%Self::ALL.len()]}}
    impl fmt::Display for $name {fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str(match self {$(Self::$variant=>$label),+})}}
}}
choices!(CpuView {Overall=>"Overall utilization",Cores=>"Logical processors"});
choices!(MemoryView {Used=>"Memory used",Available=>"Memory available"});
choices!(DiskView {Active=>"Active time",Transfer=>"Read + write",Read=>"Read speed",Write=>"Write speed"});
choices!(NetworkView {Both=>"Receive + send",Receive=>"Receive",Send=>"Send"});
choices!(GpuView {ThreeD=>"3D",Copy=>"Copy",Encode=>"Video Encode",Decode=>"Video Decode",Util=>"GPU utilization"});
impl GpuView {
    fn index(self) -> usize {
        match self {
            Self::ThreeD => 1,
            Self::Copy => 2,
            Self::Encode => 3,
            Self::Decode => 4,
            Self::Util => 0,
        }
    }
}
#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Select(String),
    Finished(Result<Sample, String>),
    Cpu(CpuView),
    Memory(MemoryView),
    Disk(usize, DiskView),
    Network(NetworkView),
    Gpu(usize, GpuView),
}
pub struct State {
    pub busy: bool,
    pub selected: String,
    metrics: Vec<Metric>,
    history: HashMap<String, History>,
    error: String,
    cpu_view: CpuView,
    memory_view: MemoryView,
    disk_views: [DiskView; 2],
    network_view: NetworkView,
    gpu_views: [GpuView; 4],
}
impl Default for State {
    fn default() -> Self {
        Self {
            busy: false,
            selected: String::new(),
            metrics: Vec::new(),
            history: HashMap::new(),
            error: String::new(),
            cpu_view: CpuView::Overall,
            memory_view: MemoryView::Used,
            disk_views: [DiskView::Active, DiskView::Transfer],
            network_view: NetworkView::Both,
            gpu_views: [
                GpuView::ThreeD,
                GpuView::Copy,
                GpuView::Encode,
                GpuView::Decode,
            ],
        }
    }
}
impl State {
    fn accept(&mut self, sample: Sample) {
        let mut active = HashSet::new();
        for metric in &sample.metrics {
            for c in &metric.channels {
                active.insert(c.key.clone());
                let series = self.history.entry(c.key.clone()).or_default();
                series.push_back((sample.at, c.value));
                while series.len() > 120
                    || series.front().is_some_and(|(t, _)| {
                        sample.at.saturating_duration_since(*t) > graph::WINDOW
                    })
                {
                    series.pop_front();
                }
            }
        }
        self.history.retain(|k, _| active.contains(k));
        self.metrics = sample.metrics;
        if !self.metrics.iter().any(|m| m.key == self.selected) {
            self.selected = self
                .metrics
                .first()
                .map(|m| m.key.clone())
                .unwrap_or_default();
        }
    }
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Select(key) => self.selected = key,
            Message::Cpu(view) => self.cpu_view = view,
            Message::Memory(view) => self.memory_view = view,
            Message::Disk(slot, view) => {
                if let Some(v) = self.disk_views.get_mut(slot) {
                    *v = view
                }
            }
            Message::Network(view) => self.network_view = view,
            Message::Gpu(slot, view) => {
                if let Some(v) = self.gpu_views.get_mut(slot) {
                    *v = view
                }
            }
            Message::Refresh if !self.busy => {
                self.busy = true;
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(sample)
                            .await
                            .map_err(|e| format!("Performance sampling failed: {e}"))
                    },
                    Message::Finished,
                );
            }
            Message::Finished(result) => {
                self.busy = false;
                match result {
                    Ok(sample) => {
                        self.error.clear();
                        self.accept(sample)
                    }
                    Err(error) => self.error = error,
                }
            }
            _ => {}
        }
        Task::none()
    }
}
fn history(state: &State, channels: &[&Channel]) -> Vec<History> {
    channels
        .iter()
        .map(|c| state.history.get(&c.key).cloned().unwrap_or_default())
        .collect()
}
fn chart<'a>(
    state: &State,
    metric: &Metric,
    indices: &[usize],
    height: f32,
    percent: bool,
    compact: bool,
) -> Element<'a, Message> {
    let channels: Vec<_> = indices
        .iter()
        .filter_map(|i| metric.channels.get(*i))
        .collect();
    let histories = history(state, &channels);
    let max = graph::ceiling(&histories, percent);
    let available = channels.iter().any(|c| c.value.is_some());
    let graphic = canvas(Graph {
        series: histories,
        maximum: max,
        color: metric.kind.color(),
        end: Instant::now(),
        compact,
    })
    .width(Length::Fill)
    .height(height);
    if compact {
        return graphic.into();
    }
    column![
        graphic,
        row![
            text("60 seconds").size(10),
            Space::new().width(Length::Fill),
            text(if available {
                if percent {
                    "100%".into()
                } else {
                    format!("{max:.1} MB/s")
                }
            } else {
                "Unavailable".into()
            })
            .size(10)
        ]
    ]
    .spacing(2)
    .into()
}
fn channel_value(c: Option<&Channel>, unit: &str) -> String {
    c.and_then(|c| c.value)
        .map(|v| format!("{v:.1}{unit}"))
        .unwrap_or_else(|| "Unavailable".into())
}
fn disk_chart<'a>(s: &State, m: &Metric, slot: usize) -> Element<'a, Message> {
    let mode = s.disk_views[slot];
    let (ids, pct) = match mode {
        DiskView::Active => (vec![0], true),
        DiskView::Transfer => (vec![1, 2], false),
        DiskView::Read => (vec![1], false),
        DiskView::Write => (vec![2], false),
    };
    let mut body = column![
        row![
            pick_list(DiskView::ALL, Some(mode), move |v| Message::Disk(slot, v))
                .style(ui::select)
                .menu_style(ui::select_menu)
                .padding(6),
            Space::new().width(Length::Fill),
            text(if pct {
                channel_value(m.channels.first(), "%")
            } else {
                "MB/s".into()
            })
            .size(11)
        ],
        mouse_area(chart(
            s,
            m,
            &ids,
            if slot == 0 { 165.0 } else { 95.0 },
            pct,
            false
        ))
        .on_right_press(Message::Disk(slot, mode.next()))
    ]
    .spacing(4);
    if mode == DiskView::Transfer {
        body = body.push(
            text("━ Read     ━ Write (faded)")
                .size(10)
                .color(m.kind.color()),
        );
    }
    body.into()
}
fn gpu_chart<'a>(s: &State, m: &Metric, slot: usize) -> Element<'a, Message> {
    let mode = s.gpu_views[slot];
    column![
        row![
            pick_list(GpuView::ALL, Some(mode), move |v| Message::Gpu(slot, v))
                .style(ui::select)
                .menu_style(ui::select_menu)
                .padding(5)
                .width(Length::Fill),
            text(channel_value(m.channels.get(mode.index()), "%")).size(10)
        ],
        mouse_area(chart(s, m, &[mode.index()], 66.0, true, false))
            .on_right_press(Message::Gpu(slot, mode.next()))
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}
pub fn view(state: &State) -> Element<'_, Message> {
    let mut list = column![].spacing(5);
    for m in &state.metrics {
        let preview = chart(state, m, &[0], 38.0, m.kind != Kind::Network, true);
        let summary = channel_value(
            m.channels.first(),
            if m.kind == Kind::Network {
                " MB/s"
            } else {
                "%"
            },
        );
        let selected = state.selected == m.key;
        list = list.push(
            button(
                row![
                    container(preview).width(65),
                    column![text(&m.title).size(13), text(summary).size(11)].spacing(4)
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(8)
            .style(move |theme, status| {
                let mut style = ui::card(theme, status);
                if selected {
                    style.border.color = if ui::dark(theme) {
                        Color::from_rgb8(170, 170, 170)
                    } else {
                        Color::from_rgb8(90, 90, 90)
                    }
                }
                style
            })
            .on_press(Message::Select(m.key.clone())),
        );
    }
    let selected = state.metrics.iter().find(|m| m.key == state.selected);
    let content: Element<'_, Message> = if let Some(m) = selected {
        let mut detail = column![
            row![
                text(&m.title).size(24),
                Space::new().width(Length::Fill),
                text(&m.description).size(11)
            ]
            .spacing(10)
        ]
        .spacing(9);
        match m.kind {
            Kind::Cpu => {
                let menu = pick_list(CpuView::ALL, Some(state.cpu_view), Message::Cpu)
                    .style(ui::select)
                    .menu_style(ui::select_menu)
                    .padding(6);
                detail = detail.push(menu);
                if state.cpu_view == CpuView::Cores {
                    let mut grid = column![].spacing(4);
                    for chunk in (1..m.channels.len()).collect::<Vec<_>>().chunks(4) {
                        let mut r = row![].spacing(4);
                        for &i in chunk {
                            r = r.push(
                                column![
                                    text(format!(
                                        "{} · {}",
                                        &m.channels[i].label,
                                        channel_value(m.channels.get(i), "%")
                                    ))
                                    .size(10),
                                    chart(state, m, &[i], 55.0, true, true)
                                ]
                                .width(Length::Fill),
                            );
                        }
                        for _ in chunk.len()..4 {
                            r = r.push(Space::new().width(Length::Fill));
                        }
                        grid = grid.push(r);
                    }
                    detail = detail.push(
                        mouse_area(scrollable(grid).height(235))
                            .on_right_press(Message::Cpu(state.cpu_view.next())),
                    );
                } else {
                    detail = detail.push(
                        mouse_area(chart(state, m, &[0], 235.0, true, false))
                            .on_right_press(Message::Cpu(state.cpu_view.next())),
                    );
                }
            }
            Kind::Memory => {
                let mode = state.memory_view;
                let channel = if mode == MemoryView::Used { 0 } else { 1 };
                detail = detail
                    .push(
                        pick_list(MemoryView::ALL, Some(mode), Message::Memory)
                            .style(ui::select)
                            .menu_style(ui::select_menu)
                            .padding(6),
                    )
                    .push(
                        mouse_area(chart(state, m, &[channel], 230.0, true, false))
                            .on_right_press(Message::Memory(mode.next())),
                    );
            }
            Kind::Disk => {
                detail = detail
                    .push(disk_chart(state, m, 0))
                    .push(disk_chart(state, m, 1));
            }
            Kind::Network => {
                let mode = state.network_view;
                let ids = match mode {
                    NetworkView::Both => vec![0, 1],
                    NetworkView::Receive => vec![0],
                    NetworkView::Send => vec![1],
                };
                detail = detail
                    .push(
                        pick_list(NetworkView::ALL, Some(mode), Message::Network)
                            .style(ui::select)
                            .menu_style(ui::select_menu)
                            .padding(6),
                    )
                    .push(
                        mouse_area(chart(state, m, &ids, 225.0, false, false))
                            .on_right_press(Message::Network(mode.next())),
                    );
                if mode == NetworkView::Both {
                    detail = detail.push(
                        text("━ Receive     ━ Send (faded)")
                            .size(10)
                            .color(m.kind.color()),
                    );
                }
            }
            Kind::Gpu => {
                detail = detail
                    .push(row![gpu_chart(state, m, 0), gpu_chart(state, m, 1)].spacing(8))
                    .push(row![gpu_chart(state, m, 2), gpu_chart(state, m, 3)].spacing(8));
                for i in [5, 6] {
                    detail = detail
                        .push(row![
                            text(&m.channels[i].label).size(11),
                            Space::new().width(Length::Fill),
                            text(channel_value(m.channels.get(i), "%")).size(11)
                        ])
                        .push(chart(state, m, &[i], 45.0, true, false));
                }
            }
        }
        let mut details = column![].spacing(8);
        for chunk in m.details.chunks(3) {
            let mut r = row![].spacing(12);
            for (name, value) in chunk {
                r = r.push(
                    column![text(name).size(10), text(value).size(13)]
                        .width(Length::Fill)
                        .spacing(3),
                );
            }
            for _ in chunk.len()..3 {
                r = r.push(Space::new().width(Length::Fill));
            }
            details = details.push(r);
        }
        detail.push(details).into()
    } else {
        text(if state.error.is_empty() {
            "Collecting performance data…"
        } else {
            &state.error
        })
        .into()
    };
    column![row![text("Performance").size(18),Space::new().width(Length::Fill),button("Refresh").style(ui::control).padding(8).on_press(Message::Refresh)].spacing(8),
        row![scrollable(list).width(195).height(455),column![content].width(Length::Fill)].spacing(14),
        text("Right-click supported graphs or use their selectors to change view. Unavailable counters are not estimated.").size(11),text(&state.error).size(11)].spacing(10).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captures_real_system_metrics() {
        let s = sample();
        assert!(s.metrics.iter().any(|m| m.key == "cpu"));
        assert!(s.metrics.iter().any(|m| m.key == "memory"));
    }
    #[test]
    fn tracks_missing_samples_and_clears_removed_devices() {
        let at = Instant::now();
        let mut state = State::default();
        let metric = Metric {
            key: "cpu".into(),
            title: "CPU".into(),
            description: String::new(),
            kind: Kind::Cpu,
            channels: vec![ch("cpu", "overall", "Overall", Some(3.0))],
            details: vec![],
        };
        state.accept(Sample {
            at,
            metrics: vec![metric.clone()],
        });
        let mut unavailable = metric;
        unavailable.channels[0].value = None;
        state.accept(Sample {
            at: at + std::time::Duration::from_secs(1),
            metrics: vec![unavailable],
        });
        assert_eq!(state.history["cpu:overall"].len(), 2);
        assert_eq!(state.history["cpu:overall"].back().unwrap().1, None);
        state.accept(Sample {
            at: at + std::time::Duration::from_secs(2),
            metrics: vec![],
        });
        assert!(state.history.is_empty());
        assert!(state.selected.is_empty());
    }
    #[test]
    fn history_is_bounded_by_time() {
        let at = Instant::now();
        let mut state = State::default();
        let metric = Metric {
            key: "cpu".into(),
            title: "CPU".into(),
            description: String::new(),
            kind: Kind::Cpu,
            channels: vec![ch("cpu", "overall", "Overall", Some(3.0))],
            details: vec![],
        };
        state.accept(Sample {
            at,
            metrics: vec![metric.clone()],
        });
        state.accept(Sample {
            at: at + std::time::Duration::from_secs(61),
            metrics: vec![metric],
        });
        assert_eq!(state.history["cpu:overall"].len(), 1);
    }
}
