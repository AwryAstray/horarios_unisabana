#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use horarios_unisabana::fonts;
use horarios_unisabana::ui::HorariosApp;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Planificador de Horarios - Universidad de La Sabana"),
        ..Default::default()
    };

    eframe::run_native(
        "Planificador de Horarios - Universidad de La Sabana",
        native_options,
        Box::new(|cc| {
            fonts::configurar_fuentes(&cc.egui_ctx);
            Ok(Box::new(HorariosApp::new(cc)))
        }),
    )
}
