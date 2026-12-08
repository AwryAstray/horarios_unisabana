# Bitácora de Desarrollo: Planificador de Horarios Unisabana

Este documento es el registro vivo del proyecto. Debe mantenerse actualizado cada vez que se agreguen o modifiquen estructuras, enums, funciones o módulos clave.

---

## 1. Estado Actual de los Módulos

| Módulo | Ruta | Estado | Descripción |
| :--- | :--- | :---: | :--- |
| **lib.rs** | `src/lib.rs` | ✅ Estable | Raíz de la biblioteca del proyecto; expone los módulos internos. |
| **build.rs** | `build.rs` | ✅ Estable | Script de compilación que incrusta `assets/icon.ico` en el ejecutable `.exe` de Windows mediante `winresource`. |
| **main.rs** | `src/main.rs` | ✅ Estable | Punto de entrada del ejecutable nativo; inicializa la ventana con `eframe::run_native`, configura fuentes Inter e ícono de ventana (`with_icon`) desde `assets/icon.ico`. |
| **fonts.rs** | `src/fonts.rs` | ✅ Estable | Carga offline de tipografías Inter estáticas (`Inter_18pt-Regular.ttf` e `Inter_18pt-Bold.ttf`) mediante `include_bytes!`. |
| **models.rs** | `src/models.rs` | ✅ Estable | Modelos de dominio (`DiaSemana`, `BloqueHorario`, `Comision`, `Materia`, `FiltroVirtual`, `PreferenciasHorario`) con soporte SIGA, modalidad `VIRTUAL`, exclusiones estrictas y prioridades. |
| **parser.rs** | `src/parser.rs` | ✅ Estable | Parser para SIGA Académico (PeopleSoft): reconstrucción multilínea de aulas, docentes y rangos de fechas, conservación de múltiples bloques por `Comision`, `parsear_hora_siga`, `acumular_materias` sin duplicar NRCs y pruebas unitarias con muestras reales. |
| **scheduler.rs** | `src/scheduler.rs` | ✅ Estable | Motor de generación por backtracking (MRV) con exclusiones estrictas, límite máximo de clases por día, filtro `VIRTUAL`, prioridad por materia/NRC/profesor, jornada de mañana, días libres y reducción de huecos. |
| **storage.rs** | `src/storage.rs` | ✅ Estable | Persistencia local en archivo JSON (`serde_json`) dentro de `Documentos\HorariosUnisabana\horarios_unisabana_data.json` (`dirs::document_dir()` con fallback a `Documents`), con creación automática de carpeta, carga, guardado, eliminación (`eliminar_datos`) y notas en `HorarioGuardado`. |
| **ui.rs** | `src/ui.rs` | ✅ Estable | Interfaz gráfica `egui` con fuente Inter nativa, pestañas `Planificador` y `Horarios Guardados (N)` sin emojis problemáticos y estilo gris neutro coherente, edición y persistencia de notas en horarios guardados, importación múltiple de PDFs sin volcar en calendario, cuadrícula semanal fija 07:00–19:00 (`Lunes`–`Sábado`), filtros/exclusiones/prioridades y borrado individual/total. |

---

## 2. Nombres Exactos de Structs, Enums y Funciones Clave

Para preservar la coherencia en todo el código fuente, referenciar siempre estos identificadores:

### `src/main.rs` y `build.rs`
- **`APP_ICON_ICO`** (Constante): `&[u8]` incrustado desde `../assets/icon.ico`.
- **`cargar_icono_ventana() -> Option<eframe::egui::IconData>`**: Decodifica `assets/icon.ico` a RGBA para `ViewportBuilder::with_icon`.
- **`build.rs`**: Usa `winresource::WindowsResource` en `#[cfg(target_os = "windows")]` para incrustar `assets/icon.ico` al compilar el `.exe`.

