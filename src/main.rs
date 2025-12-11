use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::time::{Duration, Instant};

const HISTORY_SIZE: usize = 120; // 2 minutes of data at 1 sample/second
const UPDATE_INTERVAL: Duration = Duration::from_secs(1);

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 500.0])
            .with_min_inner_size([600.0, 400.0])
            .with_title("Network Monitor"),
        ..Default::default()
    };

    eframe::run_native(
        "Network Monitor",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(NetMonApp::new()))
        }),
    )
}

#[derive(Clone, Default)]
struct InterfaceStats {
    rx_bytes: u64,
    tx_bytes: u64,
}

struct InterfaceHistory {
    rx_rate: VecDeque<f64>,
    tx_rate: VecDeque<f64>,
    last_stats: InterfaceStats,
    total_rx: u64,
    total_tx: u64,
}

impl InterfaceHistory {
    fn new() -> Self {
        Self {
            rx_rate: VecDeque::with_capacity(HISTORY_SIZE),
            tx_rate: VecDeque::with_capacity(HISTORY_SIZE),
            last_stats: InterfaceStats::default(),
            total_rx: 0,
            total_tx: 0,
        }
    }
}

struct NetMonApp {
    interfaces: HashMap<String, InterfaceHistory>,
    selected_interface: Option<String>,
    last_update: Instant,
    first_run: bool,
    interface_order: Vec<String>, // Keep stable ordering for tabs
}

impl NetMonApp {
    fn new() -> Self {
        Self {
            interfaces: HashMap::new(),
            selected_interface: None,
            last_update: Instant::now(),
            first_run: true,
            interface_order: Vec::new(),
        }
    }

    fn read_network_stats(&self) -> HashMap<String, InterfaceStats> {
        let mut stats = HashMap::new();

        if let Ok(content) = fs::read_to_string("/proc/net/dev") {
            for line in content.lines().skip(2) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 10 {
                    let iface_name = parts[0].trim_end_matches(':').to_string();

                    if iface_name == "lo" {
                        continue;
                    }

                    if let (Ok(rx), Ok(tx)) = (parts[1].parse::<u64>(), parts[9].parse::<u64>()) {
                        stats.insert(
                            iface_name,
                            InterfaceStats {
                                rx_bytes: rx,
                                tx_bytes: tx,
                            },
                        );
                    }
                }
            }
        }

        stats
    }

    fn update_stats(&mut self) {
        let current_stats = self.read_network_stats();
        let elapsed = self.last_update.elapsed().as_secs_f64();

        // Add any new interfaces to our ordered list
        for name in current_stats.keys() {
            if !self.interface_order.contains(name) {
                self.interface_order.push(name.clone());
            }
        }
        self.interface_order.sort();

        for (name, stats) in &current_stats {
            let history = self
                .interfaces
                .entry(name.clone())
                .or_insert_with(InterfaceHistory::new);

            if !self.first_run {
                let rx_diff = stats.rx_bytes.saturating_sub(history.last_stats.rx_bytes);
                let tx_diff = stats.tx_bytes.saturating_sub(history.last_stats.tx_bytes);

                let rx_rate = rx_diff as f64 / elapsed;
                let tx_rate = tx_diff as f64 / elapsed;

                if history.rx_rate.len() >= HISTORY_SIZE {
                    history.rx_rate.pop_front();
                    history.tx_rate.pop_front();
                }
                history.rx_rate.push_back(rx_rate);
                history.tx_rate.push_back(tx_rate);

                history.total_rx += rx_diff;
                history.total_tx += tx_diff;
            }

            history.last_stats = stats.clone();
        }

        // Auto-select first interface if none selected
        if self.selected_interface.is_none() && !self.interface_order.is_empty() {
            let preferred = ["eth0", "enp", "wlan0", "wlp", "eno"];
            for pref in preferred {
                if let Some(name) = self.interface_order.iter().find(|k| k.starts_with(pref)) {
                    self.selected_interface = Some(name.clone());
                    break;
                }
            }
            if self.selected_interface.is_none() {
                self.selected_interface = self.interface_order.first().cloned();
            }
        }

        self.last_update = Instant::now();
        self.first_run = false;
    }
}

