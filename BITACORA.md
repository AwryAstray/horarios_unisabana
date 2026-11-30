# Bitácora de Desarrollo: Planificador de Horarios Unisabana

Este documento es el registro vivo del proyecto. Debe mantenerse actualizado cada vez que se agreguen o modifiquen estructuras, enums, funciones o módulos clave.

---

## 1. Estado Actual de los Módulos

| Módulo | Ruta | Estado | Descripción |
| :--- | :--- | :---: | :--- |
| **lib.rs** | `src/lib.rs` | ✅ Estable | Raíz de la biblioteca del proyecto; expone los módulos internos. |
| **main.rs** | `src/main.rs` | ✅ Estable | Punto de entrada del ejecutable nativo; inicializa la ventana con `eframe::run_native`. |
| **models.rs** | `src/models.rs` | ✅ Estable | Modelos de dominio (`DiaSemana`, `BloqueHorario`, `Comision`, `Materia`, etc.) con serde. |
| **parser.rs** | `src/parser.rs` | 🟡 En evolución | Extracción de texto con `pdf_oxide` y esqueleto base de parseo heurístico. |
| **scheduler.rs** | `src/scheduler.rs` | ✅ Estable | Algoritmo de backtracking para combinaciones sin choque, métricas de huecos y puntuación. |
| **storage.rs** | `src/storage.rs` | ✅ Estable | Persistencia local en archivo JSON (`serde_json`) para modo 100% offline. |
| **ui.rs** | `src/ui.rs` | ✅ Estable | Interfaz gráfica inmediata con `egui`: botón de selección PDF con `rfd`, panel de materias y vista semanal de calendario. |

---

## 2. Nombres Exactos de Structs, Enums y Funciones Clave

Para preservar la coherencia en todo el código fuente, referenciar siempre estos identificadores:

### `src/models.rs`
- **`DiaSemana`** (Enum):
  - Variantes: `Lunes`, `Martes`, `Miercoles`, `Jueves`, `Viernes`, `Sabado`.
  - Constante: `DiaSemana::ALL -> [DiaSemana; 6]`.
  - Métodos: `nombre(&self) -> &'static str`, `abreviatura(&self) -> &'static str`, `indice(&self) -> usize`, `desde_str(s: &str) -> Option<Self>`.
- **`BloqueHorario`** (Struct):
  - Campos: `pub dia: DiaSemana`, `pub hora_inicio: NaiveTime`, `pub hora_fin: NaiveTime`, `pub aula: Option<String>`.
  - Métodos: `new(dia, hora_inicio, hora_fin, aula)`, `choca_con(&self, other: &BloqueHorario) -> bool`, `duracion_minutos(&self) -> u32`.
- **`Comision`** (Struct):
  - Campos: `pub nrc: String`, `pub profesor: Option<String>`, `pub bloques: Vec<BloqueHorario>`.
  - Métodos: `new(nrc, profesor, bloques)`, `choca_con(&self, other: &Comision) -> bool`, `dias(&self) -> BTreeSet<DiaSemana>`.
- **`Materia`** (Struct):
  - Campos: `pub codigo: String`, `pub nombre: String`, `pub creditos: u32`, `pub comisiones: Vec<Comision>`.
  - Métodos: `new(codigo, nombre, creditos, comisiones)`.
- **`CalificacionProfesor`** (Enum):
  - Variantes: `Bueno`, `Neutral`, `Evitar`.
  - Métodos: `etiqueta(&self) -> &'static str`, `puntuacion_base(&self) -> f64`.
- **`PreferenciasHorario`** (Struct):
  - Campos: `pub rango_inicio: Option<NaiveTime>`, `pub rango_fin: Option<NaiveTime>`, `pub dias_libres_deseados: Vec<DiaSemana>`, `pub max_minutos_huecos_deseados: u32`, `pub preferir_sin_huecos: bool`, `pub calificaciones_profesores: HashMap<String, CalificacionProfesor>`.
  - Rasgo: `Default::default()`.

### `src/parser.rs`
- **`ParserError`** (Enum):
  - Variantes: `Pdf(pdf_oxide::Error)`, `Io(std::io::Error)`, `FormatoInvalido(String)`.
- **`extraer_texto_pdf<P: AsRef<Path>>(ruta: P) -> Result<String, ParserError>`**:
  - Abre el documento PDF con `pdf_oxide::PdfDocument`, itera todas sus páginas y extrae el texto completo en memoria.
