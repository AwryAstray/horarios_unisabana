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

/// Convierte una hora en formato de SIGA (ej. "4:00p.m.", "10:30a.m.", "12:00m.", "14:00") a `NaiveTime`.
pub fn parsear_hora_siga(s: &str) -> Option<NaiveTime> {
    let clean = s.trim().to_lowercase().replace(' ', "");
    let re = Regex::new(r"^(\d{1,2}):(\d{2})(?:([ap])\.?m\.?|(m)\.?)?$").ok()?;
    let caps = re.captures(&clean)?;

    let mut hora: u32 = caps.get(1)?.as_str().parse().ok()?;
    let min: u32 = caps.get(2)?.as_str().parse().ok()?;

    if let Some(meridiano) = caps.get(3) {
        match meridiano.as_str() {
            "p" => {
                if hora < 12 {
                    hora += 12;
                }
            }
            "a" => {
                if hora == 12 {
                    hora = 0;
                }
            }
            _ => {}
        }
    } else if caps.get(4).is_some() {
        // "12:00m" mediodía
        if hora != 12 {
            hora = 12;
        }
    }

    NaiveTime::from_hms_opt(hora, min, 0)
}

fn es_linea_ruido_pagina(linea: &str) -> bool {
    let t = linea.trim();
    if t.is_empty() {
        return true;
    }
    if t.starts_with("Mi Planificador https://")
        || t.starts_with("Días Inicio Fin")
        || t.starts_with("Sección Tipo de Entrega")
        || t.starts_with("Corta Corta 2")
        || matches!(
            t,
            "Det" | "Sección" | "Descr" | "Parte 1" | "Parte 2" | "Más..."
        )
    {
        return true;
    }
    // Pie de página tipo "2 of 3 12/4/2026, 10:24 AM"
    let bytes = t.as_bytes();
    if bytes.first().is_some_and(|b| b.is_ascii_digit())
        && t.contains(" of ")
        && (t.ends_with(" AM") || t.ends_with(" PM"))
    {
        return true;
    }
    false
}

fn es_fin_de_tabla_secciones(linea: &str) -> bool {
    let t = linea.trim();
    t.starts_with("Ver Todo")
        || t.starts_with("Ver 5 ")
        || t.starts_with("Volver a Mi Planificador")
        || t.starts_with("Buscar Plan Inscribir")
        || t.starts_with("Mi Planificador Carrito Compras")
}

