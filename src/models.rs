use chrono::NaiveTime;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

/// Normaliza texto de identificación (e.g. nombres de profesores) para comparaciones consistentes.
pub fn normalizar_texto_clave(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

/// Representa un día de la semana lectivo (Lunes a Sábado).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiaSemana {
    Lunes,
    Martes,
    Miercoles,
    Jueves,
    Viernes,
    Sabado,
}

impl DiaSemana {
    pub const ALL: [DiaSemana; 6] = [
        DiaSemana::Lunes,
        DiaSemana::Martes,
        DiaSemana::Miercoles,
        DiaSemana::Jueves,
        DiaSemana::Viernes,
        DiaSemana::Sabado,
    ];

    pub fn nombre(&self) -> &'static str {
        match self {
            DiaSemana::Lunes => "Lunes",
            DiaSemana::Martes => "Martes",
            DiaSemana::Miercoles => "Miércoles",
            DiaSemana::Jueves => "Jueves",
            DiaSemana::Viernes => "Viernes",
            DiaSemana::Sabado => "Sábado",
        }
    }

    pub fn abreviatura(&self) -> &'static str {
        match self {
            DiaSemana::Lunes => "Lun",
            DiaSemana::Martes => "Mar",
            DiaSemana::Miercoles => "Mié",
            DiaSemana::Jueves => "Jue",
            DiaSemana::Viernes => "Vie",
            DiaSemana::Sabado => "Sáb",
        }
    }

    pub fn indice(&self) -> usize {
        match self {
            DiaSemana::Lunes => 0,
            DiaSemana::Martes => 1,
            DiaSemana::Miercoles => 2,
            DiaSemana::Jueves => 3,
            DiaSemana::Viernes => 4,
            DiaSemana::Sabado => 5,
        }
    }

    /// Intenta parsear un texto en español o abreviado al día correspondiente.
    /// Reconoce formatos de SIGA La Sabana como `Lun`, `Mart`, `Miérc`, `Jue`, `V`, `Sáb`.
    pub fn desde_str(s: &str) -> Option<Self> {
        let clean = s.trim().trim_end_matches('.').to_uppercase();
        if clean.starts_with("LU") || clean == "L" {
            Some(DiaSemana::Lunes)
        } else if clean.starts_with("MAR") || clean == "MA" || clean == "M" {
            Some(DiaSemana::Martes)
        } else if clean.starts_with("MIÉ")
            || clean.starts_with("MIE")
            || clean.starts_with("MI")
            || clean == "X"
        {
            Some(DiaSemana::Miercoles)
        } else if clean.starts_with("JU") || clean == "J" {
            Some(DiaSemana::Jueves)
        } else if clean.starts_with("VI") || clean == "V" {
            Some(DiaSemana::Viernes)
        } else if clean.starts_with("SÁ") || clean.starts_with("SA") || clean == "S" {
            Some(DiaSemana::Sabado)
        } else {
            None
        }
    }
}

impl fmt::Display for DiaSemana {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.nombre())
    }
}

/// Representa una sesión horaria específica dentro de la semana.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BloqueHorario {
    pub dia: DiaSemana,
    pub hora_inicio: NaiveTime,
    pub hora_fin: NaiveTime,
    pub aula: Option<String>,
    #[serde(default)]
    pub fechas: Option<String>,
}

impl BloqueHorario {
    pub fn new(
        dia: DiaSemana,
        hora_inicio: NaiveTime,
        hora_fin: NaiveTime,
        aula: Option<String>,
    ) -> Self {
        Self {
            dia,
            hora_inicio,
            hora_fin,
            aula,
            fechas: None,
        }
    }

    pub fn with_fechas(
        dia: DiaSemana,
        hora_inicio: NaiveTime,
        hora_fin: NaiveTime,
        aula: Option<String>,
        fechas: Option<String>,
    ) -> Self {
        Self {
            dia,
            hora_inicio,
            hora_fin,
            aula,
            fechas,
        }
    }

    /// Determina si dos bloques coinciden en el mismo día y se solapan en tiempo.
    pub fn choca_con(&self, other: &BloqueHorario) -> bool {
        if self.dia != other.dia {
            return false;
        }
        // Choque si: inicio_a < fin_b && inicio_b < fin_a
        self.hora_inicio < other.hora_fin && other.hora_inicio < self.hora_fin
    }

    /// Calcula la duración del bloque en minutos.
    pub fn duracion_minutos(&self) -> u32 {
        let diff = self.hora_fin - self.hora_inicio;
        diff.num_minutes().max(0) as u32
    }
}

/// Representa una comisión, sección o NRC específico ofertado para una materia en SIGA.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comision {
    /// Número o código NRC (ej. "5813")
    pub nrc: String,
    /// Identificador del grupo o sección (ej. "1-LEC")
    #[serde(default)]
    pub grupo: Option<String>,
    /// Modalidad de entrega (ej. "PRESENCIAL", "VIRTUAL")
    #[serde(default)]
    pub modalidad: Option<String>,
    /// Nombre completo del docente
    pub profesor: Option<String>,
    /// Lista de bloques horarios asignados a la sección
    pub bloques: Vec<BloqueHorario>,
}

