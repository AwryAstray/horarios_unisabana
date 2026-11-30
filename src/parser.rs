use crate::models::{BloqueHorario, Comision, DiaSemana, Materia};
use chrono::NaiveTime;
use pdf_oxide::PdfDocument;
use regex::Regex;
use std::path::Path;

#[derive(Debug)]
pub enum ParserError {
    Pdf(pdf_oxide::Error),
    Io(std::io::Error),
    FormatoInvalido(String),
}

impl std::fmt::Display for ParserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParserError::Pdf(e) => write!(f, "Error al procesar PDF con pdf-oxide: {e:?}"),
            ParserError::Io(e) => write!(f, "Error de E/S: {e}"),
            ParserError::FormatoInvalido(msg) => write!(f, "Formato no reconocido: {msg}"),
        }
    }
}

impl std::error::Error for ParserError {}

impl From<pdf_oxide::Error> for ParserError {
    fn from(e: pdf_oxide::Error) -> Self {
        ParserError::Pdf(e)
    }
}

impl From<std::io::Error> for ParserError {
    fn from(e: std::io::Error) -> Self {
        ParserError::Io(e)
    }
}

/// Extrae todo el contenido de texto plano de un archivo PDF usando `pdf-oxide`.
pub fn extraer_texto_pdf<P: AsRef<Path>>(ruta: P) -> Result<String, ParserError> {
    let ruta_ref = ruta.as_ref();
    let doc = PdfDocument::open(ruta_ref)?;
    let num_paginas = doc.page_count()?;

    let mut texto_completo = String::new();
    for i in 0..num_paginas {
        let texto_pag = doc.extract_text(i)?;
        texto_completo.push_str(&texto_pag);
        texto_completo.push('\n');
    }

    Ok(texto_completo)
}

/// Esqueleto inicial de parser para los PDFs de horarios de la Universidad de La Sabana.
/// Procesa el texto extraído y construye la lista de materias con sus comisiones y bloques.
pub fn parsear_horarios_unisabana(texto: &str) -> Result<Vec<Materia>, ParserError> {
    let mut materias = Vec::new();

    // Expresión regular para detectar patrones de horas tipo 07:00 - 09:00 o 7:00 a 9:00
    let re_hora = Regex::new(r"(\d{1,2}):(\d{2})\s*(?:-|a|–)\s*(\d{1,2}):(\d{2})").unwrap();

    // Procesamiento línea a línea o por bloques
    // Este esqueleto procesa líneas y proporciona detección heurística inicial
    // que se refinará con el texto real del portal universitario.
    let mut materia_actual: Option<Materia> = None;
    let mut comision_actual: Option<Comision> = None;

    for linea in texto.lines() {
        let trimmed = linea.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Detección heurística de horas en la línea
        if let Some(caps) = re_hora.captures(trimmed) {
            let h1: u32 = caps[1].parse().unwrap_or(0);
            let m1: u32 = caps[2].parse().unwrap_or(0);
            let h2: u32 = caps[3].parse().unwrap_or(0);
            let m2: u32 = caps[4].parse().unwrap_or(0);

            if let (Some(t_ini), Some(t_fin)) = (
                NaiveTime::from_hms_opt(h1, m1, 0),
                NaiveTime::from_hms_opt(h2, m2, 0),
            ) {
                // Detectar día de la semana presente en la misma línea
                for dia in DiaSemana::ALL {
                    if trimmed.to_uppercase().contains(dia.nombre().to_uppercase().as_str())
                        || trimmed.to_uppercase().contains(dia.abreviatura().to_uppercase().as_str())
                    {
                        let bloque = BloqueHorario::new(dia, t_ini, t_fin, None);
                        if let Some(ref mut c) = comision_actual {
                            c.bloques.push(bloque);
                        }
                        break;
                    }
                }
            }
        }
    }

    if let Some(c) = comision_actual.take() {
        if let Some(ref mut m) = materia_actual {
            m.comisiones.push(c);
        }
    }
    if let Some(m) = materia_actual.take() {
        materias.push(m);
    }

    Ok(materias)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extractor_pdf_sample_si_existe() {
        let sample_path = Path::new("samples/videojuegos.pdf");
        if sample_path.exists() {
            let res = extraer_texto_pdf(sample_path);
            assert!(res.is_ok(), "Debe extraer texto del PDF de muestra: {:?}", res.err());
            let texto = res.unwrap();
            println!("--- Extracto de texto del sample (primeros 500 chars) ---");
            println!("{}", &texto.chars().take(500).collect::<String>());
            assert!(!texto.is_empty());
        }
    }
}
