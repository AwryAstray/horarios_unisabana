# Bitácora de Desarrollo: Planificador de Horarios Unisabana

Este documento es el registro vivo del proyecto. Debe mantenerse actualizado cada vez que se agreguen o modifiquen estructuras, enums, funciones o módulos clave.

---

## 1. Estado Actual de los Módulos

| Módulo | Ruta | Estado | Descripción |
| :--- | :--- | :---: | :--- |
| **lib.rs** | `src/lib.rs` | ✅ Estable | Raíz de la biblioteca del proyecto; expone los módulos internos. |
| **main.rs** | `src/main.rs` | ✅ Estable | Punto de entrada del ejecutable nativo; inicializa la ventana con `eframe::run_native` y configura fuentes. |
| **fonts.rs** | `src/fonts.rs` | ✅ Estable | Carga offline de tipografías Inter estáticas (`Inter_18pt-Regular.ttf` e `Inter_18pt-Bold.ttf`) mediante `include_bytes!`. |
| **models.rs** | `src/models.rs` | ✅ Estable | Modelos de dominio (`DiaSemana`, `BloqueHorario`, `Comision`, `Materia`, etc.) adaptados a SIGA con soporte de créditos en `f32`, detalles de sección (grupo, modalidad), fechas en bloques y abreviaturas `Miérc`/`V`. |
| **parser.rs** | `src/parser.rs` | ✅ Estable | Parser para SIGA Académico (PeopleSoft): reconstrucción multilínea de aulas, docentes y rangos de fechas, conservación de múltiples bloques por `Comision`, `parsear_hora_siga`, `acumular_materias` sin duplicar NRCs y pruebas unitarias con muestras reales. |
| **scheduler.rs** | `src/scheduler.rs` | ✅ Estable | Algoritmo de backtracking para combinaciones sin choque, métricas de huecos y puntuación. |
| **storage.rs** | `src/storage.rs` | ✅ Estable | Persistencia local en archivo JSON (`serde_json`) para modo 100% offline. |
| **ui.rs** | `src/ui.rs` | ✅ Estable | Interfaz gráfica inmediata con `egui`: tipografía Inter nativa, botón de selección PDF con `rfd`, panel de materias y vista semanal de calendario mostrando salones y rangos de fechas. |

---

## 2. Nombres Exactos de Structs, Enums y Funciones Clave

Para preservar la coherencia en todo el código fuente, referenciar siempre estos identificadores:

### `src/fonts.rs`
- **`INTER_BOLD_FAMILY`** (Constante): `&str = "InterBold"`
- **`configurar_fuentes(ctx: &egui::Context)`**:
  - Registra `Inter-Regular` al frente de `FontFamily::Proportional` como tipografía predeterminada para toda la interfaz.
  - Registra `Inter-Bold` dentro de la familia personalizada `FontFamily::Name("InterBold".into())` para encabezados y títulos destacados.

### `src/models.rs`
- **`DiaSemana`** (Enum):
  - Variantes: `Lunes`, `Martes`, `Miercoles`, `Jueves`, `Viernes`, `Sabado`.
  - Constante: `DiaSemana::ALL -> [DiaSemana; 6]`.
  - Métodos: `nombre(&self) -> &'static str`, `abreviatura(&self) -> &'static str`, `indice(&self) -> usize`, `desde_str(s: &str) -> Option<Self>` (reconoce abreviaturas SIGA como `Lun`, `Mart`, `Miérc`, `Jue`, `V`, `Sáb`).
- **`BloqueHorario`** (Struct):
  - Campos: `pub dia: DiaSemana`, `pub hora_inicio: NaiveTime`, `pub hora_fin: NaiveTime`, `pub aula: Option<String>`, `pub fechas: Option<String>`.
  - Métodos: `new(dia, hora_inicio, hora_fin, aula)`, `with_fechas(dia, hora_inicio, hora_fin, aula, fechas)`, `choca_con(&self, other: &BloqueHorario) -> bool`, `duracion_minutos(&self) -> u32`.
- **`Comision`** (Struct):
  - Campos: `pub nrc: String`, `pub grupo: Option<String>`, `pub modalidad: Option<String>`, `pub profesor: Option<String>`, `pub bloques: Vec<BloqueHorario>`.
  - Métodos: `new(nrc, profesor, bloques)`, `with_details(nrc, grupo, modalidad, profesor, bloques)`, `choca_con(&self, other: &Comision) -> bool`, `dias(&self) -> BTreeSet<DiaSemana>`.
- **`Materia`** (Struct):
  - Campos: `pub codigo: String`, `pub nombre: String`, `pub creditos: f32`, `pub comisiones: Vec<Comision>`.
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
- **`extraer_texto_pdf<P: AsRef<Path>>(ruta: P) -> Result<String, ParserError>`**
- **`parsear_hora_siga(s: &str) -> Option<NaiveTime>`**:
  - Convierte horas de PeopleSoft SIGA (`4:00p.m.`, `10:30a.m.`, `12:00m.`, etc.) a `chrono::NaiveTime`.
- **`parsear_horarios_unisabana(texto: &str) -> Result<Vec<Materia>, ParserError>`**:
  - Extrae materias con código y nombre, unidades/créditos (`f32`), secciones con grupo/NRC/modalidad sin duplicar filas de resumen, y conserva todos los bloques horarios de cada `Comision` con aula, profesor y rango de fechas reconstruidos desde múltiples líneas.
- **`acumular_materias(catalogo: &mut Vec<Materia>, nuevas: Vec<Materia>)`**:
  - Acumula materias y comisiones sin duplicar entradas existentes ni sobrescribir las cargadas previamente.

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

