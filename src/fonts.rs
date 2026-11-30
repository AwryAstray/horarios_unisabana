use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

// Las fuentes deben ser TTF estáticos provenientes del directorio `static/`
// del paquete oficial de Google Fonts (por ejemplo: Inter_18pt-Regular.ttf e Inter_18pt-Bold.ttf).
// NOTA IMPORTANTE: Para máxima compatibilidad con el motor de renderizado de egui/epaint
// y evitar artefactos con fuentes variables (VF), se incrustan directamente los TTF estáticos
// con `include_bytes!`, garantizando que la aplicación sea 100% offline y standalone.
const INTER_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Inter_18pt-Regular.ttf");
const INTER_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Inter_18pt-Bold.ttf");

pub const INTER_BOLD_FAMILY: &str = "InterBold";

/// Configura y registra la tipografía Inter (Regular y Bold) en el contexto de egui.
/// Inserta `Inter-Regular` en la primera posición de `FontFamily::Proportional` para
/// que sea la fuente predeterminada de todo el texto, y define una familia personalizada
/// `InterBold` para títulos, encabezados y destacados.
pub fn configurar_fuentes(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // 1. Instalar la fuente Inter Regular en la memoria de fuentes
    fonts.font_data.insert(
        "Inter-Regular".to_owned(),
        FontData::from_static(INTER_REGULAR_TTF).into(),
    );

    // 2. Instalar la fuente Inter Bold en la memoria de fuentes
    fonts.font_data.insert(
        "Inter-Bold".to_owned(),
        FontData::from_static(INTER_BOLD_TTF).into(),
    );

    // 3. Colocar Inter-Regular al inicio de FontFamily::Proportional (prioridad sobre fuentes predeterminadas)
    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "Inter-Regular".to_owned());
    }

    // 4. Crear la familia personalizada para títulos y encabezados (InterBold)
    fonts.families.insert(
        FontFamily::Name(INTER_BOLD_FAMILY.into()),
        vec!["Inter-Bold".to_owned(), "Inter-Regular".to_owned()],
    );

    ctx.set_fonts(fonts);
}