impl Comision {
    pub fn new(
        nrc: impl Into<String>,
        profesor: Option<String>,
        bloques: Vec<BloqueHorario>,
    ) -> Self {
        Self {
            nrc: nrc.into(),
            grupo: None,
            modalidad: None,
            profesor,
            bloques,
        }
    }

    pub fn with_details(
        nrc: impl Into<String>,
        grupo: Option<String>,
        modalidad: Option<String>,
        profesor: Option<String>,
        bloques: Vec<BloqueHorario>,
    ) -> Self {
        Self {
            nrc: nrc.into(),
            grupo,
            modalidad,
            profesor,
            bloques,
        }
    }

    /// Verifica si esta comisión tiene conflicto de horario consigo misma o con otra comisión.
    pub fn choca_con(&self, other: &Comision) -> bool {
        for b1 in &self.bloques {
            for b2 in &other.bloques {
                if b1.choca_con(b2) {
                    return true;
                }
            }
        }
        false
    }

    /// Obtiene el conjunto ordenado de días en los que tiene clases.
    pub fn dias(&self) -> BTreeSet<DiaSemana> {
        self.bloques.iter().map(|b| b.dia).collect()
    }

    /// Indica si la comisión corresponde a modalidad `VIRTUAL`.
    pub fn es_virtual(&self) -> bool {
        if let Some(ref mod_str) = self.modalidad {
            if mod_str.to_uppercase().contains("VIRTUAL") {
                return true;
            }
        }
        !self.bloques.is_empty()
            && self.bloques.iter().all(|b| {
                b.aula
                    .as_deref()
                    .is_some_and(|a| a.trim().eq_ignore_ascii_case("VIRTUAL"))
            })
    }
}

/// Representa una materia o curso de la Universidad de La Sabana con sus comisiones disponibles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Materia {
    pub codigo: String,
    pub nombre: String,
    pub creditos: f32,
    pub comisiones: Vec<Comision>,
}

impl Materia {
    pub fn new(
        codigo: impl Into<String>,
        nombre: impl Into<String>,
        creditos: f32,
        comisiones: Vec<Comision>,
    ) -> Self {
        Self {
            codigo: codigo.into(),
            nombre: nombre.into(),
            creditos,
            comisiones,
        }
    }
}

/// Nivel de afinidad / preferencia asignado a un profesor por el estudiante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CalificacionProfesor {
    Bueno,
    Neutral,
    Evitar,
}

impl CalificacionProfesor {
    pub fn etiqueta(&self) -> &'static str {
        match self {
            CalificacionProfesor::Bueno => "Bueno (+)",
            CalificacionProfesor::Neutral => "Neutral",
            CalificacionProfesor::Evitar => "Evitar (-)",
        }
    }

    pub fn puntuacion_base(&self) -> f64 {
        match self {
            CalificacionProfesor::Bueno => 20.0,
            CalificacionProfesor::Neutral => 0.0,
            CalificacionProfesor::Evitar => -50.0,
        }
    }
}

/// Criterio sobre clases en modalidad `VIRTUAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FiltroVirtual {
    #[default]
    SinPreferencia,
    PreferirVirtual,
    PreferirPresencial,
    SoloVirtual,
    SoloPresencial,
}

impl FiltroVirtual {
    pub const ALL: [FiltroVirtual; 5] = [
        FiltroVirtual::SinPreferencia,
        FiltroVirtual::PreferirVirtual,
        FiltroVirtual::PreferirPresencial,
        FiltroVirtual::SoloVirtual,
        FiltroVirtual::SoloPresencial,
    ];

    pub fn etiqueta(&self) -> &'static str {
        match self {
            FiltroVirtual::SinPreferencia => "Sin preferencia",
            FiltroVirtual::PreferirVirtual => "Preferir VIRTUAL",
            FiltroVirtual::PreferirPresencial => "Preferir PRESENCIAL",
            FiltroVirtual::SoloVirtual => "Solo VIRTUAL",
            FiltroVirtual::SoloPresencial => "Solo PRESENCIAL",
        }
    }
}

