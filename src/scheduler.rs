use crate::models::{BloqueHorario, Comision, DiaSemana, Materia, PreferenciasHorario};
use std::collections::{BTreeMap, BTreeSet};

/// Representa una combinación válida de comisiones (un horario completo).
#[derive(Debug, Clone, PartialEq)]
pub struct HorarioPropuesto {
    /// Lista de pares (nombre_materia, codigo_materia, comision)
    pub asignaciones: Vec<(String, String, Comision)>,
    /// Puntuación calculada según las preferencias del estudiante (más alta = mejor)
    pub puntaje: f64,
    /// Total de minutos de huecos entre clases durante toda la semana
    pub minutos_hueco_totales: u32,
    /// Días libres efectivos (sin ninguna clase asignada)
    pub dias_libres: Vec<DiaSemana>,
}

/// Extrae todos los bloques agrupados por día de una lista de comisiones.
pub fn agrupar_bloques_por_dia(
    comisiones: &[&Comision],
) -> BTreeMap<DiaSemana, Vec<BloqueHorario>> {
    let mut mapa: BTreeMap<DiaSemana, Vec<BloqueHorario>> = BTreeMap::new();
    for comision in comisiones {
        for bloque in &comision.bloques {
            mapa.entry(bloque.dia).or_default().push(bloque.clone());
        }
    }
    // Ordenar los bloques de cada día por hora de inicio
    for bloques in mapa.values_mut() {
        bloques.sort_by_key(|b| b.hora_inicio);
    }
    mapa
}

/// Determina si hay solapamiento (choque) entre alguna de las comisiones del grupo.
pub fn hay_choques(comisiones: &[&Comision]) -> bool {
    let mapa = agrupar_bloques_por_dia(comisiones);
    for bloques in mapa.values() {
        for i in 0..bloques.len() {
            for j in (i + 1)..bloques.len() {
                if bloques[i].choca_con(&bloques[j]) {
                    return true;
                }
            }
        }
    }
    false
}

/// Calcula el total de minutos de huecos (tiempo libre entre clases) para una lista de bloques en un día.
/// Se asume que los bloques ya corresponden al mismo día y están ordenados por `hora_inicio`.
pub fn calcular_huecos_dia(bloques: &[BloqueHorario]) -> u32 {
    if bloques.len() < 2 {
        return 0;
    }

    let mut minutos = 0u32;
    for i in 0..(bloques.len() - 1) {
        let fin_actual = bloques[i].hora_fin;
        let inicio_sig = bloques[i + 1].hora_inicio;
        if inicio_sig > fin_actual {
            let diff = inicio_sig - fin_actual;
            minutos += diff.num_minutes().max(0) as u32;
        }
    }
    minutos
}

/// Calcula el total semanal de minutos de huecos para un conjunto de comisiones.
pub fn calcular_huecos_semana(comisiones: &[&Comision]) -> u32 {
    let mapa = agrupar_bloques_por_dia(comisiones);
    let mut total = 0;
    for bloques in mapa.values() {
        total += calcular_huecos_dia(bloques);
    }
    total
}

/// Identifica los días lectivos de la semana (Lunes a Sábado) en los que no hay ninguna clase.
pub fn calcular_dias_libres(comisiones: &[&Comision]) -> Vec<DiaSemana> {
    let dias_ocupados: BTreeSet<DiaSemana> = comisiones
        .iter()
        .flat_map(|c| c.bloques.iter().map(|b| b.dia))
        .collect();

    DiaSemana::ALL
        .iter()
        .copied()
        .filter(|dia| !dias_ocupados.contains(dia))
        .collect()
}

