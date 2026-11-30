use chrono::NaiveTime;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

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
    pub fn desde_str(s: &str) -> Option<Self> {
        let clean = s.trim().to_uppercase();
        if clean.starts_with("LU") || clean == "L" {
            Some(DiaSemana::Lunes)
        } else if clean.starts_with("MAR") || clean == "MA" || clean == "M" {
            Some(DiaSemana::Martes)
        } else if clean.starts_with("MI") || clean.starts_with("MIE") || clean == "X" {
            Some(DiaSemana::Miercoles)
        } else if clean.starts_with("JU") || clean == "J" {
            Some(DiaSemana::Jueves)
        } else if clean.starts_with("VI") || clean == "V" {
            Some(DiaSemana::Viernes)
        } else if clean.starts_with("SA") || clean.starts_with("SÁ") || clean == "S" {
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

/// Representa una comisión, NRC o grupo específico ofertado para una materia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comision {
    pub nrc: String,
    pub profesor: Option<String>,
    pub bloques: Vec<BloqueHorario>,
}

impl Comision {
    pub fn new(nrc: impl Into<String>, profesor: Option<String>, bloques: Vec<BloqueHorario>) -> Self {
        Self {
            nrc: nrc.into(),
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
}

/// Representa una materia o asignatura universitaria con sus comisiones disponibles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Materia {
    pub codigo: String,
    pub nombre: String,
    pub creditos: u32,
    pub comisiones: Vec<Comision>,
}

impl Materia {
    pub fn new(
        codigo: impl Into<String>,
        nombre: impl Into<String>,
        creditos: u32,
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
        }
    }
}