### [2026-12-04] - Fase 4: Corrección de compilación y parser SIGA real multilínea/multibloque
- **Motivo:** Resolver los errores de compilación en `src/ui.rs` (`acumular_materias` y `BloqueHorario.fechas`), alinear los modelos de dominio con lo documentado en `BITACORA.md` y adaptar el parser a los PDFs reales exportados desde SIGA La Sabana.
- **Cambios realizados:**
  1. **Modelos (`src/models.rs`) y compatibilidad (`src/scheduler.rs`, `src/storage.rs`):**
     - Restaurados `BloqueHorario.fechas: Option<String>` con constructor `BloqueHorario::with_fechas`, `Comision.grupo` y `Comision.modalidad` con `Comision::with_details`, y `Materia.creditos: f32` con anotaciones `#[serde(default)]` para compatibilidad JSON.
     - Actualizado `DiaSemana::desde_str` para limpiar puntos finales opcionales y reconocer `Miérc` y `V` junto a las demás abreviaturas de SIGA.
  2. **Parser SIGA (`src/parser.rs`):**
     - Implementada `parsear_hora_siga` y `acumular_materias` sin duplicar NRCs.
     - Implementado `parsear_horarios_unisabana` con reconstrucción de aulas divididas en varias líneas (`LABORATORIO DE SIMULACION`, `LAB. DE PROCESOS`, `Metalab ADP 102`, `AULA BIENESTAR 204`, `AULA ATELIER 201`, `AULA ADPORTAS105`, `Por Determinar`), nombres de docentes en múltiples líneas, fechas partidas (`25/01/2027 -` / `02/06/2027`), filtrado de pies/encabezados de página y fusión de encabezados repetidos de sección.
     - Conservación de todos los bloques horarios de una misma `Comision` cuando dicta en varios días (`Miérc` y `V`, `Lun` y `Miérc`, `Miérc` y `Mart`, etc.).
  3. **Pruebas y Verificación:**
     - Agregadas pruebas unitarias con fragmentos reales de `Analitica.pdf`, `Software.pdf`, `IoT.pdf`, `Core 4.pdf` y `videojuegos.pdf`, además de verificación contra los 6 PDFs de `samples/`.
     - `cargo check --all-targets` y `cargo test` ejecutados exitosamente con 14 pruebas pasando, 0 errores y 0 warnings.

### [2026-11-30] - Fase 3: Integración de tipografía Inter estática nativa y offline
- **Motivo:** Mejorar la presentación visual de la interfaz de usuario con tipografía limpia y profesional, 100% offline y sin fuentes variables que pudieran causar incompatibilidades con el renderizador de egui.
- **Cambios realizados:**
  1. **Nuevo módulo `src/fonts.rs`:**
     - Carga en memoria mediante `include_bytes!` de `assets/fonts/Inter_18pt-Regular.ttf` y `assets/fonts/Inter_18pt-Bold.ttf`.
     - Inserción de `Inter-Regular` en la posición 0 de `FontFamily::Proportional` (tipografía global de la app).
     - Definición de la familia personalizada `FontFamily::Name("InterBold")` para encabezados y títulos destacados.
  2. **Integración en `src/main.rs` y `src/ui.rs`:**
     - Inicialización en `eframe::run_native` a través del contexto de creación `cc.egui_ctx`.
     - Aplicación de `InterBold` a los títulos principales, encabezados de columnas de días y panel lateral.
  3. **Verificación:**
     - `cargo check` y `cargo test` ejecutados exitosamente con 0 errores y 0 warnings.

### [2026-11-30] - Fase 2: Soporte completo para formato SIGA Académico Unisabana (PeopleSoft)
- **Motivo:** Adaptar el parsing y los modelos a las características exactas de las tablas exportadas por el sistema SIGA de La Sabana.
- **Cambios realizados:**
  1. **Actualización de modelos (`src/models.rs`):**
     - `Materia.creditos` migrado a `f32` para aceptar formatos como `2.00`.
     - `Comision` enriquecida con `grupo: Option<String>` (ej. `1-LEC`) y `modalidad: Option<String>` (ej. `PRESENCIAL`).
     - `BloqueHorario` enriquecido con `fechas: Option<String>` (ej. `25/01/2027 - 02/06/2027`) y constructor `with_fechas`.
  2. **Parser especializado (`src/parser.rs`):**
     - Implementada función `parsear_hora_siga` para interpretar formatos `4:00p.m.`, `10:30a.m.`, `12:00m.` a `chrono::NaiveTime`.
     - Algoritmo de lookahead y agregación de líneas para reconstruir nombres de docentes y rangos de fechas divididos en múltiples líneas en las tablas SIGA.
     - Implementada función `acumular_materias` para permitir cargar múltiples PDFs consecutivos acumulando cursos y secciones sin sobrescribir ni duplicar NRCs.
  3. **Interfaz Gráfica (`src/ui.rs`):**
     - Integración de `acumular_materias` al cargar PDFs con contador de materias añadidas y acumuladas.
     - Visualización de créditos en decimales y visualización de aula y fechas en las tarjetas del calendario.
  4. **Pruebas y Verificación:**
     - Agregado test con el texto de muestra exacto de `INFORM 3918PROVJ - DESARROLLO DE VIDEOJUEGOS`.
     - Agregado test para materias con múltiples secciones y múltiples días por sección.
     - Agregado test de acumulación sin duplicados.
     - Verificación contra el PDF real `samples/videojuegos.pdf`.
     - 12 pruebas unitarias superadas exitosamente (100% pasando, 0 errores, 0 warnings).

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
  8. Creación de `GEMINI.md`, `BITACORA.md` y `.gitignore`.