fn join_non_empty(tokens: &[&str]) -> Option<String> {
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

fn es_conector_es(tok: &str) -> bool {
    matches!(
        tok.to_uppercase().as_str(),
        "DE" | "DEL" | "LA" | "LAS" | "EL" | "LOS" | "Y" | "E" | "EN" | "PARA"
    )
}

/// Separa el fragmento combinado de `[Aula Profesor]` reconstruido desde múltiples líneas de SIGA.
fn separar_aula_y_profesor(texto: &str) -> (Option<String>, Option<String>) {
    let tokens: Vec<&str> = texto.split_whitespace().collect();
    if tokens.is_empty() {
        return (None, None);
    }

    // 1. "Por Determinar"
    if tokens.len() >= 2
        && tokens[0].eq_ignore_ascii_case("por")
        && tokens[1].eq_ignore_ascii_case("determinar")
    {
        return (
            Some("Por Determinar".to_string()),
            join_non_empty(&tokens[2..]),
        );
    }

    // 2. Modalidades sin salón físico
    let first_upper = tokens[0].to_uppercase();
    if matches!(
        first_upper.as_str(),
        "VIRTUAL" | "REMOTO" | "REMOTA" | "ONLINE"
    ) {
        return (Some(tokens[0].to_string()), join_non_empty(&tokens[1..]));
    }

    // 3. Aulas con prefijo de recinto + código numérico/alfanumérico (AULA G218, AULA ATELIER 201, AULA BIENESTAR 204, Metalab ADP 102)
    if matches!(
        first_upper.as_str(),
        "AULA" | "SALON" | "SALÓN" | "METALAB" | "EDIF" | "EDIF." | "EDIFICIO" | "BLOQUE"
    ) {
        let limite = tokens.len().min(5);
        for (idx, tok) in tokens.iter().enumerate().take(limite).skip(1) {
            if tok.eq_ignore_ascii_case("personal") {
                return (
                    join_non_empty(&tokens[..idx]),
                    join_non_empty(&tokens[idx..]),
                );
            }
            if tok.chars().any(|c| c.is_ascii_digit()) {
                return (
                    join_non_empty(&tokens[..=idx]),
                    join_non_empty(&tokens[idx + 1..]),
                );
            }
        }
        // Fallback si no contiene dígitos (ej. AULA MAGNA)
        if tokens.len() >= 2 {
            return (
                join_non_empty(&tokens[..2]),
                join_non_empty(&tokens[2..]),
            );
        }
        return (Some(tokens[0].to_string()), None);
    }

    // 4. Laboratorios, salas y talleres (LABORATORIO DE SIMULACION, LAB. DE PROCESOS, etc.)
    if matches!(
        first_upper.as_str(),
        "LABORATORIO" | "LAB." | "LAB" | "SALA" | "TALLER" | "AUDITORIO" | "CENTRO"
    ) {
        let mut end = 0usize;
        let mut i = 1usize;
        while i < tokens.len() {
            let tok = tokens[i];
            if tok.eq_ignore_ascii_case("personal") {
                break;
            }
            if es_conector_es(tok) {
                if i + 1 < tokens.len() && !tokens[i + 1].eq_ignore_ascii_case("personal") {
                    end = i + 1;
                    i += 2;
                    continue;
                }
                break;
            }
            if tok.chars().any(|c| c.is_ascii_digit()) {
                end = i;
                break;
            }
            if end == 0 && (tokens.len() >= 4 || tokens.get(i + 1).is_some_and(|n| n.eq_ignore_ascii_case("personal"))) {
                end = i;
                i += 1;
                continue;
            }
            break;
        }
        return (
            join_non_empty(&tokens[..=end]),
            join_non_empty(&tokens[end + 1..]),
        );
    }

    // 5. Fallback general: si uno de los primeros tokens contiene dígitos, corta allí el aula
    let limite = tokens.len().min(4);
    for (idx, tok) in tokens.iter().enumerate().take(limite) {
        if tok.eq_ignore_ascii_case("personal") && idx > 0 {
            return (
                join_non_empty(&tokens[..idx]),
                join_non_empty(&tokens[idx..]),
            );
        }
        if tok.chars().any(|c| c.is_ascii_digit()) {
            return (
                join_non_empty(&tokens[..=idx]),
                join_non_empty(&tokens[idx + 1..]),
            );
        }
    }

    if tokens.last().is_some_and(|t| t.eq_ignore_ascii_case("personal")) && tokens.len() >= 2 {
        return (
            join_non_empty(&tokens[..tokens.len() - 1]),
            Some("Personal".to_string()),
        );
    }

    (Some(tokens.join(" ")), None)
}

fn extraer_modalidad_seccion(resto: &str) -> Option<String> {
    let cleaned = resto.trim();
    if cleaned.is_empty()
        || cleaned.contains("Tipo de Entrega")
        || cleaned.contains("Sesión")
        || cleaned.contains("Estado")
    {
        return None;
    }

    let tokens: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|t| !t.eq_ignore_ascii_case("Seleccionar"))
        .filter(|t| !t.chars().all(|c| c.is_ascii_digit()))
        .collect();

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

/// Parsea el texto extraído de los PDFs de SIGA Académico (Universidad de La Sabana)
/// reconstruyendo materias, comisiones/NRCs y todos sus bloques horarios con aula, profesor y fechas.
pub fn parsear_horarios_unisabana(texto: &str) -> Result<Vec<Materia>, ParserError> {
    let re_materia = Regex::new(r"^([A-ZÁÉÍÓÚÑ]{2,}\s+\d+[A-Z0-9]*)\s+-\s+(.+)$").unwrap();
    let re_creditos = Regex::new(r"^Unidades\s+(\d+(?:[.,]\d+)?)$").unwrap();
    let re_seccion = Regex::new(r"^([0-9A-Za-z]+-[A-Z0-9]+)\s*\((\d+)\)(.*)$").unwrap();
    let re_bloque = Regex::new(
        r"(?i)^([A-Za-zÁÉÍÓÚáéíóúÑñ]+\.?)\s+(\d{1,2}:\d{2}(?:\s*(?:[ap]\.?m\.?|m\.?))?)\s*(?:-|a|–)?\s*(\d{1,2}:\d{2}(?:\s*(?:[ap]\.?m\.?|m\.?))?)(?:\s+(.*))?$",
    )
    .unwrap();
    let re_fecha_completa =
        Regex::new(r"^(.*?)\b(\d{2}/\d{2}/\d{4})\s*-\s*(\d{2}/\d{2}/\d{4})\b(.*)$").unwrap();
    let re_fecha_inicio = Regex::new(r"^(.*?)\b(\d{2}/\d{2}/\d{4})\s*-\s*$").unwrap();
    let re_fecha_fin = Regex::new(r"^(\d{2}/\d{2}/\d{4})(?:\s+(.*))?$").unwrap();

    let mut materias: Vec<Materia> = Vec::new();
    let mut materia_actual: Option<Materia> = None;
    let mut comision_actual: Option<Comision> = None;

    let lineas: Vec<&str> = texto.lines().collect();
    let mut i = 0usize;

    while i < lineas.len() {
        let trimmed = lineas[i].trim();

        if trimmed.is_empty() || es_linea_ruido_pagina(trimmed) {
            i += 1;
            continue;
        }

        if es_fin_de_tabla_secciones(trimmed) {
            i += 1;
            continue;
        }

        // 1. Encabezado de materia: "INFORM 3918PROVJ - DESARROLLO DE VIDEOJUEGOS"
        if let Some(caps) = re_materia.captures(trimmed) {
            if let Some(c) = comision_actual.take() {
                if let Some(ref mut m) = materia_actual {
                    m.comisiones.push(c);
                }
            }
            if let Some(m) = materia_actual.take() {
                materias.push(m);
            }

            let codigo = caps[1].trim().to_string();
            let nombre = caps[2].trim().to_string();
            materia_actual = Some(Materia::new(codigo, nombre, 0.0, Vec::new()));
            i += 1;
            continue;
        }

        // 2. Créditos / Unidades: "Unidades 3.00"
        if let Some(caps) = re_creditos.captures(trimmed) {
            if let Some(ref mut m) = materia_actual {
                let valor = caps[1].replace(',', ".").parse::<f32>().unwrap_or(0.0);
                m.creditos = valor;
            }
            i += 1;
            continue;
        }

        // 3. Encabezado de sección/comisión: "1-LEC (6317) PRESENCIAL 1 Seleccionar"
        if let Some(caps) = re_seccion.captures(trimmed) {
            let grupo = caps[1].trim().to_string();
            let nrc = caps[2].trim().to_string();
            let modalidad = extraer_modalidad_seccion(&caps[3]);

            if let Some(ref mut actual) = comision_actual {
                if actual.nrc == nrc {
                    if actual.grupo.is_none() {
                        actual.grupo = Some(grupo);
                    }
                    if actual.modalidad.is_none() && modalidad.is_some() {
                        actual.modalidad = modalidad;
                    }
                    i += 1;
                    continue;
                }
                if let Some(ref mut m) = materia_actual {
                    m.comisiones.push(comision_actual.take().unwrap());
                }
            }

            comision_actual = Some(Comision::with_details(
                nrc,
                Some(grupo),
                modalidad,
                None,
                Vec::new(),
            ));
            i += 1;
            continue;
        }

        // 4. Inicio de bloque horario: "Miérc 11:00a.m. 1:00p.m. ..."
        if let Some(caps) = re_bloque.captures(trimmed) {
            if let (Some(dia), Some(t_ini), Some(t_fin)) = (
                DiaSemana::desde_str(&caps[1]),
                parsear_hora_siga(&caps[2]),
                parsear_hora_siga(&caps[3]),
            ) {
                if materia_actual.is_none() {
                    materia_actual = Some(Materia::new(
                        "SIN_CODIGO",
                        "Materia sin encabezado",
                        0.0,
                        Vec::new(),
                    ));
                }
                if comision_actual.is_none() {
                    comision_actual = Some(Comision::new("SIN_NRC", None, Vec::new()));
                }

                let mut fragmentos: Vec<String> = Vec::new();
                let mut fechas: Option<String> = None;
                let mut fecha_inicio_pendiente: Option<String> = None;

                let mut procesar_linea_bloque = |linea_frag: &str| -> bool {
                    let f = linea_frag.trim();
                    if f.is_empty() {
                        return false;
                    }

                    if let Some(ref f_ini) = fecha_inicio_pendiente {
                        if let Some(fc) = re_fecha_fin.captures(f) {
                            fechas = Some(format!("{} - {}", f_ini, fc[1].trim()));
                            return true;
                        }
                    }

                    if let Some(fc) = re_fecha_completa.captures(f) {
                        let prefijo = fc[1].trim();
                        if !prefijo.is_empty() {
                            fragmentos.push(prefijo.to_string());
                        }
                        fechas = Some(format!("{} - {}", fc[2].trim(), fc[3].trim()));
                        return true;
                    }

                    if let Some(fi) = re_fecha_inicio.captures(f) {
                        let prefijo = fi[1].trim();
                        if !prefijo.is_empty() {
                            fragmentos.push(prefijo.to_string());
                        }
                        fecha_inicio_pendiente = Some(fi[2].trim().to_string());
                        return false;
                    }

                    fragmentos.push(f.to_string());
                    false
                };

                let mut bloque_completo = false;
                if let Some(resto) = caps.get(4) {
                    bloque_completo = procesar_linea_bloque(resto.as_str());
                }

                let mut j = i + 1;
                while !bloque_completo && j < lineas.len() {
                    let sig = lineas[j].trim();
                    if sig.is_empty() || es_linea_ruido_pagina(sig) {
                        j += 1;
                        continue;
                    }
                    if es_fin_de_tabla_secciones(sig)
                        || re_materia.is_match(sig)
                        || re_seccion.is_match(sig)
                    {
                        break;
                    }
                    if let Some(bcaps) = re_bloque.captures(sig) {
                        if DiaSemana::desde_str(&bcaps[1]).is_some()
                            && parsear_hora_siga(&bcaps[2]).is_some()
                            && parsear_hora_siga(&bcaps[3]).is_some()
                        {
                            break;
                        }
                    }

                    bloque_completo = procesar_linea_bloque(sig);
                    j += 1;
                }

                if fechas.is_none() {
                    if let Some(f_ini) = fecha_inicio_pendiente {
                        fechas = Some(f_ini);
                    }
                }

                let combinado = fragmentos.join(" ");
                let (aula, profesor_bloque) = separar_aula_y_profesor(&combinado);

                if let Some(ref mut com) = comision_actual {
                    if let Some(prof) = profesor_bloque {
                        match com.profesor {
                            None => com.profesor = Some(prof),
                            Some(ref mut existente) if !existente.eq_ignore_ascii_case(&prof) => {
                                if !existente.contains(&prof) {
                                    existente.push_str(" / ");
                                    existente.push_str(&prof);
                                }
                            }
                            _ => {}
                        }
                    }
                    com.bloques
                        .push(BloqueHorario::with_fechas(dia, t_ini, t_fin, aula, fechas));
                }

                i = j;
                continue;
            }
        }

        i += 1;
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

/// Acumula materias y sus comisiones en el catálogo existente sin sobrescribir cursos previos
/// ni duplicar comisiones con el mismo NRC.
pub fn acumular_materias(catalogo: &mut Vec<Materia>, nuevas: Vec<Materia>) {
    for nueva in nuevas {
        if let Some(existente) = catalogo.iter_mut().find(|m| m.codigo == nueva.codigo) {
            for nueva_com in nueva.comisiones {
                if !existente.comisiones.iter().any(|c| c.nrc == nueva_com.nrc) {
                    existente.comisiones.push(nueva_com);
                }
            }
        } else {
            catalogo.push(nueva);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dia_semana_siga_y_abreviaturas() {
        assert_eq!(DiaSemana::desde_str("Lun"), Some(DiaSemana::Lunes));
        assert_eq!(DiaSemana::desde_str("Mart"), Some(DiaSemana::Martes));
        assert_eq!(DiaSemana::desde_str("Miérc"), Some(DiaSemana::Miercoles));
        assert_eq!(DiaSemana::desde_str("Mierc"), Some(DiaSemana::Miercoles));
        assert_eq!(DiaSemana::desde_str("Jue"), Some(DiaSemana::Jueves));
        assert_eq!(DiaSemana::desde_str("V"), Some(DiaSemana::Viernes));
        assert_eq!(DiaSemana::desde_str("Vie"), Some(DiaSemana::Viernes));
        assert_eq!(DiaSemana::desde_str("Sáb"), Some(DiaSemana::Sabado));
    }

    #[test]
    fn test_parsear_hora_siga() {
        assert_eq!(
            parsear_hora_siga("7:00a.m."),
            NaiveTime::from_hms_opt(7, 0, 0)
        );
        assert_eq!(
            parsear_hora_siga("12:00m."),
            NaiveTime::from_hms_opt(12, 0, 0)
        );
        assert_eq!(
            parsear_hora_siga("12:00p.m."),
            NaiveTime::from_hms_opt(12, 0, 0)
        );
        assert_eq!(
            parsear_hora_siga("4:00p.m."),
            NaiveTime::from_hms_opt(16, 0, 0)
        );
    }

    #[test]
    fn test_parsear_analitica_multibloque_mierc_y_v() {
        let muestra = "\
MATFISEI 802144 - ANALÍTICA DE DATOS
Unidades 3.00
Sección Tipo de Entrega Sesión Estado
1-LEC (6317) PRESENCIAL 1 Seleccionar
Días Inicio Fin Aula Profesor Fechas
Miérc 11:00a.m. 1:00p.m.
LABORATORIO
DE
SIMULACION
LUIS ALBERTO
JAIMES
CONTRERAS
25/01/2027 -
02/06/2027
V 7:00a.m. 9:00a.m. AULA G218
LUIS ALBERTO
JAIMES
CONTRERAS
25/01/2027 -
02/06/2027
2-LEC (6318) Tipo de Entrega Sesión Estado Seleccionar
2-LEC (6318) PRESENCIAL 1 Seleccionar
Det
Sección
Descr
Corta Corta 2 Descr Instructor Descripción -
Parte 1
Lun 2:00p.m. 4:00p.m.
LABORATORIO
DE
SIMULACION
ADRIAN ALBERTO
SANTANA
ALFONSO
25/01/2027 -
02/06/2027
Miérc 2:00p.m. 4:00p.m.
LABORATORIO
DE
SIMULACION
ADRIAN ALBERTO
SANTANA
ALFONSO
25/01/2027 -
02/06/2027
";

        let materias = parsear_horarios_unisabana(muestra).expect("Debe parsear Analítica");
        assert_eq!(materias.len(), 1);
        let m = &materias[0];
        assert_eq!(m.codigo, "MATFISEI 802144");
        assert_eq!(m.nombre, "ANALÍTICA DE DATOS");
        assert!((m.creditos - 3.0).abs() < f32::EPSILON);
        assert_eq!(m.comisiones.len(), 2);

        let c1 = &m.comisiones[0];
        assert_eq!(c1.nrc, "6317");
        assert_eq!(c1.grupo.as_deref(), Some("1-LEC"));
        assert_eq!(c1.modalidad.as_deref(), Some("PRESENCIAL"));
        assert_eq!(
            c1.profesor.as_deref(),
            Some("LUIS ALBERTO JAIMES CONTRERAS")
        );
        assert_eq!(c1.bloques.len(), 2);

        assert_eq!(c1.bloques[0].dia, DiaSemana::Miercoles);
        assert_eq!(
            c1.bloques[0].hora_inicio,
            NaiveTime::from_hms_opt(11, 0, 0).unwrap()
        );
        assert_eq!(
            c1.bloques[0].hora_fin,
            NaiveTime::from_hms_opt(13, 0, 0).unwrap()
        );
        assert_eq!(
            c1.bloques[0].aula.as_deref(),
            Some("LABORATORIO DE SIMULACION")
        );
        assert_eq!(
            c1.bloques[0].fechas.as_deref(),
            Some("25/01/2027 - 02/06/2027")
        );

        assert_eq!(c1.bloques[1].dia, DiaSemana::Viernes);
        assert_eq!(
            c1.bloques[1].hora_inicio,
            NaiveTime::from_hms_opt(7, 0, 0).unwrap()
        );
        assert_eq!(
            c1.bloques[1].hora_fin,
            NaiveTime::from_hms_opt(9, 0, 0).unwrap()
        );
        assert_eq!(c1.bloques[1].aula.as_deref(), Some("AULA G218"));

        let c2 = &m.comisiones[1];
        assert_eq!(c2.nrc, "6318");
        assert_eq!(c2.modalidad.as_deref(), Some("PRESENCIAL"));
        assert_eq!(c2.bloques.len(), 2);
        assert_eq!(c2.bloques[0].dia, DiaSemana::Lunes);
        assert_eq!(c2.bloques[1].dia, DiaSemana::Miercoles);
    }

    #[test]
    fn test_parsear_software_metalab_bienestar_y_iot_lab_procesos() {
        let muestra = "\
PROCIND 27524152 - DISEÑO Y ARQUITECTURA DE SOFTWARE
Unidades 4.00
Sección Tipo de Entrega Sesión Estado
1-LEC (6485) PRESENCIAL 1 Seleccionar
Días Inicio Fin Aula Profesor Fechas
Miérc 7:00a.m. 9:00a.m. AULA E208 MIGUEL ALFONSO
VARELA FONSECA
25/01/2027 -
02/06/2027
Mart 7:00a.m. 9:00a.m. Metalab ADP
102
MIGUEL ALFONSO
VARELA FONSECA
25/01/2027 -
02/06/2027
2-LEC (6486) PRESENCIAL 1 Seleccionar
Lun 4:00p.m. 6:00p.m.
AULA
BIENESTAR
204
CESAR AUGUSTO
VEGA
FERNANDEZ
25/01/2027 -
02/06/2027
Miérc 4:00p.m. 6:00p.m.
AULA
BIENESTAR
204
CESAR AUGUSTO
VEGA
FERNANDEZ
25/01/2027 -
02/06/2027
PROCIND 27524151 - INTERNET DE LAS COSAS
Unidades 2.00
1-LEC (6449) PRESENCIAL 1 Seleccionar
Días Inicio Fin Aula Profesor Fechas
Jue 7:00a.m. 10:00a.m. LAB. DE
PROCESOS
ANDRES FELIPE
BELTRAN PULIDO
25/01/2027 -
02/06/2027
";

        let materias = parsear_horarios_unisabana(muestra).expect("Debe parsear Software e IoT");
        assert_eq!(materias.len(), 2);

        let sw = &materias[0];
        assert_eq!(sw.codigo, "PROCIND 27524152");
        assert_eq!(sw.comisiones.len(), 2);
        let sw_c1 = &sw.comisiones[0];
        assert_eq!(sw_c1.bloques.len(), 2);
        assert_eq!(sw_c1.bloques[0].dia, DiaSemana::Miercoles);
        assert_eq!(sw_c1.bloques[0].aula.as_deref(), Some("AULA E208"));
        assert_eq!(sw_c1.bloques[1].dia, DiaSemana::Martes);
        assert_eq!(sw_c1.bloques[1].aula.as_deref(), Some("Metalab ADP 102"));
        assert_eq!(
            sw_c1.profesor.as_deref(),
            Some("MIGUEL ALFONSO VARELA FONSECA")
        );

        let sw_c2 = &sw.comisiones[1];
        assert_eq!(sw_c2.bloques.len(), 2);
        assert_eq!(
            sw_c2.bloques[0].aula.as_deref(),
            Some("AULA BIENESTAR 204")
        );
        assert_eq!(
            sw_c2.profesor.as_deref(),
            Some("CESAR AUGUSTO VEGA FERNANDEZ")
        );

        let iot = &materias[1];
        assert_eq!(iot.codigo, "PROCIND 27524151");
        assert_eq!(
            iot.comisiones[0].bloques[0].aula.as_deref(),
            Some("LAB. DE PROCESOS")
        );
        assert_eq!(
            iot.comisiones[0].profesor.as_deref(),
            Some("ANDRES FELIPE BELTRAN PULIDO")
        );
    }

    #[test]
    fn test_parsear_videojuegos_y_casos_especiales_core() {
        let muestra = "\
INFORM 3918PROVJ - DESARROLLO DE VIDEOJUEGOS
Unidades 2.00
1-LEC (5813) PRESENCIAL 1
Días Inicio Fin Aula Profesor Fechas
Lun 4:00p.m. 6:00p.m. Por Determinar MARIO JESUS
CASTRO ZAFRA
25/01/2027 -
02/06/2027
Ver Todo 1 de 1 Último
Volver a Mi Planificador
CORECURR 578004 - CORE CURRICULUM PERSONA & CULTURA IV: PERSONA Y SU ACTUAR
Unidades 2.00
14-LEC (5637) PRESENCIAL 1 Seleccionar
V 7:00a.m. 9:00a.m. AULA E103 ANGELICA MARIA
NIEVES ROMERO
25/01/2027 -
02/06/2027
24-LEC (5648) PRESENCIAL 1 Seleccionar
Jue 4:00p.m. 6:00p.m. AULA A110 Personal 25/01/2027 -
02/06/2027
29-LEC (5653) PRESENCIAL 1 Seleccionar
V 11:00a.m. 1:00p.m. AULA
ADPORTAS105
JUAN DAVID
ENCISO
CONGOTE
25/01/2027 -
02/06/2027
40-LEC (8329) 1 Seleccionar
Mart 10:00a.m. 12:00p.m. AULA E104
JOSE JULIAN
SUAREZ
RODRIGUEZ
25/01/2027 -
02/06/2027
";

        let materias = parsear_horarios_unisabana(muestra).expect("Debe parsear");
        assert_eq!(materias.len(), 2);

        let vj = &materias[0];
        assert_eq!(
            vj.comisiones[0].profesor.as_deref(),
            Some("MARIO JESUS CASTRO ZAFRA")
        );
        assert_eq!(
            vj.comisiones[0].bloques[0].aula.as_deref(),
            Some("Por Determinar")
        );
        assert_eq!(
            vj.comisiones[0].bloques[0].fechas.as_deref(),
            Some("25/01/2027 - 02/06/2027")
        );

        let core = &materias[1];
        assert_eq!(core.comisiones.len(), 4);
        assert_eq!(
            core.comisiones[0].profesor.as_deref(),
            Some("ANGELICA MARIA NIEVES ROMERO")
        );
        assert_eq!(core.comisiones[0].bloques[0].aula.as_deref(), Some("AULA E103"));
        assert_eq!(core.comisiones[1].profesor.as_deref(), Some("Personal"));
        assert_eq!(core.comisiones[1].bloques[0].aula.as_deref(), Some("AULA A110"));
        assert_eq!(
            core.comisiones[2].bloques[0].aula.as_deref(),
            Some("AULA ADPORTAS105")
        );
        assert_eq!(
            core.comisiones[2].profesor.as_deref(),
            Some("JUAN DAVID ENCISO CONGOTE")
        );
        assert_eq!(core.comisiones[3].modalidad, None);
    }

    #[test]
    fn test_acumular_materias_sin_duplicar_nrc() {
        let mut catalogo = vec![Materia::new(
            "MATFISEI 802144",
            "ANALÍTICA DE DATOS",
            3.0,
            vec![Comision::new("6317", Some("Prof A".into()), vec![])],
        )];

        let nuevas = vec![
            Materia::new(
                "MATFISEI 802144",
                "ANALÍTICA DE DATOS",
                3.0,
                vec![
                    Comision::new("6317", Some("Prof A".into()), vec![]),
                    Comision::new("6318", Some("Prof B".into()), vec![]),
                ],
            ),
            Materia::new(
                "PROCIND 27524151",
                "INTERNET DE LAS COSAS",
                2.0,
                vec![Comision::new("6449", Some("Prof C".into()), vec![])],
            ),
        ];

        acumular_materias(&mut catalogo, nuevas);
        assert_eq!(catalogo.len(), 2);
        assert_eq!(catalogo[0].comisiones.len(), 2);
        assert_eq!(catalogo[1].comisiones.len(), 1);
    }

    #[test]
    fn test_pdfs_reales_samples_si_existen() {
        let casos = [
            ("samples/Analitica.pdf", "MATFISEI 802144", 6usize, 2usize),
            ("samples/Core 4.pdf", "CORECURR 578004", 30usize, 1usize),
            ("samples/Infraestructura TI.pdf", "PROCIND 275903", 3usize, 1usize),
            ("samples/IoT.pdf", "PROCIND 27524151", 3usize, 1usize),
            ("samples/Software.pdf", "PROCIND 27524152", 2usize, 2usize),
            ("samples/videojuegos.pdf", "INFORM 3918PROVJ", 1usize, 1usize),
        ];

        for (ruta, codigo_esperado, min_comisiones, bloques_por_com) in casos {
            let p = Path::new(ruta);
            if p.exists() {
                let texto = extraer_texto_pdf(p).expect(ruta);
                let materias = parsear_horarios_unisabana(&texto).expect(ruta);
                assert_eq!(materias.len(), 1, "Debe parsear 1 materia en {ruta}");
                assert_eq!(materias[0].codigo, codigo_esperado);
                assert!(
                    materias[0].comisiones.len() >= min_comisiones,
                    "{ruta}: esperadas >= {min_comisiones} comisiones, obtenidas {}",
                    materias[0].comisiones.len()
                );
                for com in &materias[0].comisiones {
                    assert_eq!(
                        com.bloques.len(),
                        bloques_por_com,
                        "{ruta} NRC {}: esperados {bloques_por_com} bloques, obtenidos {:?}",
                        com.nrc,
                        com.bloques
                    );
                    assert!(com.profesor.is_some(), "{ruta} NRC {} sin profesor", com.nrc);
                    for b in &com.bloques {
                        assert!(b.aula.is_some(), "{ruta} NRC {} sin aula", com.nrc);
                        assert!(b.fechas.is_some(), "{ruta} NRC {} sin fechas", com.nrc);
                    }
                }
            }
        }
    }
}