/// Evalúa y asigna una puntuación a un horario candidato con base en las preferencias del usuario.
pub fn puntuar_horario(comisiones: &[&Comision], preferencias: &PreferenciasHorario) -> f64 {
    let mut puntaje = 100.0;
    let mapa = agrupar_bloques_por_dia(comisiones);
    let dias_libres = calcular_dias_libres(comisiones);

    // 1. Días libres deseados
    for deseado in &preferencias.dias_libres_deseados {
        if dias_libres.contains(deseado) {
            puntaje += 25.0; // Bonificación por cumplir día libre deseado
        } else {
            puntaje -= 30.0; // Penalización por tener clase en día no deseado
        }
    }

    // 2. Rango horario preferido (inicio y fin)
    for bloques in mapa.values() {
        for b in bloques {
            if let Some(r_ini) = preferencias.rango_inicio {
                if b.hora_inicio < r_ini {
                    let minutos_antes = (r_ini - b.hora_inicio).num_minutes() as f64;
                    puntaje -= minutos_antes * 0.2; // Leve penalización por clase demasiado temprana
                }
            }
            if let Some(r_fin) = preferencias.rango_fin {
                if b.hora_fin > r_fin {
                    let minutos_despues = (b.hora_fin - r_fin).num_minutes() as f64;
                    puntaje -= minutos_despues * 0.2; // Leve penalización por clase nocturna
                }
            }
        }
    }

    // 3. Penalización por huecos
    let huecos = calcular_huecos_semana(comisiones);
    if preferencias.preferir_sin_huecos {
        puntaje -= (huecos as f64) * 0.15;
    } else if huecos > preferencias.max_minutos_huecos_deseados {
        let exceso = huecos - preferencias.max_minutos_huecos_deseados;
        puntaje -= (exceso as f64) * 0.1;
    }

    // 4. Profesores calificados
    for comision in comisiones {
        if let Some(ref prof) = comision.profesor {
            if let Some(calificacion) = preferencias.calificaciones_profesores.get(prof) {
                puntaje += calificacion.puntuacion_base();
            }
        }
    }

    puntaje
}

