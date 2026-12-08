use eframe::egui;

mod osc;
mod network;
use network::*;
mod model;
mod settings;
use settings::*;
use model::*;
mod presets;
mod theme;
mod ui;

fn main() -> eframe::Result<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments
        .get(1)
        .is_some_and(|argument| argument == "--probe")
    {
        let host = arguments.get(2).map(String::as_str).unwrap_or(DEFAULT_HOST);
        match osc::probe_mixer(host, DEFAULT_PORT) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("X32 Control Desk")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "X32 Control Desk",
        options,
        Box::new(|_creation_context| Ok(Box::new(ui::X32App::new()))),
    )
}