fn format_bytes(bytes: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    if bytes >= GB {
        format!("{:.2} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes / KB)
    } else {
        format!("{:.0} B", bytes)
    }
}

fn format_rate(bytes_per_sec: f64) -> String {
    format!("{}/s", format_bytes(bytes_per_sec))
}

impl eframe::App for NetMonApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_update.elapsed() >= UPDATE_INTERVAL || self.first_run {
            self.update_stats();
        }

        ctx.request_repaint_after(Duration::from_millis(100));

        // Top panel with title
        egui::TopBottomPanel::top("title_panel").show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading("Network Monitor");
            });
        });

        // Tab bar panel
        egui::TopBottomPanel::top("tab_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for iface_name in &self.interface_order.clone() {
                    let is_selected = self.selected_interface.as_ref() == Some(iface_name);
                    
                    // Style the tab
                    let tab_response = ui.add(
                        egui::SelectableLabel::new(is_selected, format!("  {}  ", iface_name))
                    );
                    
                    if tab_response.clicked() {
                        self.selected_interface = Some(iface_name.clone());
                    }
                    
                    ui.separator();
                }
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(ref iface_name) = self.selected_interface.clone() {
                if let Some(history) = self.interfaces.get(iface_name) {
                    // Stats panel
                    ui.add_space(10.0);
                    
                    ui.horizontal(|ui| {
                        let current_rx = history.rx_rate.back().copied().unwrap_or(0.0);
                        let current_tx = history.tx_rate.back().copied().unwrap_or(0.0);

                        // Current rates
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(30, 30, 30))
                            .rounding(8.0)
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Current").strong());
                                    ui.add_space(4.0);
                                    ui.colored_label(
                                        egui::Color32::from_rgb(50, 205, 50),
                                        format!("↓ {}", format_rate(current_rx)),
                                    );
                                    ui.colored_label(
                                        egui::Color32::from_rgb(100, 149, 237),
                                        format!("↑ {}", format_rate(current_tx)),
                                    );
                                });
                            });

                        ui.add_space(20.0);

                        // Totals
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(30, 30, 30))
                            .rounding(8.0)
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Session Total").strong());
                                    ui.add_space(4.0);
                                    ui.label(format!(
                                        "↓ {}",
                                        format_bytes(history.total_rx as f64)
                                    ));
                                    ui.label(format!(
                                        "↑ {}",
                                        format_bytes(history.total_tx as f64)
                                    ));
                                });
                            });

                        ui.add_space(20.0);

                        // Peak rates
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(30, 30, 30))
                            .rounding(8.0)
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    let max_rx = history
                                        .rx_rate
                                        .iter()
                                        .copied()
                                        .fold(0.0_f64, f64::max);
                                    let max_tx = history
                                        .tx_rate
                                        .iter()
                                        .copied()
                                        .fold(0.0_f64, f64::max);
                                    ui.label(egui::RichText::new("Peak").strong());
                                    ui.add_space(4.0);
                                    ui.label(format!("↓ {}", format_rate(max_rx)));
                                    ui.label(format!("↑ {}", format_rate(max_tx)));
                                });
                            });
                    });

                    ui.add_space(15.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Graph
                    let rx_points: PlotPoints = history
                        .rx_rate
                        .iter()
                        .enumerate()
                        .map(|(i, &rate)| {
                            let x = i as f64 - history.rx_rate.len() as f64;
                            [x, rate]
                        })
                        .collect();

                    let tx_points: PlotPoints = history
                        .tx_rate
                        .iter()
                        .enumerate()
                        .map(|(i, &rate)| {
                            let x = i as f64 - history.tx_rate.len() as f64;
                            [x, rate]
                        })
                        .collect();

                    let rx_line = Line::new(rx_points)
                        .color(egui::Color32::from_rgb(50, 205, 50))
                        .name("Download")
                        .fill(0.0);

                    let tx_line = Line::new(tx_points)
                        .color(egui::Color32::from_rgb(100, 149, 237))
                        .name("Upload")
                        .fill(0.0);

                    Plot::new("bandwidth_plot")
                        .legend(egui_plot::Legend::default())
                        .x_axis_label("Time (seconds ago)")
                        .y_axis_label("Bandwidth")
                        .y_axis_formatter(|mark, _| format_rate(mark.value))
                        .x_axis_formatter(|mark, _| format!("{:.0}s", mark.value))
                        .include_y(0.0)
                        .show_axes([true, true])
                        .show(ui, |plot_ui| {
                            plot_ui.line(rx_line);
                            plot_ui.line(tx_line);
                        });
                } else {
                    ui.label("No data available for selected interface");
                }
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label("No network interfaces found");
                });
            }
        });
    }
}
