use crate::models::{Materia, PreferenciasHorario};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

/// Estructura para persistir un horario que el estudiante decidió guardar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HorarioGuardado {
    pub nombre: String,
    pub fecha_creacion: String,
    /// Códigos de materias y sus NRCs seleccionados
    pub selecciones: Vec<(String, String)>,
}

/// Contenedor raíz de datos persistentes de la aplicación.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppStateData {
    pub materias: Vec<Materia>,
    pub preferencias: PreferenciasHorario,
    pub horarios_guardados: Vec<HorarioGuardado>,
}

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::Io(e) => write!(f, "Error de E/S en almacenamiento: {e}"),
            StorageError::Json(e) => write!(f, "Error de serialización JSON: {e}"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<io::Error> for StorageError {
    fn from(e: io::Error) -> Self {
        StorageError::Io(e)
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(e: serde_json::Error) -> Self {
        StorageError::Json(e)
    }
}

/// Ruta predeterminada del archivo JSON local de datos.
pub fn ruta_predeterminada() -> PathBuf {
    PathBuf::from("horarios_unisabana_data.json")
}

/// Carga los datos desde un archivo JSON. Si no existe, retorna el estado por defecto.
pub fn cargar_datos<P: AsRef<Path>>(ruta: P) -> Result<AppStateData, StorageError> {
    let path = ruta.as_ref();
    if !path.exists() {
        return Ok(AppStateData::default());
    }

    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let data = serde_json::from_reader(reader)?;
    Ok(data)
}

/// Guarda los datos en formato JSON de forma atómica y legible (pretty).
pub fn guardar_datos<P: AsRef<Path>>(ruta: P, data: &AppStateData) -> Result<(), StorageError> {
    let path = ruta.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    serde_json::to_writer_pretty(writer, data)?;
    Ok(())
}

/// Elimina el archivo JSON local de persistencia si existe.
pub fn eliminar_datos<P: AsRef<Path>>(ruta: P) -> Result<(), StorageError> {
    let path = ruta.as_ref();
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_guardar_y_cargar_datos() {
        let tmp_dir = env::temp_dir();
        let test_file = tmp_dir.join("test_unisabana_storage.json");

        let mut data = AppStateData::default();
        data.materias
            .push(Materia::new("PROG1", "Programación I", 3.0, vec![]));

        guardar_datos(&test_file, &data).expect("Debe guardar exitosamente");
        let cargado = cargar_datos(&test_file).expect("Debe cargar exitosamente");

        assert_eq!(cargado.materias.len(), 1);
        assert_eq!(cargado.materias[0].codigo, "PROG1");

        eliminar_datos(&test_file).expect("Debe eliminar archivo");
        assert!(!test_file.exists());
        let vacio = cargar_datos(&test_file).expect("Debe retornar default tras borrar");
        assert!(vacio.materias.is_empty());
    }
}