### `src/fonts.rs`
- **`INTER_BOLD_FAMILY`** (Constante): `&str = "InterBold"`
- **`configurar_fuentes(ctx: &egui::Context)`**:
  - Registra `Inter-Regular` al frente de `FontFamily::Proportional` como tipografía predeterminada para toda la interfaz.
  - Registra `Inter-Bold` dentro de la familia personalizada `FontFamily::Name("InterBold".into())` para encabezados y títulos destacados.

### `src/models.rs`
- **`normalizar_texto_clave(s: &str) -> String`**
- **`DiaSemana`** (Enum):
  - Variantes: `Lunes`, `Martes`, `Miercoles`, `Jueves`, `Viernes`, `Sabado`.
  - Constante: `DiaSemana::ALL -> [DiaSemana; 6]`.
  - Métodos: `nombre(&self) -> &'static str`, `abreviatura(&self) -> &'static str`, `indice(&self) -> usize`, `desde_str(s: &str) -> Option<Self>` (reconoce abreviaturas SIGA como `Lun`, `Mart`, `Miérc`, `Jue`, `V`, `Sáb`).
- **`BloqueHorario`** (Struct):
  - Campos: `pub dia: DiaSemana`, `pub hora_inicio: NaiveTime`, `pub hora_fin: NaiveTime`, `pub aula: Option<String>`, `pub fechas: Option<String>`.
  - Métodos: `new(dia, hora_inicio, hora_fin, aula)`, `with_fechas(dia, hora_inicio, hora_fin, aula, fechas)`, `choca_con(&self, other: &BloqueHorario) -> bool`, `duracion_minutos(&self) -> u32`.
- **`Comision`** (Struct):
  - Campos: `pub nrc: String`, `pub grupo: Option<String>`, `pub modalidad: Option<String>`, `pub profesor: Option<String>`, `pub bloques: Vec<BloqueHorario>`.
  - Métodos: `new(nrc, profesor, bloques)`, `with_details(nrc, grupo, modalidad, profesor, bloques)`, `choca_con(&self, other: &Comision) -> bool`, `dias(&self) -> BTreeSet<DiaSemana>`, `es_virtual(&self) -> bool`.
- **`Materia`** (Struct):
  - Campos: `pub codigo: String`, `pub nombre: String`, `pub creditos: f32`, `pub comisiones: Vec<Comision>`.
  - Métodos: `new(codigo, nombre, creditos, comisiones)`.
- **`CalificacionProfesor`** (Enum):
  - Variantes: `Bueno`, `Neutral`, `Evitar`.
  - Métodos: `etiqueta(&self) -> &'static str`, `puntuacion_base(&self) -> f64`.
- **`FiltroVirtual`** (Enum):
  - Variantes: `SinPreferencia`, `PreferirVirtual`, `PreferirPresencial`, `SoloVirtual`, `SoloPresencial`.
  - Constante: `FiltroVirtual::ALL -> [FiltroVirtual; 5]`, método `etiqueta(&self) -> &'static str`.
- **`PreferenciasHorario`** (Struct):
  - Campos: `pub rango_inicio: Option<NaiveTime>`, `pub rango_fin: Option<NaiveTime>`, `pub dias_libres_deseados: Vec<DiaSemana>`, `pub max_minutos_huecos_deseados: u32`, `pub preferir_sin_huecos: bool`, `pub calificaciones_profesores: HashMap<String, CalificacionProfesor>`, `pub preferir_manana: bool`, `pub filtro_virtual: FiltroVirtual`, `pub max_clases_por_dia: Option<u32>`, `pub materias_excluidas: BTreeSet<String>`, `pub materias_prioritarias: BTreeSet<String>`, `pub nrcs_excluidos: BTreeSet<String>`, `pub nrcs_prioritarios: BTreeSet<String>`, `pub profesores_excluidos: BTreeSet<String>`, `pub profesores_prioritarios: BTreeSet<String>`, `pub profesores_evitados_por_materia: HashMap<String, BTreeSet<String>>`.
  - Métodos auxiliares: `es_profesor_excluido`, `es_profesor_prioritario`, `es_profesor_evitado_en_materia`, `calificacion_profesor`, `toggle_profesor_excluido`, `toggle_profesor_prioritario`, `toggle_profesor_evitado_en_materia`.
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
- **`comision_permitida(codigo_materia: &str, comision: &Comision, preferencias: &PreferenciasHorario) -> bool`**
- **`puntuar_horario(comisiones: &[&Comision], preferencias: &PreferenciasHorario) -> f64`**
- **`puntuar_asignaciones(asignaciones: &[(&str, &Comision)], preferencias: &PreferenciasHorario) -> f64`**
- **`generar_horarios(materias: &[Materia], preferencias: &PreferenciasHorario, max_resultados: usize) -> Vec<HorarioPropuesto>`**

