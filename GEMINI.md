# Reglas del Proyecto: Planificador de Horarios Unisabana

## 1. Plataforma y Arquitectura
- **Lenguaje y plataforma:** 100% Rust nativo para escritorio en Windows (aplicación standalone, sin navegador, sin WebView ni servidor web embebido).
- **Conectividad:** 100% local y offline. No depender de llamadas a internet, telemetría ni APIs externas en tiempo de ejecución.
- **GUI:** `eframe` / `egui` nativo.

## 2. Dependencias Aprobadas
- `eframe` y `egui`: Interfaz gráfica de escritorio inmediata y reactiva.
- `pdf-oxide` (`pdf_oxide`): Motor de alto rendimiento para lectura y extracción de texto de PDFs.
- `regex`: Expresiones regulares para parsing heurístico de horarios.
- `chrono`: Manejo de horas y tiempos con `NaiveTime`.
- `serde` y `serde_json`: Serialización y deserialización para persistencia de datos.
- `rfd`: Rusty File Dialog para diálogo nativo de selección de archivos.

## 3. Persistencia
- Persistencia exclusiva en archivo local JSON (`serde` + `serde_json`) para almacenar:
  - Materias y comisiones cargadas.
  - Horarios generados y guardados por el usuario.
  - Preferencias de horario y calificaciones asignadas a los profesores.

## 4. Calidad y Verificación Obligatoria
- Tras cada cambio relevante, ejecutar obligatoriamente `cargo check` y `cargo test`.
- Corregir de inmediato cualquier warning o error del compilador. No se permiten advertencias (warnings) sin resolver.

## 5. Mantenimiento de Bitácora y Control de Versiones
- Cada vez que se complete una tarea o se modifiquen estructuras, enums o funciones importantes, se debe actualizar obligatoriamente el archivo `BITACORA.md`.
- En cada entrega o respuesta relevante, recordarle explícitamente al usuario hacer un `git commit` con los cambios realizados.