- **`parsear_horarios_unisabana(texto: &str) -> Result<Vec<Materia>, ParserError>`**:
  - Identifica bloques horarios, días y comisiones a partir de expresiones regulares del texto.

### `src/scheduler.rs`
- **`HorarioPropuesto`** (Struct):
  - Campos: `pub asignaciones: Vec<(String, String, Comision)>`, `pub puntaje: f64`, `pub minutos_hueco_totales: u32`, `pub dias_libres: Vec<DiaSemana>`.
- **`agrupar_bloques_por_dia(comisiones: &[&Comision]) -> BTreeMap<DiaSemana, Vec<BloqueHorario>>`**
- **`hay_choques(comisiones: &[&Comision]) -> bool`**
- **`calcular_huecos_dia(bloques: &[BloqueHorario]) -> u32`**
- **`calcular_huecos_semana(comisiones: &[&Comision]) -> u32`**
- **`calcular_dias_libres(comisiones: &[&Comision]) -> Vec<DiaSemana>`**
- **`puntuar_horario(comisiones: &[&Comision], preferencias: &PreferenciasHorario) -> f64`**
- **`generar_horarios(materias: &[Materia], preferencias: &PreferenciasHorario, max_resultados: usize) -> Vec<HorarioPropuesto>`**

### `src/storage.rs`
- **`HorarioGuardado`** (Struct):
  - Campos: `pub nombre: String`, `pub fecha_creacion: String`, `pub selecciones: Vec<(String, String)>`.
- **`AppStateData`** (Struct):
  - Campos: `pub materias: Vec<Materia>`, `pub preferencias: PreferenciasHorario`, `pub horarios_guardados: Vec<HorarioGuardado>`.
- **`StorageError`** (Enum):
  - Variantes: `Io(io::Error)`, `Json(serde_json::Error)`.
- **`ruta_predeterminada() -> PathBuf`** (Retorna `horarios_unisabana_data.json`)
- **`cargar_datos<P: AsRef<Path>>(ruta: P) -> Result<AppStateData, StorageError>`**
- **`guardar_datos<P: AsRef<Path>>(ruta: P, data: &AppStateData) -> Result<(), StorageError>`**

### `src/ui.rs`
- **`HorariosApp`** (Struct):
  - Campos: `pub materias: Vec<Materia>`, `pub preferencias: PreferenciasHorario`, `pub horarios_propuestos: Vec<HorarioPropuesto>`, `pub horario_seleccionado: usize`, `pub mensaje_estado: String`, `pub error_mensaje: Option<String>`.
  - Métodos: `new(cc: &eframe::CreationContext<'_>) -> Self`, `abrir_archivo_pdf(&mut self)`, `recalcular_horarios(&mut self)`, `persistir_estado(&mut self)`.
  - Implementación: `eframe::App` (`update`).

---

## 3. Historial de Cambios

### [2026-11-30] - Fase 1: Creación del núcleo nativo y arquitectura modular
- **Motivo:** Establecer la base de la aplicación de escritorio nativa para Windows (100% offline) según los requerimientos iniciales.
- **Cambios realizados:**
  1. Configuración de dependencias en `Cargo.toml` (`eframe`, `pdf_oxide`, `regex`, `chrono`, `serde`, `serde_json`, `rfd`).
  2. Implementación de `src/lib.rs` y modularización limpia en `models.rs`, `parser.rs`, `scheduler.rs`, `storage.rs`, `ui.rs`, y `main.rs`.
  3. Definición de modelos de dominio serializables con `serde` y soporte para NaiveTime en `src/models.rs`.
  4. Creación de extractor de texto con `pdf_oxide` en `src/parser.rs` verificado contra el archivo de muestra `samples/videojuegos.pdf`.
  5. Implementación del motor de detección de choques, cálculo de huecos y generador por backtracking con puntuación de preferencias en `src/scheduler.rs`.
  6. Implementación de persistencia local offline JSON en `src/storage.rs`.
  7. Creación de la ventana básica interactiva en `src/ui.rs` con integración de selector de archivos nativo `rfd` y vista de calendario semanal de 6 columnas (Lunes a Sábado).
  8. Añadidas 8 pruebas unitarias superadas al 100% sin warnings ni errores del compilador (`cargo check` y `cargo test`).
  9. Creación y actualización de `GEMINI.md` y `BITACORA.md`.
  10. Creación del archivo `.gitignore` adaptado a proyectos Rust en Windows (omisión de `/target/`, archivos JSON de persistencia en runtime, artefactos de depuración y temporales de SO).