### `src/storage.rs`
- **`NOMBRE_CARPETA_DATOS`** (`"HorariosUnisabana"`), **`NOMBRE_ARCHIVO_DATOS`** (`"horarios_unisabana_data.json"`).
- **`HorarioGuardado`** (Struct):
  - Campos: `pub nombre: String`, `pub fecha_creacion: String`, `pub selecciones: Vec<(String, String)>`, `pub nota: String` (`#[serde(default)]`).
- **`AppStateData`** (Struct):
  - Campos: `pub materias: Vec<Materia>`, `pub preferencias: PreferenciasHorario`, `pub horarios_guardados: Vec<HorarioGuardado>`.
- **`StorageError`** (Enum):
  - Variantes: `Io(io::Error)`, `Json(serde_json::Error)`.
- **`resolver_ruta_en_documentos(document_dir: Option<PathBuf>, home_dir: Option<PathBuf>) -> PathBuf`**
- **`ruta_predeterminada() -> PathBuf`** (Retorna `<Documentos>\HorariosUnisabana\horarios_unisabana_data.json` usando `dirs::document_dir()` con fallback a `Documents` y crea la carpeta si no existe)
- **`cargar_datos<P: AsRef<Path>>(ruta: P) -> Result<AppStateData, StorageError>`**
- **`guardar_datos<P: AsRef<Path>>(ruta: P, data: &AppStateData) -> Result<(), StorageError>`**
- **`eliminar_datos<P: AsRef<Path>>(ruta: P) -> Result<(), StorageError>`**

### `src/ui.rs`
- **`PestanaPrincipal`** (Enum interno): `Planificador`, `HorariosGuardados`.
- **`PestanaLateral`** (Enum interno): `Materias`, `Filtros`, `Opciones`.
- **`HorariosApp`** (Struct):
  - Campos públicos: `pub materias: Vec<Materia>`, `pub preferencias: PreferenciasHorario`, `pub horarios_propuestos: Vec<HorarioPropuesto>`, `pub horario_seleccionado: usize`, `pub horarios_guardados: Vec<HorarioGuardado>`, `pub mensaje_estado: String`, `pub error_mensaje: Option<String>`.
  - Métodos: `desde_ruta(ruta_datos: PathBuf) -> Self`, `new(cc: &eframe::CreationContext<'_>) -> Self`, `abrir_archivo_pdf(&mut self)`, `importar_pdfs_desde_rutas(&mut self, rutas: &[PathBuf])`, `recalcular_horarios(&mut self)`, `persistir_estado(&mut self)`, `guardar_horario_actual(&mut self)`, `actualizar_nota_horario_guardado(&mut self, index: usize, nueva_nota: impl Into<String>)`, `eliminar_materia(&mut self, index: usize)`, `eliminar_horario_guardado(&mut self, index: usize)`, `reiniciar_todo(&mut self)`, `render_pestanas_principales(&mut self, ui: &mut egui::Ui)`.
  - Implementación: `eframe::App` (`update`).

---

## 3. Historial de Cambios

