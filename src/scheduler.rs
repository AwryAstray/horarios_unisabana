use crate::models::{
    BloqueHorario, Comision, DiaSemana, FiltroVirtual, Materia, PreferenciasHorario,
};
use chrono::NaiveTime;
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

/// Verifica si una comisión cumple con las reglas de exclusión estricta y filtro de modalidad virtual.
pub fn comision_permitida(
    codigo_materia: &str,
    comision: &Comision,
    preferencias: &PreferenciasHorario,
) -> bool {
    if preferencias.materias_excluidas.contains(codigo_materia) {
        return false;
    }
    if preferencias.nrcs_excluidos.contains(&comision.nrc) {
        return false;
    }
    if let Some(ref prof) = comision.profesor {
        if preferencias.es_profesor_excluido(prof) {
            return false;
        }
    }
    match preferencias.filtro_virtual {
        FiltroVirtual::SoloVirtual => {
            if !comision.es_virtual() {
                return false;
            }
        }
        FiltroVirtual::SoloPresencial => {
            if comision.es_virtual() {
                return false;
            }
        }
        FiltroVirtual::SinPreferencia
        | FiltroVirtual::PreferirVirtual
        | FiltroVirtual::PreferirPresencial => {}
    }
    true
}

fn puntuar_comision_individual(
    codigo_materia: &str,
    comision: &Comision,
    preferencias: &PreferenciasHorario,
) -> f64 {
    let mut s = 0.0;
    if preferencias.nrcs_prioritarios.contains(&comision.nrc) {
        s += 60.0;
    }
    if let Some(ref prof) = comision.profesor {
        if preferencias.es_profesor_prioritario(prof) {
            s += 40.0;
        }
        if let Some(cal) = preferencias.calificacion_profesor(prof) {
            s += cal.puntuacion_base();
        }
        if preferencias.es_profesor_evitado_en_materia(codigo_materia, prof) {
            s -= 80.0;
        }
    }
    match preferencias.filtro_virtual {
        FiltroVirtual::PreferirVirtual => {
            if comision.es_virtual() {
                s += 25.0;
            } else {
                s -= 10.0;
            }
        }
        FiltroVirtual::PreferirPresencial => {
            if !comision.es_virtual() {
                s += 25.0;
            } else {
                s -= 10.0;
            }
        }
        _ => {}
    }
    if preferencias.preferir_manana {
        let mediodia = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let una_pm = NaiveTime::from_hms_opt(13, 0, 0).unwrap();
        for b in &comision.bloques {
            if b.hora_fin <= una_pm {
                s += 15.0;
            } else if b.hora_inicio < mediodia {
                s += 4.0;
            } else {
                let min_tarde = (b.hora_inicio - una_pm).num_minutes().max(0) as f64;
                s -= 12.0 + min_tarde * 0.05;
            }
        }
    }
    s
}

