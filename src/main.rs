#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use horarios_unisabana::fonts;
use horarios_unisabana::ui::HorariosApp;

const APP_ICON_ICO: &[u8] = include_bytes!("../assets/icon.ico");

fn cargar_icono_ventana() -> Option<eframe::egui::IconData> {
    let imagen = image::load_from_memory_with_format(APP_ICON_ICO, image::ImageFormat::Ico).ok()?;
    let rgba = imagen.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(eframe::egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 600.0])
        .with_title("Planificador de Horarios - Universidad de La Sabana");

    if let Some(icono) = cargar_icono_ventana() {
        viewport = viewport.with_icon(icono);
    }

    let native_options = eframe::NativeOptions {
        viewport,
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

#[cfg(test)]
mod tests {
    use super::cargar_icono_ventana;

    #[test]
    fn test_cargar_icono_ventana_desde_assets_ico() {
        let icono = cargar_icono_ventana().expect("Debe decodificar assets/icon.ico");
        assert!(icono.width > 0);
        assert!(icono.height > 0);
        assert_eq!(
            icono.rgba.len(),
            (icono.width as usize) * (icono.height as usize) * 4
        );
    }
}
