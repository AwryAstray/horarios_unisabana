use crate::fonts::{self, INTER_BOLD_FAMILY};
use crate::models::{BloqueHorario, DiaSemana, Materia, PreferenciasHorario};
use crate::parser::{acumular_materias, extraer_texto_pdf, parsear_horarios_unisabana};
use crate::scheduler::{generar_horarios, HorarioPropuesto};
use crate::storage::{cargar_datos, guardar_datos, ruta_predeterminada, AppStateData};
use eframe::egui::{self, FontFamily, FontId, RichText};

/// Estado principal de la interfaz gráfica del planificador.
pub struct HorariosApp {
    pub materias: Vec<Materia>,
    pub preferencias: PreferenciasHorario,
    pub horarios_propuestos: Vec<HorarioPropuesto>,
    pub horario_seleccionado: usize,
    pub mensaje_estado: String,
    pub error_mensaje: Option<String>,
}

impl Default for HorariosApp {
    fn default() -> Self {
        // Intentar cargar datos previos si existen
        let datos = cargar_datos(ruta_predeterminada()).unwrap_or_default();
        Self {
            materias: datos.materias,
            preferencias: datos.preferencias,
            horarios_propuestos: Vec::new(),
            horario_seleccionado: 0,
            mensaje_estado: "Listo. Carga un PDF del portal de La Sabana para comenzar."
                .to_string(),
            error_mensaje: None,
        }
    }
}

impl HorariosApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Garantizar la carga de fuentes Inter si aún no se han configurado
        fonts::configurar_fuentes(&cc.egui_ctx);
        Self::default()
    }

    /// Abre el explorador de archivos nativo usando RFD para seleccionar un PDF.
    pub fn abrir_archivo_pdf(&mut self) {
        if let Some(ruta) = rfd::FileDialog::new()
            .set_title("Seleccionar PDF de horarios Unisabana")
            .add_filter("Documento PDF (*.pdf)", &["pdf"])
            .pick_file()
        {
            match extraer_texto_pdf(&ruta) {
                Ok(texto) => match parsear_horarios_unisabana(&texto) {
                    Ok(nuevas_materias) => {
                        let count = nuevas_materias.len();
                        acumular_materias(&mut self.materias, nuevas_materias);
                        self.mensaje_estado = format!(
                                "PDF leído exitosamente: {} materia(s) procesadas. Catálogo total: {} materia(s).",
                                count,
                                self.materias.len()
                            );
                        self.error_mensaje = None;
                    }
                    Err(e) => {
                        self.error_mensaje = Some(format!("Error al parsear el PDF: {e}"));
                    }
                },
                Err(e) => {
                    self.error_mensaje = Some(format!("Error al leer PDF: {e}"));
                }
            }
        }
    }

    /// Genera las combinaciones óptimas de horarios sin choques.
    pub fn recalcular_horarios(&mut self) {
        if self.materias.is_empty() {
            self.error_mensaje =
                Some("No hay materias cargadas para generar horarios.".to_string());
            return;
        }

        self.horarios_propuestos = generar_horarios(&self.materias, &self.preferencias, 30);
        self.horario_seleccionado = 0;

        if self.horarios_propuestos.is_empty() {
            self.mensaje_estado =
                "No se encontraron combinaciones sin choques de horario.".to_string();
        } else {
            self.mensaje_estado = format!(
                "Se generaron {} combinaciones viables de horario.",
                self.horarios_propuestos.len()
            );
            self.error_mensaje = None;
        }
    }

    /// Guarda el estado actual en el archivo JSON local.
    pub fn persistir_estado(&mut self) {
        let datos = AppStateData {
            materias: self.materias.clone(),
            preferencias: self.preferencias.clone(),
            horarios_guardados: Vec::new(),
        };

        match guardar_datos(ruta_predeterminada(), &datos) {
            Ok(_) => {
                self.mensaje_estado = "Datos guardados localmente con éxito.".to_string();
                self.error_mensaje = None;
            }
            Err(e) => {
                self.error_mensaje = Some(format!("Error al guardar datos: {e}"));
            }
        }
    }
}