/// Evalúa y asigna una puntuación a un horario candidato con base en las preferencias del usuario.
pub fn puntuar_horario(comisiones: &[&Comision], preferencias: &PreferenciasHorario) -> f64 {
    let mut puntaje = 100.0;
    let mapa = agrupar_bloques_por_dia(comisiones);
    let dias_libres = calcular_dias_libres(comisiones);
    let mediodia = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
    let una_pm = NaiveTime::from_hms_opt(13, 0, 0).unwrap();

    // 1. Días libres deseados
    for deseado in &preferencias.dias_libres_deseados {
        if dias_libres.contains(deseado) {
            puntaje += 25.0; // Bonificación por cumplir día libre deseado
        } else {
            puntaje -= 30.0; // Penalización por tener clase en día no deseado
        }
    }

    // 2. Rango horario preferido (inicio y fin) y preferencia por la mañana
    for bloques in mapa.values() {
        for b in bloques {
            if let Some(r_ini) = preferencias.rango_inicio {
                if b.hora_inicio < r_ini {
                    let minutos_antes = (r_ini - b.hora_inicio).num_minutes() as f64;
                    puntaje -= minutos_antes * 0.2;
                }
            }
            if let Some(r_fin) = preferencias.rango_fin {
                if b.hora_fin > r_fin {
                    let minutos_despues = (b.hora_fin - r_fin).num_minutes() as f64;
                    puntaje -= minutos_despues * 0.2;
                }
            }
            if preferencias.preferir_manana {
                if b.hora_fin <= una_pm {
                    puntaje += 15.0;
                } else if b.hora_inicio < mediodia {
                    puntaje += 4.0;
                } else {
                    let min_tarde = (b.hora_inicio - una_pm).num_minutes().max(0) as f64;
                    puntaje -= 12.0 + min_tarde * 0.05;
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

    // 4. Profesores calificados/prioritarios, NRCs prioritarios y modalidad virtual
    for comision in comisiones {
        if preferencias.nrcs_prioritarios.contains(&comision.nrc) {
            puntaje += 60.0;
        }
        if let Some(ref prof) = comision.profesor {
            if let Some(calificacion) = preferencias.calificacion_profesor(prof) {
                puntaje += calificacion.puntuacion_base();
            }
            if preferencias.es_profesor_prioritario(prof) {
                puntaje += 40.0;
            }
        }
        match preferencias.filtro_virtual {
            FiltroVirtual::PreferirVirtual => {
                if comision.es_virtual() {
                    puntaje += 25.0;
                } else {
                    puntaje -= 10.0;
                }
            }
            FiltroVirtual::PreferirPresencial => {
                if !comision.es_virtual() {
                    puntaje += 25.0;
                } else {
                    puntaje -= 10.0;
                }
            }
            _ => {}
        }
    }

    puntaje
}

/// Evalúa un conjunto de pares `(codigo_materia, comision)` incluyendo reglas por materia
/// (prioridad de materia y profesores evitados por materia).
pub fn puntuar_asignaciones(
    asignaciones: &[(&str, &Comision)],
    preferencias: &PreferenciasHorario,
) -> f64 {
    let comisiones: Vec<&Comision> = asignaciones.iter().map(|(_, c)| *c).collect();
    let mut puntaje = puntuar_horario(&comisiones, preferencias);
    let una_pm = NaiveTime::from_hms_opt(13, 0, 0).unwrap();

    for (codigo, comision) in asignaciones {
        if let Some(ref prof) = comision.profesor {
            if preferencias.es_profesor_evitado_en_materia(codigo, prof) {
                puntaje -= 80.0;
            }
        }
        if preferencias.materias_prioritarias.contains(*codigo) {
            puntaje += 15.0;
            let tiene_nrc_o_prof_prio = preferencias.nrcs_prioritarios.contains(&comision.nrc)
                || comision
                    .profesor
                    .as_deref()
                    .is_some_and(|p| preferencias.es_profesor_prioritario(p));
            if tiene_nrc_o_prof_prio {
                puntaje += 10.0;
            }
            if preferencias.preferir_manana
                && !comision.bloques.is_empty()
                && comision.bloques.iter().all(|b| b.hora_fin <= una_pm)
            {
                puntaje += 10.0;
            }
        }
    }

    puntaje
}

/// Genera las combinaciones válidas (sin choques) seleccionando exactamente una comisión
/// por cada materia activa (no excluida), aplicando filtros estrictos y ordenando de mayor a menor puntaje.
pub fn generar_horarios(
    materias: &[Materia],
    preferencias: &PreferenciasHorario,
    max_resultados: usize,
) -> Vec<HorarioPropuesto> {
    if materias.is_empty() || max_resultados == 0 {
        return Vec::new();
    }

    // Filtrar materias activas y sus comisiones permitidas según exclusiones y filtro virtual
    let mut activas: Vec<(usize, &Materia, Vec<&Comision>)> = Vec::new();
    for (orig_idx, m) in materias.iter().enumerate() {
        if preferencias.materias_excluidas.contains(&m.codigo) {
            continue;
        }
        let mut elegibles: Vec<&Comision> = m
            .comisiones
            .iter()
            .filter(|c| comision_permitida(&m.codigo, c, preferencias))
            .collect();
        if elegibles.is_empty() {
            return Vec::new();
        }
        // Ordenar comisiones elegibles por heurística individual descendente para explorar primero las mejores
        elegibles.sort_by(|a, b| {
            let sa = puntuar_comision_individual(&m.codigo, a, preferencias);
            let sb = puntuar_comision_individual(&m.codigo, b, preferencias);
            sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
        });
        activas.push((orig_idx, m, elegibles));
    }

    if activas.is_empty() {
        return Vec::new();
    }

    // Ordenar búsqueda por menor cantidad de opciones primero (MRV) para podar rápido choques
    let mut orden_busqueda: Vec<usize> = (0..activas.len()).collect();
    orden_busqueda.sort_by_key(|&idx| activas[idx].2.len());

    const MAX_HOJAS_EVALUADAS: usize = 100_000;
    let mut resultados: Vec<HorarioPropuesto> = Vec::new();
    let mut elegidas: Vec<Option<&Comision>> = vec![None; activas.len()];
    let mut conteo_por_dia: [u32; 6] = [0; 6];
    let mut hojas_evaluadas: usize = 0;

    #[allow(clippy::too_many_arguments)]
    fn backtrack<'a>(
        activas: &[(usize, &'a Materia, Vec<&'a Comision>)],
        orden_busqueda: &[usize],
        paso: usize,
        elegidas: &mut [Option<&'a Comision>],
        conteo_por_dia: &mut [u32; 6],
        preferencias: &PreferenciasHorario,
        resultados: &mut Vec<HorarioPropuesto>,
        hojas_evaluadas: &mut usize,
        max_hojas: usize,
    ) {
        if *hojas_evaluadas >= max_hojas {
            return;
        }

        if paso == orden_busqueda.len() {
            *hojas_evaluadas += 1;
            let mut comisiones = Vec::with_capacity(activas.len());
            let mut pares_score = Vec::with_capacity(activas.len());
            let mut asignaciones = Vec::with_capacity(activas.len());

            for (i, (_, m, _)) in activas.iter().enumerate() {
                let c = elegidas[i].expect("Todas las materias activas deben tener comisión");
                comisiones.push(c);
                pares_score.push((m.codigo.as_str(), c));
                asignaciones.push((m.nombre.clone(), m.codigo.clone(), c.clone()));
            }

            let puntaje = puntuar_asignaciones(&pares_score, preferencias);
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

        let idx_activa = orden_busqueda[paso];
        let comisiones_cand = &activas[idx_activa].2;

        for &comision in comisiones_cand {
            if *hojas_evaluadas >= max_hojas {
                break;
            }

            // Verificar límite de clases por día antes de comprobar choques
            let mut delta_dia: [u32; 6] = [0; 6];
            for b in &comision.bloques {
                delta_dia[b.dia.indice()] += 1;
            }
            if let Some(max_dia) = preferencias.max_clases_por_dia {
                let mut excede = false;
                for d in 0..6 {
                    if conteo_por_dia[d] + delta_dia[d] > max_dia {
                        excede = true;
                        break;
                    }
                }
                if excede {
                    continue;
                }
            }

            // Verificar choques contra las comisiones ya asignadas
            let mut choca = false;
            for prev_opt in elegidas.iter().flatten() {
                if comision.choca_con(prev_opt) {
                    choca = true;
                    break;
                }
            }
            if choca {
                continue;
            }

            elegidas[idx_activa] = Some(comision);
            for d in 0..6 {
                conteo_por_dia[d] += delta_dia[d];
            }

            backtrack(
                activas,
                orden_busqueda,
                paso + 1,
                elegidas,
                conteo_por_dia,
                preferencias,
                resultados,
                hojas_evaluadas,
                max_hojas,
            );

            for d in 0..6 {
                conteo_por_dia[d] -= delta_dia[d];
            }
            elegidas[idx_activa] = None;
        }
    }

    backtrack(
        &activas,
        &orden_busqueda,
        0,
        &mut elegidas,
        &mut conteo_por_dia,
        preferencias,
        &mut resultados,
        &mut hojas_evaluadas,
        MAX_HOJAS_EVALUADAS,
    );

    // Ordenar de mejor puntaje a peor (y desempatar por menos huecos)
    resultados.sort_by(|a, b| {
        b.puntaje
            .partial_cmp(&a.puntaje)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.minutos_hueco_totales.cmp(&b.minutos_hueco_totales))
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

    #[test]
    fn test_exclusiones_estrictas_materia_nrc_profesor() {
        let m1 = Materia::new(
            "MAT1",
            "Materia Uno",
            3.0,
            vec![
                Comision::new(
                    "101",
                    Some("PROF EXCLUIDO".to_string()),
                    vec![crear_bloque(DiaSemana::Lunes, 7, 0, 9, 0)],
                ),
                Comision::new(
                    "102",
                    Some("PROF BUENO".to_string()),
                    vec![crear_bloque(DiaSemana::Martes, 7, 0, 9, 0)],
                ),
                Comision::new(
                    "103",
                    Some("PROF OTRO".to_string()),
                    vec![crear_bloque(DiaSemana::Jueves, 7, 0, 9, 0)],
                ),
            ],
        );
        let m2 = Materia::new(
            "MAT2",
            "Materia Excluida",
            2.0,
            vec![Comision::new(
                "201",
                Some("PROF X".to_string()),
                vec![crear_bloque(DiaSemana::Viernes, 7, 0, 9, 0)],
            )],
        );

        let mut prefs = PreferenciasHorario::default();
        prefs.materias_excluidas.insert("MAT2".to_string());
        prefs.nrcs_excluidos.insert("103".to_string());
        prefs
            .profesores_excluidos
            .insert("prof excluido".to_string());

        let horarios = generar_horarios(&[m1, m2], &prefs, 10);
        assert_eq!(horarios.len(), 1);
        assert_eq!(horarios[0].asignaciones.len(), 1);
        assert_eq!(horarios[0].asignaciones[0].2.nrc, "102");
    }

    #[test]
    fn test_filtros_manana_virtual_max_dia_y_prioridad() {
        let m1 = Materia::new(
            "CORE",
            "Core IV",
            2.0,
            vec![
                Comision::with_details(
                    "5001",
                    Some("1-LEC".to_string()),
                    Some("PRESENCIAL".to_string()),
                    Some("PROF TARDE".to_string()),
                    vec![crear_bloque(DiaSemana::Martes, 15, 0, 17, 0)],
                ),
                Comision::with_details(
                    "5002",
                    Some("42-LEC".to_string()),
                    Some("VIRTUAL".to_string()),
                    Some("PROF VIRTUAL".to_string()),
                    vec![BloqueHorario::new(
                        DiaSemana::Martes,
                        NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                        NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
                        Some("VIRTUAL".to_string()),
                    )],
                ),
            ],
        );

        let m2 = Materia::new(
            "IOT",
            "IoT",
            2.0,
            vec![
                Comision::new(
                    "6001",
                    Some("PROF EVITADO".to_string()),
                    vec![crear_bloque(DiaSemana::Martes, 7, 0, 9, 0)],
                ),
                Comision::new(
                    "6002",
                    Some("PROF PRIORITARIO".to_string()),
                    vec![crear_bloque(DiaSemana::Jueves, 9, 0, 11, 0)],
                ),
            ],
        );

        let mut prefs = PreferenciasHorario::default();
        prefs.preferir_manana = true;
        prefs.filtro_virtual = FiltroVirtual::SoloVirtual;
        // Con SoloVirtual, m2 (que es presencial) no pasa si no tiene virtual; probemos PreferirVirtual + max 1 por día
        prefs.filtro_virtual = FiltroVirtual::PreferirVirtual;
        prefs.max_clases_por_dia = Some(1);
        prefs.toggle_profesor_evitado_en_materia("IOT", "PROF EVITADO");
        prefs.nrcs_prioritarios.insert("5002".to_string());
        prefs.toggle_profesor_prioritario("PROF PRIORITARIO");

        let horarios = generar_horarios(&[m1, m2], &prefs, 10);
        assert!(!horarios.is_empty());
        // Ningún horario debe tener más de 1 clase el mismo día
        for h in &horarios {
            let coms: Vec<&Comision> = h.asignaciones.iter().map(|(_, _, c)| c).collect();
            for bloques in agrupar_bloques_por_dia(&coms).values() {
                assert!(bloques.len() <= 1);
            }
        }
        // La mejor opción debe elegir 5002 (virtual, mañana, NRC prioritario) y 6002 (jueves, prof prioritario)
        assert_eq!(horarios[0].asignaciones[0].2.nrc, "5002");
        assert_eq!(horarios[0].asignaciones[1].2.nrc, "6002");
    }

    #[test]
    fn test_filtro_solo_virtual_y_solo_presencial() {
        let m1 = Materia::new(
            "CORE",
            "Core IV",
            2.0,
            vec![
                Comision::with_details(
                    "1",
                    None,
                    Some("PRESENCIAL".to_string()),
                    Some("P1".to_string()),
                    vec![crear_bloque(DiaSemana::Lunes, 7, 0, 9, 0)],
                ),
                Comision::with_details(
                    "2",
                    None,
                    Some("VIRTUAL".to_string()),
                    Some("P2".to_string()),
                    vec![crear_bloque(DiaSemana::Martes, 7, 0, 9, 0)],
                ),
            ],
        );

        let mut prefs_v = PreferenciasHorario::default();
        prefs_v.filtro_virtual = FiltroVirtual::SoloVirtual;
        let res_v = generar_horarios(std::slice::from_ref(&m1), &prefs_v, 10);
        assert_eq!(res_v.len(), 1);
        assert_eq!(res_v[0].asignaciones[0].2.nrc, "2");

        let mut prefs_p = PreferenciasHorario::default();
        prefs_p.filtro_virtual = FiltroVirtual::SoloPresencial;
        let res_p = generar_horarios(&[m1], &prefs_p, 10);
        assert_eq!(res_p.len(), 1);
        assert_eq!(res_p[0].asignaciones[0].2.nrc, "1");
    }
}