/// Genera todas las combinaciones válidas (sin choques) seleccionando una comisión por materia,
/// y las devuelve ordenadas de mayor a menor puntuación.
pub fn generar_horarios(
    materias: &[Materia],
    preferencias: &PreferenciasHorario,
    max_resultados: usize,
) -> Vec<HorarioPropuesto> {
    if materias.is_empty() {
        return Vec::new();
    }

    let mut resultados = Vec::new();
    let mut actual: Vec<usize> = Vec::new();

    fn backtrack(
        materias: &[Materia],
        idx_materia: usize,
        seleccion_actual: &mut Vec<usize>,
        preferencias: &PreferenciasHorario,
        resultados: &mut Vec<HorarioPropuesto>,
    ) {
        if idx_materia == materias.len() {
            // Se completó una combinación completa de materias
            let mut comisiones = Vec::with_capacity(materias.len());
            let mut asignaciones = Vec::with_capacity(materias.len());

            for (m_idx, &c_idx) in seleccion_actual.iter().enumerate() {
                let m = &materias[m_idx];
                let c = &m.comisiones[c_idx];
                comisiones.push(c);
                asignaciones.push((m.nombre.clone(), m.codigo.clone(), c.clone()));
            }

            let puntaje = puntuar_horario(&comisiones, preferencias);
            let minutos_hueco_totales = calcular_huecos_semana(&comisiones);
            let dias_libres = calcular_dias_libres(&comisiones);

            resultados.push(HorarioPropuesto {
                asignaciones,
                puntaje,
                minutos_hueco_totales,
                dias_libres,
            });
            return;
        }

        let materia = &materias[idx_materia];
        for (c_idx, comision) in materia.comisiones.iter().enumerate() {
            // Verificar choque con las comisiones ya seleccionadas previamente
            let mut choca = false;
            for (prev_m_idx, &prev_c_idx) in seleccion_actual.iter().enumerate() {
                let prev_comision = &materias[prev_m_idx].comisiones[prev_c_idx];
                if comision.choca_con(prev_comision) {
                    choca = true;
                    break;
                }
            }

            if !choca {
                seleccion_actual.push(c_idx);
                backtrack(
                    materias,
                    idx_materia + 1,
                    seleccion_actual,
                    preferencias,
                    resultados,
                );
                seleccion_actual.pop();
            }
        }
    }

    backtrack(materias, 0, &mut actual, preferencias, &mut resultados);

    // Ordenar de mejor puntaje a peor
    resultados.sort_by(|a, b| {
        b.puntaje
            .partial_cmp(&a.puntaje)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if resultados.len() > max_resultados {
        resultados.truncate(max_resultados);
    }

    resultados
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveTime;

    fn crear_bloque(dia: DiaSemana, h1: u32, m1: u32, h2: u32, m2: u32) -> BloqueHorario {
        BloqueHorario::new(
            dia,
            NaiveTime::from_hms_opt(h1, m1, 0).unwrap(),
            NaiveTime::from_hms_opt(h2, m2, 0).unwrap(),
            Some("Aula 101".to_string()),
        )
    }

    #[test]
    fn test_bloques_sin_choque_diferente_dia() {
        let b1 = crear_bloque(DiaSemana::Lunes, 7, 0, 9, 0);
        let b2 = crear_bloque(DiaSemana::Martes, 7, 0, 9, 0);
        assert!(!b1.choca_con(&b2));
    }

    #[test]
    fn test_bloques_sin_choque_consecutivos() {
        let b1 = crear_bloque(DiaSemana::Lunes, 7, 0, 9, 0);
        let b2 = crear_bloque(DiaSemana::Lunes, 9, 0, 11, 0);
        assert!(!b1.choca_con(&b2));
        assert!(!b2.choca_con(&b1));
    }

    #[test]
    fn test_bloques_con_choque_solapados() {
        let b1 = crear_bloque(DiaSemana::Lunes, 8, 0, 10, 0);
        let b2 = crear_bloque(DiaSemana::Lunes, 9, 0, 11, 0);
        assert!(b1.choca_con(&b2));
        assert!(b2.choca_con(&b1));
    }

    #[test]
    fn test_bloques_con_choque_contenido() {
        let b1 = crear_bloque(DiaSemana::Miercoles, 7, 0, 11, 0);
        let b2 = crear_bloque(DiaSemana::Miercoles, 8, 0, 10, 0);
        assert!(b1.choca_con(&b2));
        assert!(b2.choca_con(&b1));
    }

    #[test]
    fn test_calcular_huecos_dia() {
        let b1 = crear_bloque(DiaSemana::Lunes, 7, 0, 9, 0);
        let b2 = crear_bloque(DiaSemana::Lunes, 11, 0, 13, 0);
        let hueco = calcular_huecos_dia(&[b1, b2]);
        assert_eq!(hueco, 120); // De 09:00 a 11:00 son 2 horas = 120 minutos
    }

    #[test]
    fn test_generar_horarios_sin_conflicto() {
        let c1_m1 = Comision::new(
            "NRC1",
            Some("Prof. Uno".to_string()),
            vec![crear_bloque(DiaSemana::Lunes, 7, 0, 9, 0)],
        );
        let c2_m1 = Comision::new(
            "NRC2",
            Some("Prof. Dos".to_string()),
            vec![crear_bloque(DiaSemana::Lunes, 9, 0, 11, 0)],
        );
        let m1 = Materia::new("MAT1", "Cálculo I", 3.0, vec![c1_m1, c2_m1]);

        let c1_m2 = Comision::new(
            "NRC3",
            Some("Prof. Tres".to_string()),
            vec![crear_bloque(DiaSemana::Lunes, 7, 30, 9, 30)], // Choca con c1_m1 y c2_m1
        );
        let c2_m2 = Comision::new(
            "NRC4",
            Some("Prof. Cuatro".to_string()),
            vec![crear_bloque(DiaSemana::Martes, 7, 0, 9, 0)], // No choca
        );
        let m2 = Materia::new("MAT2", "Álgebra Lineal", 3.0, vec![c1_m2, c2_m2]);

        let prefs = PreferenciasHorario::default();
        let horarios = generar_horarios(&[m1, m2], &prefs, 10);

        // Debería generar combinaciones válidas que no choquen
        assert!(!horarios.is_empty());
        for h in &horarios {
            assert_eq!(h.asignaciones.len(), 2);
            let coms: Vec<&Comision> = h.asignaciones.iter().map(|(_, _, c)| c).collect();
            assert!(!hay_choques(&coms));
        }
    }
}