impl eframe::App for HorariosApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Barra superior de herramientas
        egui::TopBottomPanel::top("panel_superior").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Planificador de Horarios Unisabana").font(FontId::new(
                        18.0,
                        FontFamily::Name(INTER_BOLD_FAMILY.into()),
                    )),
                );
                ui.separator();

                if ui.button("Cargar PDF de Horarios").clicked() {
                    self.abrir_archivo_pdf();
                }

                if ui.button("Generar Opciones").clicked() {
                    self.recalcular_horarios();
                }

                if ui.button("Guardar Datos").clicked() {
                    self.persistir_estado();
                }

                ui.separator();
                ui.label(&self.mensaje_estado);

                if let Some(ref err) = self.error_mensaje {
                    ui.colored_label(egui::Color32::RED, err);
                }
            });
        });

        // Panel lateral: Materias y Opciones generadas
        egui::SidePanel::left("panel_izquierdo")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Materias Cargadas").font(FontId::new(
                    16.0,
                    FontFamily::Name(INTER_BOLD_FAMILY.into()),
                )));
                if self.materias.is_empty() {
                    ui.label("Ninguna materia cargada.");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for m in &self.materias {
                                ui.group(|ui| {
                                    ui.strong(&m.nombre);
                                    ui.small(format!(
                                        "Código: {} | Créditos: {:.2}",
                                        m.codigo, m.creditos
                                    ));
                                    ui.small(format!("Comisiones: {}", m.comisiones.len()));
                                });
                            }
                        });
                }

                ui.separator();
                ui.label(RichText::new("Horarios Generados").font(FontId::new(
                    16.0,
                    FontFamily::Name(INTER_BOLD_FAMILY.into()),
                )));
                if self.horarios_propuestos.is_empty() {
                    ui.label("Presiona 'Generar Opciones' para ver combinaciones.");
                } else {
                    ui.label(format!(
                        "Mostrando opción {} de {}",
                        self.horario_seleccionado + 1,
                        self.horarios_propuestos.len()
                    ));

                    ui.horizontal(|ui| {
                        if ui.button("◀ Anterior").clicked() && self.horario_seleccionado > 0 {
                            self.horario_seleccionado -= 1;
                        }
                        if ui.button("Siguiente ▶").clicked()
                            && self.horario_seleccionado + 1 < self.horarios_propuestos.len()
                        {
                            self.horario_seleccionado += 1;
                        }
                    });

                    if let Some(propuesto) = self.horarios_propuestos.get(self.horario_seleccionado)
                    {
                        ui.label(format!("Puntaje: {:.1}", propuesto.puntaje));
                        ui.label(format!(
                            "Huecos totales: {} min",
                            propuesto.minutos_hueco_totales
                        ));
                        let libres: Vec<String> = propuesto
                            .dias_libres
                            .iter()
                            .map(|d| d.nombre().to_string())
                            .collect();
                        ui.label(format!(
                            "Días libres: {}",
                            if libres.is_empty() {
                                "Ninguno".to_string()
                            } else {
                                libres.join(", ")
                            }
                        ));
                    }
                }
            });

        // Panel central: Calendario Semanal (Lunes a Sábado)
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(RichText::new("Calendario Semanal").font(FontId::new(
                20.0,
                FontFamily::Name(INTER_BOLD_FAMILY.into()),
            )));
            ui.separator();

            let bloques_mostrados =
                if let Some(propuesto) = self.horarios_propuestos.get(self.horario_seleccionado) {
                    // Obtener los bloques del horario generado seleccionado
                    let mut lista: Vec<(String, BloqueHorario)> = Vec::new();
                    for (nombre, _, comision) in &propuesto.asignaciones {
                        for b in &comision.bloques {
                            lista.push((format!("{} (NRC {})", nombre, comision.nrc), b.clone()));
                        }
                    }
                    lista
                } else {
                    // Si no hay horario generado, mostrar bloques de todas las materias cargadas como vista previa
                    let mut lista: Vec<(String, BloqueHorario)> = Vec::new();
                    for m in &self.materias {
                        for c in &m.comisiones {
                            for b in &c.bloques {
                                lista.push((format!("{} ({})", m.nombre, c.nrc), b.clone()));
                            }
                        }
                    }
                    lista
                };

            // Renderizar las 6 columnas de Lunes a Sábado
            ui.columns(6, |columnas| {
                for (i, col) in columnas.iter_mut().enumerate() {
                    let dia = DiaSemana::ALL[i];
                    col.group(|ui| {
                        ui.label(RichText::new(dia.nombre()).font(FontId::new(
                            16.0,
                            FontFamily::Name(INTER_BOLD_FAMILY.into()),
                        )));
                        ui.separator();

                        // Filtrar y ordenar bloques de este día
                        let mut del_dia: Vec<&(String, BloqueHorario)> = bloques_mostrados
                            .iter()
                            .filter(|(_, b)| b.dia == dia)
                            .collect();
                        del_dia.sort_by_key(|(_, b)| b.hora_inicio);

                        if del_dia.is_empty() {
                            ui.label("Sin clases");
                        } else {
                            for (idx, (etiqueta, b)) in del_dia.iter().enumerate() {
                                if idx > 0 {
                                    let prev_fin = del_dia[idx - 1].1.hora_fin;
                                    if b.hora_inicio > prev_fin {
                                        let hueco = (b.hora_inicio - prev_fin).num_minutes();
                                        ui.colored_label(
                                            egui::Color32::DARK_GRAY,
                                            format!("⏳ Hueco: {hueco} min"),
                                        );
                                    }
                                }

                                ui.group(|ui| {
                                    ui.strong(etiqueta);
                                    ui.label(format!(
                                        "{} - {}",
                                        b.hora_inicio.format("%H:%M"),
                                        b.hora_fin.format("%H:%M")
                                    ));
                                    if let Some(ref aula) = b.aula {
                                        ui.small(format!("Salón: {aula}"));
                                    }
                                    if let Some(ref fechas) = b.fechas {
                                        ui.small(format!("Fechas: {fechas}"));
                                    }
                                });
                            }
                        }
                    });
                }
            });
        });
    }
}