/// Preferencias del estudiante para filtrar y puntuar horarios generados.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreferenciasHorario {
    /// Hora más temprana deseada para ingresar a clase (e.g. 07:00).
    pub rango_inicio: Option<NaiveTime>,
    /// Hora más tardía deseada para salir de clase (e.g. 19:00).
    pub rango_fin: Option<NaiveTime>,
    /// Días en los que se prefiere no tener clases (e.g. Viernes, Sábado).
    pub dias_libres_deseados: Vec<DiaSemana>,
    /// Número máximo de minutos de huecos diarios deseados.
    pub max_minutos_huecos_deseados: u32,
    /// Priorizar horarios continuos sin huecos.
    pub preferir_sin_huecos: bool,
    /// Calificaciones o notas asignadas a profesores por nombre.
    pub calificaciones_profesores: HashMap<String, CalificacionProfesor>,
    /// Preferir clases en la jornada de la mañana (fin <= 13:00).
    #[serde(default)]
    pub preferir_manana: bool,
    /// Preferencia o filtro estricto sobre clases `VIRTUAL`.
    #[serde(default)]
    pub filtro_virtual: FiltroVirtual,
    /// Límite máximo estricto de clases/bloques permitidos en un mismo día.
    #[serde(default)]
    pub max_clases_por_dia: Option<u32>,
    /// Códigos de materias excluidas estrictamente de la generación.
    #[serde(default)]
    pub materias_excluidas: BTreeSet<String>,
    /// Códigos de materias marcadas con prioridad.
    #[serde(default)]
    pub materias_prioritarias: BTreeSet<String>,
    /// NRCs excluidos estrictamente (nunca incluir en horarios).
    #[serde(default)]
    pub nrcs_excluidos: BTreeSet<String>,
    /// NRCs marcados con prioridad.
    #[serde(default)]
    pub nrcs_prioritarios: BTreeSet<String>,
    /// Profesores excluidos estrictamente (nunca incluir en horarios).
    #[serde(default)]
    pub profesores_excluidos: BTreeSet<String>,
    /// Profesores marcados con prioridad.
    #[serde(default)]
    pub profesores_prioritarios: BTreeSet<String>,
    /// Profesores a evitar por materia (`codigo_materia -> conjunto de nombres`).
    #[serde(default)]
    pub profesores_evitados_por_materia: HashMap<String, BTreeSet<String>>,
}

impl PreferenciasHorario {
    pub fn es_profesor_excluido(&self, profesor: &str) -> bool {
        let clave = normalizar_texto_clave(profesor);
        self.profesores_excluidos
            .iter()
            .any(|p| normalizar_texto_clave(p) == clave)
    }

    pub fn es_profesor_prioritario(&self, profesor: &str) -> bool {
        let clave = normalizar_texto_clave(profesor);
        self.profesores_prioritarios
            .iter()
            .any(|p| normalizar_texto_clave(p) == clave)
    }

    pub fn es_profesor_evitado_en_materia(&self, codigo_materia: &str, profesor: &str) -> bool {
        let clave = normalizar_texto_clave(profesor);
        self.profesores_evitados_por_materia
            .get(codigo_materia)
            .is_some_and(|set| set.iter().any(|p| normalizar_texto_clave(p) == clave))
    }

    pub fn calificacion_profesor(&self, profesor: &str) -> Option<CalificacionProfesor> {
        if let Some(cal) = self.calificaciones_profesores.get(profesor) {
            return Some(*cal);
        }
        let clave = normalizar_texto_clave(profesor);
        self.calificaciones_profesores
            .iter()
            .find(|(k, _)| normalizar_texto_clave(k) == clave)
            .map(|(_, v)| *v)
    }

    pub fn toggle_profesor_excluido(&mut self, profesor: &str) {
        let clave = normalizar_texto_clave(profesor);
        if let Some(existing) = self
            .profesores_excluidos
            .iter()
            .find(|p| normalizar_texto_clave(p) == clave)
            .cloned()
        {
            self.profesores_excluidos.remove(&existing);
        } else {
            self.profesores_excluidos.insert(clave);
        }
    }

    pub fn toggle_profesor_prioritario(&mut self, profesor: &str) {
        let clave = normalizar_texto_clave(profesor);
        if let Some(existing) = self
            .profesores_prioritarios
            .iter()
            .find(|p| normalizar_texto_clave(p) == clave)
            .cloned()
        {
            self.profesores_prioritarios.remove(&existing);
        } else {
            self.profesores_prioritarios.insert(clave);
        }
    }

    pub fn toggle_profesor_evitado_en_materia(&mut self, codigo_materia: &str, profesor: &str) {
        let clave = normalizar_texto_clave(profesor);
        let entry = self
            .profesores_evitados_por_materia
            .entry(codigo_materia.to_string())
            .or_default();
        if let Some(existing) = entry
            .iter()
            .find(|p| normalizar_texto_clave(p) == clave)
            .cloned()
        {
            entry.remove(&existing);
            if entry.is_empty() {
                self.profesores_evitados_por_materia.remove(codigo_materia);
            }
        } else {
            entry.insert(clave);
        }
    }
}

impl Default for PreferenciasHorario {
    fn default() -> Self {
        Self {
            rango_inicio: NaiveTime::from_hms_opt(7, 0, 0),
            rango_fin: NaiveTime::from_hms_opt(19, 0, 0),
            dias_libres_deseados: vec![DiaSemana::Sabado],
            max_minutos_huecos_deseados: 120,
            preferir_sin_huecos: true,
            calificaciones_profesores: HashMap::new(),
            preferir_manana: false,
            filtro_virtual: FiltroVirtual::SinPreferencia,
            max_clases_por_dia: None,
            materias_excluidas: BTreeSet::new(),
            materias_prioritarias: BTreeSet::new(),
            nrcs_excluidos: BTreeSet::new(),
            nrcs_prioritarios: BTreeSet::new(),
            profesores_excluidos: BTreeSet::new(),
            profesores_prioritarios: BTreeSet::new(),
            profesores_evitados_por_materia: HashMap::new(),
        }
    }
}