### [2026-12-08] - Fase 8: Estilo neutro en pestañas, almacenamiento en Documentos e ícono nativo
- **Motivo:** Eliminar emojis no soportados (`?`) en las pestañas principales y darles estilo gris neutro sin azul saturado, mover la persistencia a `Documentos\HorariosUnisabana\` y agregar ícono nativo de ventana y ejecutable Windows.
- **Cambios realizados:**
  1. **Pestañas principales (`src/ui.rs`):**
     - Eliminados los emojis de `Planificador` y `Horarios Guardados (N)` para evitar caracteres `?`.
     - Implementado `render_pestanas_principales` con botones de estilo gris neutro coherentes con la barra superior y clara diferenciación de la pestaña activa (`InterBold`, relleno y borde grises) sin azul saturado.
  2. **Persistencia en `Documentos` (`Cargo.toml`, `src/storage.rs`):**
     - Agregada dependencia `dirs = "6.0"`.
     - Actualizada `ruta_predeterminada()` mediante `resolver_ruta_en_documentos` para usar `dirs::document_dir()` (con fallback a `<home>/Documents` o `Documents`) apuntando a `HorariosUnisabana\horarios_unisabana_data.json`, creando la carpeta automáticamente y manteniendo borrado/reinicio limpio e idempotente en `eliminar_datos`.
     - Agregada prueba unitaria `test_resolver_ruta_en_documentos_y_fallbacks`.
  3. **Ícono de ventana y ejecutable (`Cargo.toml`, `build.rs`, `src/main.rs`, `assets/icon.ico`):**
     - Habilitada dependencia `image` (`ico`, `png`) y `winresource = "0.1"` en `build-dependencies` de Windows.
     - Configurado `cargar_icono_ventana()` en `src/main.rs` incrustando `assets/icon.ico` con `include_bytes!` y aplicándolo en `ViewportBuilder::with_icon`.
     - Creado `build.rs` para incrustar `assets/icon.ico` en el `.exe` al compilar en Windows.
     - Agregada prueba unitaria `test_cargar_icono_ventana_desde_assets_ico`.

### [2026-12-08] - Fase 7: Ajuste de etiquetas de hora y contraste en el Calendario Semanal
- **Motivo:** Evitar que la etiqueta `07:00` se superponga con el encabezado `Hora` y mejorar la legibilidad de las horas en la columna izquierda sobre fondos claros.
- **Cambios realizados:**
  1. **Interfaz Gráfica (`src/ui.rs`):**
     - En `render_cuadricula_calendario`, se aplicó `with_clip_rect` estrictamente por debajo de `grid_top` (`horas_painter`) para la columna de horas, evitando cualquier invasión sobre el encabezado `Hora`.
     - Se ajustó la posición vertical de cada etiqueta (`07:00`–`18:00` con `Align2::RIGHT_TOP` en `y + 4.0` y `19:00` con `Align2::RIGHT_BOTTOM` en `y - 3.0`), además de extender la línea horizontal superior (`h_idx == 0`) debajo de `Hora`.
     - Se mejoró el contraste y tamaño del texto horario (`FontId::proportional(11.5)`) usando color oscuro de alto contraste (`Color32::from_gray(30)`) en modo claro y claro (`Color32::from_gray(225)`) en modo oscuro.

### [2026-12-08] - Fase 6: Pestaña independiente de Horarios Guardados y notas persistentes
- **Motivo:** Separar la gestión de horarios guardados de la vista principal de carga, filtros y generación, y permitir agregar y editar notas por horario guardado con persistencia local en JSON.
- **Cambios realizados:**
  1. **Modelo y Persistencia (`src/storage.rs`):**
     - Agregado `#[serde(default)] pub nota: String` a `HorarioGuardado` manteniendo compatibilidad hacia atrás con archivos `horarios_unisabana_data.json` previos sin ese campo.
     - Añadida prueba unitaria `test_horario_guardado_nota_y_compatibilidad_json_anterior` verificando carga legacy, edición y persistencia mediante `guardar_datos` / `cargar_datos`.
  2. **Interfaz Gráfica (`src/ui.rs`):**
     - Incorporado enum `PestanaPrincipal` (`Planificador` y `HorariosGuardados`) en la barra superior de `HorariosApp` para navegar entre el planificador principal (`Materias`, `Filtros`, `Opciones`) y la pestaña dedicada a **Horarios Guardados**.
     - Añadido campo de nota opcional (`nota_nuevo_guardado`) al guardar un horario desde `Opciones`.
     - Implementado panel dedicado `render_panel_horarios_guardados` que muestra nombre, fecha de creación, listado de materias/NRCs, editor multilínea de nota con guardado automático y botón explícito `💾 Guardar nota` (`actualizar_nota_horario_guardado`), botón `📅 Ver en calendario` para cargar el horario en la cuadrícula semanal (`07:00 - 19:00`) y botón `🗑 Eliminar`.
     - Visualización de la nota del horario guardado bajo el encabezado de la cuadrícula cuando está activo en calendario.
     - Se mantuvo `Inter` cargada desde `src/fonts.rs` y funcionamiento 100% local/offline.

