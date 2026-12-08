use crate::models::{Materia, PreferenciasHorario};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

pub const NOMBRE_CARPETA_DATOS: &str = "HorariosUnisabana";
pub const NOMBRE_ARCHIVO_DATOS: &str = "horarios_unisabana_data.json";

/// Estructura para persistir un horario que el estudiante decidió guardar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HorarioGuardado {
    pub nombre: String,
    pub fecha_creacion: String,
    /// Códigos de materias y sus NRCs seleccionados
    pub selecciones: Vec<(String, String)>,
    /// Nota o comentario opcional del usuario sobre este horario
    #[serde(default)]
    pub nota: String,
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

/// Construye la ruta `<Documentos>/HorariosUnisabana/horarios_unisabana_data.json`
/// con fallback a `<Home>/Documents` o `Documents` si no está disponible `document_dir`.
pub fn resolver_ruta_en_documentos(
    document_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
) -> PathBuf {
    let base_docs = document_dir
        .or_else(|| home_dir.map(|h| h.join("Documents")))
        .unwrap_or_else(|| PathBuf::from("Documents"));
    base_docs
        .join(NOMBRE_CARPETA_DATOS)
        .join(NOMBRE_ARCHIVO_DATOS)
}

/// Ruta predeterminada del archivo JSON local de datos dentro de
/// `Documentos\HorariosUnisabana\horarios_unisabana_data.json`, creando la carpeta si no existe.
pub fn ruta_predeterminada() -> PathBuf {
    let ruta = resolver_ruta_en_documentos(dirs::document_dir(), dirs::home_dir());
    if let Some(parent) = ruta.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    ruta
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

/// Guarda los datos en formato JSON de forma atómica y legible (pretty),
/// creando la carpeta padre si aún no existe.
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

/// Elimina el archivo JSON local de persistencia si existe (limpio ante inexistencia).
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
    fn test_resolver_ruta_en_documentos_y_fallbacks() {
        let docs = PathBuf::from("C:/Users/Estudiante/Documents");
        assert_eq!(
            resolver_ruta_en_documentos(Some(docs.clone()), None),
            docs.join("HorariosUnisabana")
                .join("horarios_unisabana_data.json")
        );

        let home = PathBuf::from("C:/Users/Estudiante");
        assert_eq!(
            resolver_ruta_en_documentos(None, Some(home.clone())),
            home.join("Documents")
                .join("HorariosUnisabana")
                .join("horarios_unisabana_data.json")
        );

        assert_eq!(
            resolver_ruta_en_documentos(None, None),
            PathBuf::from("Documents")
                .join("HorariosUnisabana")
                .join("horarios_unisabana_data.json")
        );
    }

    #[test]
    fn test_guardar_y_cargar_datos() {
        let tmp_dir = env::temp_dir().join("test_unisabana_docs_sim");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let test_file = resolver_ruta_en_documentos(Some(tmp_dir.clone()), None);

        let mut data = AppStateData::default();
        data.materias
            .push(Materia::new("PROG1", "Programación I", 3.0, vec![]));

        guardar_datos(&test_file, &data).expect("Debe crear carpeta y guardar exitosamente");
        assert!(test_file.exists());
        let cargado = cargar_datos(&test_file).expect("Debe cargar exitosamente");

        assert_eq!(cargado.materias.len(), 1);
        assert_eq!(cargado.materias[0].codigo, "PROG1");

        eliminar_datos(&test_file).expect("Debe eliminar archivo");
        assert!(!test_file.exists());
        // Llamar de nuevo cuando ya no existe no debe fallar
        eliminar_datos(&test_file).expect("Debe ser idempotente al borrar");

        let vacio = cargar_datos(&test_file).expect("Debe retornar default tras borrar");
        assert!(vacio.materias.is_empty());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_horario_guardado_nota_y_compatibilidad_json_anterior() {
        let tmp_dir = env::temp_dir();
        let test_file = tmp_dir.join("test_unisabana_nota_compat.json");
        let _ = std::fs::remove_file(&test_file);

        // Simula un JSON anterior sin el campo `nota`
        let json_legacy = r#"{
  "materias": [],
  "preferencias": {
    "rango_inicio": "07:00:00",
    "rango_fin": "19:00:00",
    "dias_libres_deseados": ["Sabado"],
    "max_minutos_huecos_deseados": 120,
    "preferir_sin_huecos": true,
    "calificaciones_profesores": {}
  },
  "horarios_guardados": [
    {
      "nombre": "Horario Legacy",
      "fecha_creacion": "2026-12-04 10:00",
      "selecciones": [["PROG1", "1001"]]
    }
  ]
}"#;
        std::fs::write(&test_file, json_legacy).expect("Debe escribir JSON legacy");

        let mut cargado = cargar_datos(&test_file).expect("Debe cargar JSON legacy sin error");
        assert_eq!(cargado.horarios_guardados.len(), 1);
        assert_eq!(cargado.horarios_guardados[0].nombre, "Horario Legacy");
        assert_eq!(cargado.horarios_guardados[0].nota, "");

        // Edita la nota y persiste nuevamente
        cargado.horarios_guardados[0].nota = "Sin clases los viernes".to_string();
        guardar_datos(&test_file, &cargado).expect("Debe guardar nota actualizada");

        let recargado = cargar_datos(&test_file).expect("Debe recargar con la nota");
        assert_eq!(
            recargado.horarios_guardados[0].nota,
            "Sin clases los viernes"
        );

        let _ = eliminar_datos(&test_file);
    }
}