### [2026-12-04] - Fase 5: Cuadrícula semanal fija 07:00–19:00, filtros estrictos/prioridades y borrado completo
- **Motivo:** Separar la importación de PDFs de la visualización en el calendario, implementar una tabla horaria semanal fija de 07:00 a 19:00, añadir exclusiones estrictas/prioridades/filtros avanzados y habilitar eliminación individual y reinicio completo de datos.
- **Cambios realizados:**
  1. **Modelos (`src/models.rs`):**
     - Agregado enum `FiltroVirtual`, función `normalizar_texto_clave`, método `Comision::es_virtual` y campos en `PreferenciasHorario`: `preferir_manana`, `filtro_virtual`, `max_clases_por_dia`, `materias_excluidas`, `materias_prioritarias`, `nrcs_excluidos`, `nrcs_prioritarios`, `profesores_excluidos`, `profesores_prioritarios` y `profesores_evitados_por_materia` (con `#[serde(default)]`).
  2. **Planificador (`src/scheduler.rs`):**
     - Implementadas validaciones estrictas en `comision_permitida` (exclusión de materias, NRCs, profesores y `SoloVirtual`/`SoloPresencial`) y poda incremental para `max_clases_por_dia` dentro de `generar_horarios`.
     - Implementadas `puntuar_horario` y `puntuar_asignaciones` considerando preferencia por la mañana, evitar profesores por materia, prioridad por materia/NRC/profesor, modalidad virtual, días libres y reducción de huecos.
  3. **Persistencia (`src/storage.rs`):**
     - Agregada `eliminar_datos` para borrar `horarios_unisabana_data.json` al reiniciar datos.
  4. **Interfaz Gráfica (`src/ui.rs`):**
     - Importación múltiple de PDFs (`pick_files` + `importar_pdfs_desde_rutas`) que acumula y persiste en disco sin volcar secciones al calendario; el calendario solo muestra un horario al generar o seleccionar un horario guardado.
     - Cuadrícula semanal fija de `07:00` a `19:00` (`Lunes` a `Sábado`) con bloques posicionados proporcionalmente por `hora_inicio` y `hora_fin`, colores por materia y tooltips detallados.
     - Pestañas laterales de `Materias` (priorizar, excluir, eliminar materia, reglas por NRC y profesor), `Filtros` (mañana, huecos, franja, `VIRTUAL`, límite diario, días libres) y `Opciones / Guardados` (navegación, guardar horario, ver y eliminar horarios guardados), además de `Reiniciar Todo` con confirmación en barra superior.
     - Se mantuvo `Inter` cargada desde `src/fonts.rs`.
  5. **Pruebas y Verificación:**
     - Agregadas pruebas unitarias en `scheduler.rs`, `storage.rs` y `ui.rs` (18 pruebas pasando en total, 0 errores, 0 warnings).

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
