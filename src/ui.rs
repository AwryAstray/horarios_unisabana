use crate::fonts::{self, INTER_BOLD_FAMILY};
use crate::models::{
    BloqueHorario, CalificacionProfesor, Comision, DiaSemana, FiltroVirtual, Materia,
    PreferenciasHorario,
};
use crate::parser::{acumular_materias, extraer_texto_pdf, parsear_horarios_unisabana};
use crate::scheduler::{generar_horarios, HorarioPropuesto};
use crate::storage::{
    cargar_datos, eliminar_datos, guardar_datos, ruta_predeterminada, AppStateData, HorarioGuardado,
};
use chrono::{Local, NaiveTime, Timelike};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2,
};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PestanaPrincipal {
    Planificador,
    HorariosGuardados,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PestanaLateral {
    Materias,
    Filtros,
    Opciones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VistaCalendario {
    Ninguno,
    Propuesto(usize),
    Guardado(usize),
}

/// Estado principal de la interfaz gráfica del planificador.
pub struct HorariosApp {
    pub materias: Vec<Materia>,
    pub preferencias: PreferenciasHorario,
    pub horarios_propuestos: Vec<HorarioPropuesto>,
    pub horario_seleccionado: usize,
    pub horarios_guardados: Vec<HorarioGuardado>,
    pub mensaje_estado: String,
    pub error_mensaje: Option<String>,
    pestana_principal: PestanaPrincipal,
    pestana_lateral: PestanaLateral,
    vista_calendario: VistaCalendario,
    nombre_nuevo_guardado: String,
    nota_nuevo_guardado: String,
    confirmando_reinicio: bool,
    ruta_datos: PathBuf,
}

impl Default for HorariosApp {
    fn default() -> Self {
        let ruta_datos = ruta_predeterminada();
        Self::desde_ruta(ruta_datos)
    }
}

impl HorariosApp {
    pub fn desde_ruta(ruta_datos: PathBuf) -> Self {
        let datos = cargar_datos(&ruta_datos).unwrap_or_default();
        let estado_inicial = if datos.materias.is_empty() {
            "Listo. Carga uno o varios PDFs de SIGA para comenzar.".to_string()
        } else {
            format!(
                "Catálogo cargado: {} materia(s) y {} horario(s) guardado(s). Presiona 'Generar Opciones'.",
                datos.materias.len(),
                datos.horarios_guardados.len()
            )
        };
        Self {
            materias: datos.materias,
            preferencias: datos.preferencias,
            horarios_propuestos: Vec::new(),
            horario_seleccionado: 0,
            horarios_guardados: datos.horarios_guardados,
            mensaje_estado: estado_inicial,
            error_mensaje: None,
            pestana_principal: PestanaPrincipal::Planificador,
            pestana_lateral: PestanaLateral::Materias,
            vista_calendario: VistaCalendario::Ninguno,
            nombre_nuevo_guardado: String::new(),
            nota_nuevo_guardado: String::new(),
            confirmando_reinicio: false,
            ruta_datos,
        }
    }

    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts::configurar_fuentes(&cc.egui_ctx);
        Self::default()
    }

    /// Abre el selector nativo para importar uno o más PDFs de SIGA, acumula materias
    /// y persiste en disco sin volcar automáticamente las secciones en el calendario.
    pub fn abrir_archivo_pdf(&mut self) {
        if let Some(rutas) = rfd::FileDialog::new()
            .set_title("Seleccionar PDF(s) de horarios SIGA Unisabana")
            .add_filter("Documento PDF (*.pdf)", &["pdf"])
            .pick_files()
        {
            self.importar_pdfs_desde_rutas(&rutas);
        }
    }

    /// Importa uno o varios PDFs desde sus rutas, acumula materias y persiste sin volcar en el calendario.
    pub fn importar_pdfs_desde_rutas(&mut self, rutas: &[PathBuf]) {
        let mut total_procesadas = 0usize;
        let mut archivos_ok = 0usize;
        let mut errores: Vec<String> = Vec::new();

        for ruta in rutas {
            match extraer_texto_pdf(ruta) {
                Ok(texto) => match parsear_horarios_unisabana(&texto) {
                    Ok(nuevas_materias) => {
                        total_procesadas += nuevas_materias.len();
                        acumular_materias(&mut self.materias, nuevas_materias);
                        archivos_ok += 1;
                    }
                    Err(e) => errores.push(format!("{}: {e}", ruta.display())),
                },
                Err(e) => errores.push(format!("{}: {e}", ruta.display())),
            }
        }

        if archivos_ok > 0 {
            self.persistir_estado_interno();
            self.mensaje_estado = format!(
                "{} PDF(s) importado(s) ({} materia(s) procesadas). Catálogo total: {} materia(s). Presiona 'Generar Opciones' para ver horarios.",
                archivos_ok,
                total_procesadas,
                self.materias.len()
            );
        }

        if errores.is_empty() {
            self.error_mensaje = None;
        } else {
            self.error_mensaje = Some(errores.join(" | "));
        }
    }

    /// Genera las combinaciones válidas de horarios según las preferencias y exclusiones actuales.
    pub fn recalcular_horarios(&mut self) {
        if self.materias.is_empty() {
            self.error_mensaje =
                Some("No hay materias cargadas para generar horarios.".to_string());
            self.horarios_propuestos.clear();
            self.vista_calendario = VistaCalendario::Ninguno;
            return;
        }

        self.horarios_propuestos = generar_horarios(&self.materias, &self.preferencias, 50);
        self.horario_seleccionado = 0;

        if self.horarios_propuestos.is_empty() {
            self.vista_calendario = VistaCalendario::Ninguno;
            self.mensaje_estado =
                "No se encontraron combinaciones viables sin choques con los filtros actuales."
                    .to_string();
            self.error_mensaje = None;
        } else {
            self.vista_calendario = VistaCalendario::Propuesto(0);
            self.pestana_principal = PestanaPrincipal::Planificador;
            self.pestana_lateral = PestanaLateral::Opciones;
            self.mensaje_estado = format!(
                "Se generaron {} opciones válidas de horario.",
                self.horarios_propuestos.len()
            );
            self.error_mensaje = None;
        }
    }

    /// Guarda el estado actual en el archivo JSON local.
    pub fn persistir_estado(&mut self) {
        if self.persistir_estado_interno() {
            self.mensaje_estado = "Datos guardados localmente con éxito.".to_string();
            self.error_mensaje = None;
        }
    }

    fn persistir_estado_interno(&mut self) -> bool {
        let datos = AppStateData {
            materias: self.materias.clone(),
            preferencias: self.preferencias.clone(),
            horarios_guardados: self.horarios_guardados.clone(),
        };

        match guardar_datos(&self.ruta_datos, &datos) {
            Ok(_) => true,
            Err(e) => {
                self.error_mensaje = Some(format!("Error al guardar datos: {e}"));
                false
            }
        }
    }

    /// Guarda la opción de horario generada que se está visualizando actualmente, incluyendo su nota opcional.
    pub fn guardar_horario_actual(&mut self) {
        let idx = match self.vista_calendario {
            VistaCalendario::Propuesto(i) => i,
            _ => self.horario_seleccionado,
        };

        let Some(propuesto) = self.horarios_propuestos.get(idx) else {
            self.error_mensaje =
                Some("Genera y selecciona un horario antes de guardarlo.".to_string());
            return;
        };

        let nombre = if self.nombre_nuevo_guardado.trim().is_empty() {
            format!("Horario {}", self.horarios_guardados.len() + 1)
        } else {
            self.nombre_nuevo_guardado.trim().to_string()
        };
        let nota = self.nota_nuevo_guardado.trim().to_string();

        let selecciones: Vec<(String, String)> = propuesto
            .asignaciones
            .iter()
            .map(|(_, codigo, com)| (codigo.clone(), com.nrc.clone()))
            .collect();

        let guardado = HorarioGuardado {
            nombre: nombre.clone(),
            fecha_creacion: Local::now().format("%Y-%m-%d %H:%M").to_string(),
            selecciones,
            nota,
        };

        self.horarios_guardados.push(guardado);
        self.nombre_nuevo_guardado.clear();
        self.nota_nuevo_guardado.clear();
        if self.persistir_estado_interno() {
            self.mensaje_estado = format!("Horario '{nombre}' guardado correctamente.");
            self.error_mensaje = None;
        }
    }

    /// Actualiza la nota de un horario guardado y la persiste en el archivo JSON local.
    pub fn actualizar_nota_horario_guardado(
        &mut self,
        index: usize,
        nueva_nota: impl Into<String>,
    ) {
        if let Some(guardado) = self.horarios_guardados.get_mut(index) {
            guardado.nota = nueva_nota.into();
            let nombre = guardado.nombre.clone();
            if self.persistir_estado_interno() {
                self.mensaje_estado = format!("Nota del horario '{nombre}' actualizada.");
                self.error_mensaje = None;
            }
        }
    }

    /// Elimina una materia individual del catálogo y actualiza el archivo local.
    pub fn eliminar_materia(&mut self, index: usize) {
        if index >= self.materias.len() {
            return;
        }
        let eliminada = self.materias.remove(index);
        self.preferencias
            .materias_excluidas
            .remove(&eliminada.codigo);
        self.preferencias
            .materias_prioritarias
            .remove(&eliminada.codigo);
        self.preferencias
            .profesores_evitados_por_materia
            .remove(&eliminada.codigo);

        self.horarios_propuestos.clear();
        self.horario_seleccionado = 0;
        if matches!(self.vista_calendario, VistaCalendario::Propuesto(_)) {
            self.vista_calendario = VistaCalendario::Ninguno;
        }

        if self.persistir_estado_interno() {
            self.mensaje_estado = format!(
                "Materia '{}' ({}) eliminada del catálogo.",
                eliminada.nombre, eliminada.codigo
            );
            self.error_mensaje = None;
        }
    }

    /// Elimina un horario guardado individual y actualiza el archivo local.
    pub fn eliminar_horario_guardado(&mut self, index: usize) {
        if index >= self.horarios_guardados.len() {
            return;
        }
        let eliminado = self.horarios_guardados.remove(index);
        match self.vista_calendario {
            VistaCalendario::Guardado(sel) if sel == index => {
                self.vista_calendario = if self.horarios_propuestos.is_empty() {
                    VistaCalendario::Ninguno
                } else {
                    VistaCalendario::Propuesto(self.horario_seleccionado)
                };
            }
            VistaCalendario::Guardado(sel) if sel > index => {
                self.vista_calendario = VistaCalendario::Guardado(sel - 1);
            }
            _ => {}
        }

        if self.persistir_estado_interno() {
            self.mensaje_estado = format!("Horario guardado '{}' eliminado.", eliminado.nombre);
            self.error_mensaje = None;
        }
    }

    /// Borra y reinicia todos los datos en memoria y elimina el JSON local.
    pub fn reiniciar_todo(&mut self) {
        self.materias.clear();
        self.preferencias = PreferenciasHorario::default();
        self.horarios_propuestos.clear();
        self.horario_seleccionado = 0;
        self.horarios_guardados.clear();
        self.vista_calendario = VistaCalendario::Ninguno;
        self.pestana_principal = PestanaPrincipal::Planificador;
        self.nombre_nuevo_guardado.clear();
        self.nota_nuevo_guardado.clear();
        self.confirmando_reinicio = false;

        match eliminar_datos(&self.ruta_datos) {
            Ok(_) => {
                self.mensaje_estado =
                    "Todos los datos fueron borrados y reiniciados correctamente.".to_string();
                self.error_mensaje = None;
            }
            Err(e) => {
                self.error_mensaje = Some(format!("Error al eliminar archivo de datos: {e}"));
            }
        }
    }

    /// Obtiene las asignaciones a dibujar en la cuadrícula semanal según la vista activa.
    fn asignaciones_para_calendario(&self) -> Option<(String, Vec<(String, String, Comision)>)> {
        match self.vista_calendario {
            VistaCalendario::Propuesto(idx) => {
                let p = self.horarios_propuestos.get(idx)?;
                let titulo = format!(
                    "Opción {} de {}  |  Puntaje: {:.1}  |  Huecos: {} min",
                    idx + 1,
                    self.horarios_propuestos.len(),
                    p.puntaje,
                    p.minutos_hueco_totales
                );
                Some((titulo, p.asignaciones.clone()))
            }
            VistaCalendario::Guardado(idx) => {
                let g = self.horarios_guardados.get(idx)?;
                let mut asignaciones = Vec::new();
                for (codigo, nrc) in &g.selecciones {
                    if let Some(m) = self.materias.iter().find(|m| &m.codigo == codigo) {
                        if let Some(c) = m.comisiones.iter().find(|c| &c.nrc == nrc) {
                            asignaciones.push((m.nombre.clone(), m.codigo.clone(), c.clone()));
                        }
                    }
                }
                let titulo = format!("Horario guardado: {} ({})", g.nombre, g.fecha_creacion);
                Some((titulo, asignaciones))
            }
            VistaCalendario::Ninguno => None,
        }
    }

    fn render_panel_materias(&mut self, ui: &mut egui::Ui) {
        if self.materias.is_empty() {
            ui.label("Ninguna materia cargada. Usa 'Cargar PDF de Horarios' para importar archivos de SIGA.");
            return;
        }

        let mut eliminar_idx: Option<usize> = None;
        let mut prefs_modificadas = false;

        egui::ScrollArea::vertical()
            .id_salt("scroll_materias")
            .show(ui, |ui| {
                for (idx, m) in self.materias.iter().enumerate() {
                    let excluida = self.preferencias.materias_excluidas.contains(&m.codigo);
                    let prioritaria = self.preferencias.materias_prioritarias.contains(&m.codigo);

                    let marco = if excluida {
                        Color32::from_rgb(120, 45, 45)
                    } else if prioritaria {
                        Color32::from_rgb(190, 145, 35)
                    } else {
                        ui.visuals().widgets.noninteractive.bg_stroke.color
                    };

                    egui::Frame::group(ui.style())
                        .stroke(Stroke::new(
                            if excluida || prioritaria {
                                1.5_f32
                            } else {
                                1.0_f32
                            },
                            marco,
                        ))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let titulo_color = if excluida {
                                    Color32::GRAY
                                } else {
                                    ui.visuals().strong_text_color()
                                };
                                ui.colored_label(titulo_color, RichText::new(&m.nombre).strong());
                            });

                            ui.small(format!(
                                "Código: {}  |  Créditos: {:.2}  |  Secciones: {}",
                                m.codigo,
                                m.creditos,
                                m.comisiones.len()
                            ));

                            ui.horizontal_wrapped(|ui| {
                                let prio_txt = if prioritaria {
                                    "★ Prioritaria"
                                } else {
                                    "☆ Prioridad"
                                };
                                if ui.selectable_label(prioritaria, prio_txt).clicked() {
                                    if prioritaria {
                                        self.preferencias.materias_prioritarias.remove(&m.codigo);
                                    } else {
                                        self.preferencias
                                            .materias_prioritarias
                                            .insert(m.codigo.clone());
                                    }
                                    prefs_modificadas = true;
                                }

                                let excl_txt = if excluida { "🚫 Excluida" } else { "Excluir" };
                                if ui.selectable_label(excluida, excl_txt).clicked() {
                                    if excluida {
                                        self.preferencias.materias_excluidas.remove(&m.codigo);
                                    } else {
                                        self.preferencias
                                            .materias_excluidas
                                            .insert(m.codigo.clone());
                                    }
                                    prefs_modificadas = true;
                                }

                                if ui.button("🗑 Eliminar").clicked() {
                                    eliminar_idx = Some(idx);
                                }
                            });

                            egui::CollapsingHeader::new(format!(
                                "Comisiones y profesores ({})",
                                m.comisiones.len()
                            ))
                            .id_salt(("comisiones", &m.codigo))
                            .show(ui, |ui| {
                                for com in &m.comisiones {
                                    let nrc_excl =
                                        self.preferencias.nrcs_excluidos.contains(&com.nrc);
                                    let nrc_prio =
                                        self.preferencias.nrcs_prioritarios.contains(&com.nrc);
                                    let mod_tag = com.modalidad.as_deref().unwrap_or("N/A");
                                    let grupo_tag = com.grupo.as_deref().unwrap_or("-");
                                    let resumen_dias: Vec<String> = com
                                        .bloques
                                        .iter()
                                        .map(|b| {
                                            format!(
                                                "{} {}-{}",
                                                b.dia.abreviatura(),
                                                b.hora_inicio.format("%H:%M"),
                                                b.hora_fin.format("%H:%M")
                                            )
                                        })
                                        .collect();

                                    ui.separator();
                                    ui.horizontal_wrapped(|ui| {
                                        ui.strong(format!("{grupo_tag} ({})", com.nrc));
                                        ui.small(format!("[{mod_tag}]"));
                                    });
                                    ui.small(resumen_dias.join(" | "));

                                    ui.horizontal_wrapped(|ui| {
                                        if ui
                                            .selectable_label(
                                                nrc_prio,
                                                if nrc_prio { "★ NRC" } else { "☆ NRC" },
                                            )
                                            .clicked()
                                        {
                                            if nrc_prio {
                                                self.preferencias
                                                    .nrcs_prioritarios
                                                    .remove(&com.nrc);
                                            } else {
                                                self.preferencias
                                                    .nrcs_prioritarios
                                                    .insert(com.nrc.clone());
                                                self.preferencias.nrcs_excluidos.remove(&com.nrc);
                                            }
                                            prefs_modificadas = true;
                                        }

                                        if ui
                                            .selectable_label(
                                                nrc_excl,
                                                if nrc_excl {
                                                    "🚫 NRC Prohibido"
                                                } else {
                                                    "Prohibir NRC"
                                                },
                                            )
                                            .clicked()
                                        {
                                            if nrc_excl {
                                                self.preferencias.nrcs_excluidos.remove(&com.nrc);
                                            } else {
                                                self.preferencias
                                                    .nrcs_excluidos
                                                    .insert(com.nrc.clone());
                                                self.preferencias
                                                    .nrcs_prioritarios
                                                    .remove(&com.nrc);
                                            }
                                            prefs_modificadas = true;
                                        }
                                    });

                                    if let Some(ref prof) = com.profesor {
                                        let prof_excl =
                                            self.preferencias.es_profesor_excluido(prof);
                                        let prof_prio =
                                            self.preferencias.es_profesor_prioritario(prof);
                                        let prof_evitado_mat = self
                                            .preferencias
                                            .es_profesor_evitado_en_materia(&m.codigo, prof);
                                        let cal = self
                                            .preferencias
                                            .calificacion_profesor(prof)
                                            .unwrap_or(CalificacionProfesor::Neutral);

                                        ui.small(format!("Prof: {prof}"));
                                        ui.horizontal_wrapped(|ui| {
                                            if ui
                                                .selectable_label(
                                                    prof_prio,
                                                    if prof_prio { "★ Prof" } else { "☆ Prof" },
                                                )
                                                .clicked()
                                            {
                                                self.preferencias.toggle_profesor_prioritario(prof);
                                                prefs_modificadas = true;
                                            }

                                            if ui
                                                .selectable_label(
                                                    prof_evitado_mat,
                                                    if prof_evitado_mat {
                                                        "⚠ Evitado aquí"
                                                    } else {
                                                        "Evitar en materia"
                                                    },
                                                )
                                                .clicked()
                                            {
                                                self.preferencias
                                                    .toggle_profesor_evitado_en_materia(
                                                        &m.codigo, prof,
                                                    );
                                                prefs_modificadas = true;
                                            }

                                            if ui
                                                .selectable_label(
                                                    prof_excl,
                                                    if prof_excl {
                                                        "🚫 Prof. Prohibido"
                                                    } else {
                                                        "Prohibir Prof."
                                                    },
                                                )
                                                .clicked()
                                            {
                                                self.preferencias.toggle_profesor_excluido(prof);
                                                prefs_modificadas = true;
                                            }

                                            if ui.small_button(cal.etiqueta()).clicked() {
                                                let siguiente = match cal {
                                                    CalificacionProfesor::Neutral => {
                                                        CalificacionProfesor::Bueno
                                                    }
                                                    CalificacionProfesor::Bueno => {
                                                        CalificacionProfesor::Evitar
                                                    }
                                                    CalificacionProfesor::Evitar => {
                                                        CalificacionProfesor::Neutral
                                                    }
                                                };
                                                if siguiente == CalificacionProfesor::Neutral {
                                                    self.preferencias
                                                        .calificaciones_profesores
                                                        .remove(prof);
                                                } else {
                                                    self.preferencias
                                                        .calificaciones_profesores
                                                        .insert(prof.clone(), siguiente);
                                                }
                                                prefs_modificadas = true;
                                            }
                                        });
                                    }
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(idx) = eliminar_idx {
            self.eliminar_materia(idx);
        } else if prefs_modificadas {
            self.persistir_estado_interno();
        }
    }

    fn render_panel_filtros(&mut self, ui: &mut egui::Ui) {
        let mut modificado = false;

        egui::ScrollArea::vertical()
            .id_salt("scroll_filtros")
            .show(ui, |ui| {
                ui.strong("Jornada y huecos");
                if ui
                    .checkbox(
                        &mut self.preferencias.preferir_manana,
                        "Preferir clases en la mañana (≤ 13:00)",
                    )
                    .changed()
                {
                    modificado = true;
                }

                if ui
                    .checkbox(
                        &mut self.preferencias.preferir_sin_huecos,
                        "Reducir al mínimo los huecos entre clases",
                    )
                    .changed()
                {
                    modificado = true;
                }

                if !self.preferencias.preferir_sin_huecos {
                    ui.horizontal(|ui| {
                        ui.label("Máx. huecos semanales (min):");
                        if ui
                            .add(
                                egui::DragValue::new(
                                    &mut self.preferencias.max_minutos_huecos_deseados,
                                )
                                .range(0..=600)
                                .speed(15),
                            )
                            .changed()
                        {
                            modificado = true;
                        }
                    });
                }

                // Rango horario deseado
                let mut h_ini = self
                    .preferencias
                    .rango_inicio
                    .map(|t| t.hour())
                    .unwrap_or(7);
                let mut h_fin = self.preferencias.rango_fin.map(|t| t.hour()).unwrap_or(19);
                ui.horizontal(|ui| {
                    ui.label("Franja preferida:");
                    egui::ComboBox::from_id_salt("combo_hora_ini")
                        .width(70.0)
                        .selected_text(format!("{h_ini:02}:00"))
                        .show_ui(ui, |ui| {
                            for h in 7..=18 {
                                if ui
                                    .selectable_value(&mut h_ini, h, format!("{h:02}:00"))
                                    .clicked()
                                {
                                    self.preferencias.rango_inicio =
                                        NaiveTime::from_hms_opt(h, 0, 0);
                                    modificado = true;
                                }
                            }
                        });
                    ui.label("a");
                    egui::ComboBox::from_id_salt("combo_hora_fin")
                        .width(70.0)
                        .selected_text(format!("{h_fin:02}:00"))
                        .show_ui(ui, |ui| {
                            for h in 8..=19 {
                                if ui
                                    .selectable_value(&mut h_fin, h, format!("{h:02}:00"))
                                    .clicked()
                                {
                                    self.preferencias.rango_fin = NaiveTime::from_hms_opt(h, 0, 0);
                                    modificado = true;
                                }
                            }
                        });
                });

                ui.separator();
                ui.strong("Restricciones de modalidad y carga diaria");

                ui.horizontal(|ui| {
                    ui.label("Clases VIRTUAL:");
                    egui::ComboBox::from_id_salt("combo_virtual")
                        .selected_text(self.preferencias.filtro_virtual.etiqueta())
                        .show_ui(ui, |ui| {
                            for opcion in FiltroVirtual::ALL {
                                if ui
                                    .selectable_value(
                                        &mut self.preferencias.filtro_virtual,
                                        opcion,
                                        opcion.etiqueta(),
                                    )
                                    .clicked()
                                {
                                    modificado = true;
                                }
                            }
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("Máx. clases por día:");
                    let texto_max = match self.preferencias.max_clases_por_dia {
                        None => "Sin límite".to_string(),
                        Some(n) => format!("{n} clase(s)"),
                    };
                    egui::ComboBox::from_id_salt("combo_max_dia")
                        .selected_text(texto_max)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut self.preferencias.max_clases_por_dia,
                                    None,
                                    "Sin límite",
                                )
                                .clicked()
                            {
                                modificado = true;
                            }
                            for n in 1..=6 {
                                if ui
                                    .selectable_value(
                                        &mut self.preferencias.max_clases_por_dia,
                                        Some(n),
                                        format!("{n} clase(s)"),
                                    )
                                    .clicked()
                                {
                                    modificado = true;
                                }
                            }
                        });
                });

                ui.separator();
                ui.strong("Días libres deseados");
                ui.horizontal_wrapped(|ui| {
                    for dia in DiaSemana::ALL {
                        let mut marcado = self.preferencias.dias_libres_deseados.contains(&dia);
                        if ui.checkbox(&mut marcado, dia.abreviatura()).changed() {
                            if marcado {
                                if !self.preferencias.dias_libres_deseados.contains(&dia) {
                                    self.preferencias.dias_libres_deseados.push(dia);
                                }
                            } else {
                                self.preferencias.dias_libres_deseados.retain(|d| *d != dia);
                            }
                            modificado = true;
                        }
                    }
                });

                ui.separator();
                ui.strong("Resumen de exclusiones y prioridades");
                ui.small(format!(
                    "Materias excluidas: {} | prioritarias: {}",
                    self.preferencias.materias_excluidas.len(),
                    self.preferencias.materias_prioritarias.len()
                ));
                ui.small(format!(
                    "NRCs prohibidos: {} | prioritarios: {}",
                    self.preferencias.nrcs_excluidos.len(),
                    self.preferencias.nrcs_prioritarios.len()
                ));
                ui.small(format!(
                    "Profesores prohibidos: {} | prioritarios: {}",
                    self.preferencias.profesores_excluidos.len(),
                    self.preferencias.profesores_prioritarios.len()
                ));

                if ui.button("Limpiar exclusiones y prioridades").clicked() {
                    self.preferencias.materias_excluidas.clear();
                    self.preferencias.materias_prioritarias.clear();
                    self.preferencias.nrcs_excluidos.clear();
                    self.preferencias.nrcs_prioritarios.clear();
                    self.preferencias.profesores_excluidos.clear();
                    self.preferencias.profesores_prioritarios.clear();
                    self.preferencias.profesores_evitados_por_materia.clear();
                    self.preferencias.calificaciones_profesores.clear();
                    modificado = true;
                }
            });

        if modificado {
            self.persistir_estado_interno();
        }
    }

    fn render_panel_opciones(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("scroll_opciones")
            .show(ui, |ui| {
                ui.strong("Opciones generadas");
                if self.horarios_propuestos.is_empty() {
                    ui.label("Presiona 'Generar Opciones' para calcular combinaciones válidas.");
                    return;
                }

                ui.horizontal(|ui| {
                    if ui.button("◀ Anterior").clicked() && self.horario_seleccionado > 0 {
                        self.horario_seleccionado -= 1;
                        self.vista_calendario =
                            VistaCalendario::Propuesto(self.horario_seleccionado);
                    }
                    ui.label(format!(
                        "{} / {}",
                        self.horario_seleccionado + 1,
                        self.horarios_propuestos.len()
                    ));
                    if ui.button("Siguiente ▶").clicked()
                        && self.horario_seleccionado + 1 < self.horarios_propuestos.len()
                    {
                        self.horario_seleccionado += 1;
                        self.vista_calendario =
                            VistaCalendario::Propuesto(self.horario_seleccionado);
                    }
                });

                if let Some(propuesto) = self.horarios_propuestos.get(self.horario_seleccionado) {
                    ui.small(format!("Puntaje: {:.1}", propuesto.puntaje));
                    ui.small(format!(
                        "Huecos totales: {} min",
                        propuesto.minutos_hueco_totales
                    ));
                    let libres: Vec<&str> =
                        propuesto.dias_libres.iter().map(|d| d.nombre()).collect();
                    ui.small(format!(
                        "Días libres: {}",
                        if libres.is_empty() {
                            "Ninguno".to_string()
                        } else {
                            libres.join(", ")
                        }
                    ));

                    ui.add_space(6.0);
                    ui.group(|ui| {
                        ui.small(RichText::new("Guardar opción actual").strong());
                        ui.add(
                            egui::TextEdit::singleline(&mut self.nombre_nuevo_guardado)
                                .hint_text("Nombre del horario (opcional)")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut self.nota_nuevo_guardado)
                                .hint_text("Nota opcional (ej. mejor profesor, viernes libre...)")
                                .desired_rows(2)
                                .desired_width(f32::INFINITY),
                        );
                        if ui.button("💾 Guardar horario").clicked() {
                            self.guardar_horario_actual();
                        }
                    });
                }

                ui.add_space(6.0);
                let total = self.horarios_propuestos.len();
                for idx in 0..total {
                    let p = &self.horarios_propuestos[idx];
                    let seleccionado = matches!(
                        self.vista_calendario,
                        VistaCalendario::Propuesto(sel) if sel == idx
                    );
                    let resumen = format!(
                        "Opción {} — {:.1} pts ({} min hueco)",
                        idx + 1,
                        p.puntaje,
                        p.minutos_hueco_totales
                    );
                    if ui.selectable_label(seleccionado, resumen).clicked() {
                        self.horario_seleccionado = idx;
                        self.vista_calendario = VistaCalendario::Propuesto(idx);
                    }
                }
            });
    }

    fn render_panel_horarios_guardados(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(format!(
                "Horarios Guardados ({})",
                self.horarios_guardados.len()
            ))
            .font(FontId::new(
                16.0,
                FontFamily::Name(INTER_BOLD_FAMILY.into()),
            )),
        );
        ui.separator();

        if self.horarios_guardados.is_empty() {
            ui.label(
                "Aún no has guardado ningún horario. Ve a la pestaña 'Planificador', genera opciones y guarda tus favoritos con una nota.",
            );
            return;
        }

        let mut eliminar_guardado_idx: Option<usize> = None;
        let mut guardar_nota_idx: Option<usize> = None;
        let mut nota_editada = false;

        egui::ScrollArea::vertical()
            .id_salt("scroll_horarios_guardados")
            .show(ui, |ui| {
                let total = self.horarios_guardados.len();
                for idx in 0..total {
                    let activo = matches!(
                        self.vista_calendario,
                        VistaCalendario::Guardado(sel) if sel == idx
                    );

                    let marco = if activo {
                        Color32::from_rgb(80, 175, 255)
                    } else {
                        ui.visuals().widgets.noninteractive.bg_stroke.color
                    };

                    egui::Frame::group(ui.style())
                        .stroke(Stroke::new(if activo { 1.5_f32 } else { 1.0_f32 }, marco))
                        .show(ui, |ui| {
                            let materias = &self.materias;
                            let g = &mut self.horarios_guardados[idx];

                            ui.horizontal_wrapped(|ui| {
                                ui.strong(&g.nombre);
                                ui.small(format!("({})", g.fecha_creacion));
                                if activo {
                                    ui.colored_label(
                                        Color32::from_rgb(80, 175, 255),
                                        RichText::new("● En calendario").small().strong(),
                                    );
                                }
                            });

                            ui.add_space(2.0);
                            ui.small(
                                RichText::new(format!(
                                    "Materias / NRCs ({}):",
                                    g.selecciones.len()
                                ))
                                .strong(),
                            );

                            for (codigo, nrc) in &g.selecciones {
                                let detalle = if let Some(mat) =
                                    materias.iter().find(|m| &m.codigo == codigo)
                                {
                                    if let Some(com) = mat.comisiones.iter().find(|c| &c.nrc == nrc)
                                    {
                                        if let Some(ref prof) = com.profesor {
                                            format!(
                                                "• {} — {} | NRC {} ({})",
                                                codigo, mat.nombre, nrc, prof
                                            )
                                        } else {
                                            format!("• {} — {} | NRC {}", codigo, mat.nombre, nrc)
                                        }
                                    } else {
                                        format!(
                                            "• {} — {} | NRC {} (NRC no presente en catálogo)",
                                            codigo, mat.nombre, nrc
                                        )
                                    }
                                } else {
                                    format!(
                                        "• {} | NRC {} (materia no cargada en catálogo)",
                                        codigo, nrc
                                    )
                                };
                                ui.small(detalle);
                            }

                            ui.add_space(4.0);
                            ui.small(RichText::new("Nota:").strong());
                            let resp = ui.add(
                                egui::TextEdit::multiline(&mut g.nota)
                                    .id_salt(("nota_guardado", idx))
                                    .hint_text("Agrega o edita una nota para este horario...")
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            );
                            if resp.changed() {
                                nota_editada = true;
                            }

                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .selectable_label(activo, "📅 Ver en calendario")
                                    .clicked()
                                {
                                    self.vista_calendario = VistaCalendario::Guardado(idx);
                                }
                                if ui.button("💾 Guardar nota").clicked() {
                                    guardar_nota_idx = Some(idx);
                                }
                                if ui.button("🗑 Eliminar").clicked() {
                                    eliminar_guardado_idx = Some(idx);
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
            });

        if let Some(idx) = eliminar_guardado_idx {
            self.eliminar_horario_guardado(idx);
        } else if let Some(idx) = guardar_nota_idx {
            let nota_limpia = self.horarios_guardados[idx].nota.trim().to_string();
            self.actualizar_nota_horario_guardado(idx, nota_limpia);
        } else if nota_editada {
            self.persistir_estado_interno();
        }
    }

    /// Dibuja la cuadrícula semanal fija de 07:00 a 19:00 (Lunes a Sábado).
    fn render_cuadricula_calendario(&self, ui: &mut egui::Ui) {
        let vista_actual = self.asignaciones_para_calendario();

        if let Some((ref titulo, _)) = vista_actual {
            ui.colored_label(
                Color32::from_rgb(80, 175, 255),
                RichText::new(titulo).strong(),
            );
            if let VistaCalendario::Guardado(idx) = self.vista_calendario {
                if let Some(g) = self.horarios_guardados.get(idx) {
                    let nota = g.nota.trim();
                    if !nota.is_empty() {
                        ui.small(
                            RichText::new(format!("Nota: {nota}"))
                                .italics()
                                .color(Color32::from_rgb(225, 215, 160)),
                        );
                    }
                }
            }
        } else {
            let mensaje_vacio = match self.pestana_principal {
                PestanaPrincipal::Planificador => {
                    "Calendario listo. Carga tus PDFs y presiona 'Generar Opciones' para visualizar un horario aquí."
                }
                PestanaPrincipal::HorariosGuardados => {
                    "Selecciona 'Ver en calendario' en cualquiera de tus horarios guardados para visualizarlo aquí (07:00 - 19:00)."
                }
            };
            ui.colored_label(Color32::GRAY, mensaje_vacio);
        }
        ui.add_space(6.0);

        const HORA_INICIO_GRID: f32 = 7.0;
        const HORA_FIN_GRID: f32 = 19.0;
        const TOTAL_HORAS: usize = 12; // 07:00 .. 19:00
        const ANCHO_COL_HORA: f32 = 58.0;
        const ALTO_HORA: f32 = 46.0;
        const ALTO_ENCABEZADO: f32 = 28.0;

        let paleta = [
            Color32::from_rgb(41, 98, 155),
            Color32::from_rgb(46, 125, 91),
            Color32::from_rgb(132, 82, 160),
            Color32::from_rgb(176, 102, 42),
            Color32::from_rgb(35, 130, 145),
            Color32::from_rgb(158, 66, 92),
            Color32::from_rgb(92, 118, 52),
        ];

        let mut colores_materia: HashMap<String, Color32> = HashMap::new();
        if let Some((_, ref asignaciones)) = vista_actual {
            for (idx, (_, codigo, _)) in asignaciones.iter().enumerate() {
                colores_materia
                    .entry(codigo.clone())
                    .or_insert_with(|| paleta[idx % paleta.len()]);
            }
        }

        egui::ScrollArea::vertical()
            .id_salt("scroll_calendario_grid")
            .show(ui, |ui| {
                let ancho_disponible = ui.available_width().max(640.0);
                let alto_total = ALTO_ENCABEZADO + (TOTAL_HORAS as f32) * ALTO_HORA + 12.0;

                let (rect_total, _) = ui.allocate_exact_size(
                    Vec2::new(ancho_disponible, alto_total),
                    egui::Sense::hover(),
                );

                let painter = ui.painter_at(rect_total);
                let ancho_dias = (rect_total.width() - ANCHO_COL_HORA).max(300.0);
                let ancho_col_dia = ancho_dias / 6.0;

                let grid_top = rect_total.top() + ALTO_ENCABEZADO;
                let grid_bottom = grid_top + (TOTAL_HORAS as f32) * ALTO_HORA;
                let grid_left = rect_total.left() + ANCHO_COL_HORA;
                let grid_right = rect_total.right();

                let color_linea = Color32::from_gray(70);
                let color_linea_suave = Color32::from_gray(48);
                let color_header_bg = Color32::from_gray(38);
                let color_texto_hora = if ui.visuals().dark_mode {
                    Color32::from_gray(225)
                } else {
                    Color32::from_gray(30)
                };

                // Fondo de encabezados de días
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(rect_total.left(), rect_total.top()),
                        Pos2::new(grid_right, grid_top),
                    ),
                    CornerRadius::ZERO,
                    color_header_bg,
                );

                painter.text(
                    Pos2::new(
                        rect_total.left() + ANCHO_COL_HORA * 0.5,
                        rect_total.top() + ALTO_ENCABEZADO * 0.5,
                    ),
                    egui::Align2::CENTER_CENTER,
                    "Hora",
                    FontId::new(12.0, FontFamily::Name(INTER_BOLD_FAMILY.into())),
                    Color32::LIGHT_GRAY,
                );

                // Encabezados y líneas verticales de Lunes a Sábado
                for (i, dia) in DiaSemana::ALL.iter().enumerate() {
                    let x0 = grid_left + (i as f32) * ancho_col_dia;
                    let x1 = x0 + ancho_col_dia;
                    painter.text(
                        Pos2::new((x0 + x1) * 0.5, rect_total.top() + ALTO_ENCABEZADO * 0.5),
                        egui::Align2::CENTER_CENTER,
                        dia.nombre(),
                        FontId::new(13.0, FontFamily::Name(INTER_BOLD_FAMILY.into())),
                        Color32::WHITE,
                    );
                    painter.line_segment(
                        [Pos2::new(x0, rect_total.top()), Pos2::new(x0, grid_bottom)],
                        Stroke::new(1.0_f32, color_linea),
                    );
                }
                painter.line_segment(
                    [
                        Pos2::new(grid_right, rect_total.top()),
                        Pos2::new(grid_right, grid_bottom),
                    ],
                    Stroke::new(1.0_f32, color_linea),
                );

                // Recorte estricto por debajo del encabezado para evitar que "07:00" invada "Hora"
                let horas_clip_rect = Rect::from_min_max(
                    Pos2::new(rect_total.left(), grid_top),
                    Pos2::new(grid_left, rect_total.bottom()),
                );
                let horas_painter = painter.with_clip_rect(horas_clip_rect);

                // Líneas horizontales y etiquetas de hora de 07:00 a 19:00
                for h_idx in 0..=TOTAL_HORAS {
                    let y = grid_top + (h_idx as f32) * ALTO_HORA;
                    let hora = 7 + h_idx;
                    let x_inicio_linea = if h_idx == 0 {
                        rect_total.left()
                    } else {
                        grid_left
                    };
                    painter.line_segment(
                        [Pos2::new(x_inicio_linea, y), Pos2::new(grid_right, y)],
                        Stroke::new(1.0_f32, color_linea),
                    );
                    if h_idx < TOTAL_HORAS {
                        painter.line_segment(
                            [
                                Pos2::new(grid_left, y + ALTO_HORA * 0.5),
                                Pos2::new(grid_right, y + ALTO_HORA * 0.5),
                            ],
                            Stroke::new(0.5_f32, color_linea_suave),
                        );
                    }

                    let (y_etiqueta, alineacion) = if h_idx < TOTAL_HORAS {
                        (y + 4.0, egui::Align2::RIGHT_TOP)
                    } else {
                        (y - 3.0, egui::Align2::RIGHT_BOTTOM)
                    };
                    horas_painter.text(
                        Pos2::new(rect_total.left() + ANCHO_COL_HORA - 6.0, y_etiqueta),
                        alineacion,
                        format!("{hora:02}:00"),
                        FontId::proportional(11.5),
                        color_texto_hora,
                    );
                }

                // Bloques de clase del horario seleccionado
                if let Some((_, ref asignaciones)) = vista_actual {
                    for (nombre_materia, codigo_materia, comision) in asignaciones {
                        let bg = colores_materia
                            .get(codigo_materia)
                            .copied()
                            .unwrap_or(paleta[0]);

                        for b in &comision.bloques {
                            let col_idx = b.dia.indice() as f32;
                            let x0 = grid_left + col_idx * ancho_col_dia + 3.0;
                            let x1 = grid_left + (col_idx + 1.0) * ancho_col_dia - 3.0;

                            let start_hours = (b.hora_inicio.hour() as f32)
                                + (b.hora_inicio.minute() as f32) / 60.0;
                            let end_hours =
                                (b.hora_fin.hour() as f32) + (b.hora_fin.minute() as f32) / 60.0;

                            let clamped_start = start_hours.clamp(HORA_INICIO_GRID, HORA_FIN_GRID);
                            let clamped_end = end_hours.clamp(HORA_INICIO_GRID, HORA_FIN_GRID);
                            if clamped_end <= clamped_start {
                                continue;
                            }

                            let y0 =
                                grid_top + (clamped_start - HORA_INICIO_GRID) * ALTO_HORA + 1.5;
                            let y1 = grid_top + (clamped_end - HORA_INICIO_GRID) * ALTO_HORA - 1.5;
                            let block_rect =
                                Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));

                            painter.rect_filled(block_rect, CornerRadius::same(6), bg);
                            painter.rect_stroke(
                                block_rect,
                                CornerRadius::same(6),
                                Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                                ),
                                StrokeKind::Inside,
                            );

                            let text_clip = painter.with_clip_rect(block_rect.shrink(4.0));
                            let titulo_corto = format!("{nombre_materia} ({})", comision.nrc);
                            text_clip.text(
                                Pos2::new(block_rect.left() + 5.0, block_rect.top() + 5.0),
                                egui::Align2::LEFT_TOP,
                                titulo_corto,
                                FontId::new(11.5, FontFamily::Name(INTER_BOLD_FAMILY.into())),
                                Color32::WHITE,
                            );

                            let horario_txt = format!(
                                "{} - {}",
                                b.hora_inicio.format("%H:%M"),
                                b.hora_fin.format("%H:%M")
                            );
                            text_clip.text(
                                Pos2::new(block_rect.left() + 5.0, block_rect.top() + 21.0),
                                egui::Align2::LEFT_TOP,
                                horario_txt,
                                FontId::proportional(10.5),
                                Color32::from_gray(235),
                            );

                            if let Some(ref aula) = b.aula {
                                if block_rect.height() >= 48.0 {
                                    text_clip.text(
                                        Pos2::new(block_rect.left() + 5.0, block_rect.top() + 36.0),
                                        egui::Align2::LEFT_TOP,
                                        aula,
                                        FontId::proportional(10.0),
                                        Color32::from_gray(220),
                                    );
                                }
                            }

                            if let Some(ref prof) = comision.profesor {
                                if block_rect.height() >= 66.0 {
                                    text_clip.text(
                                        Pos2::new(block_rect.left() + 5.0, block_rect.top() + 50.0),
                                        egui::Align2::LEFT_TOP,
                                        prof,
                                        FontId::proportional(9.5),
                                        Color32::from_gray(215),
                                    );
                                }
                            }

                            let resp = ui.interact(
                                block_rect,
                                ui.id().with((
                                    "bloque",
                                    codigo_materia,
                                    &comision.nrc,
                                    b.dia.indice(),
                                    b.hora_inicio.num_seconds_from_midnight(),
                                )),
                                egui::Sense::hover(),
                            );
                            resp.on_hover_ui(|ui| {
                                render_tooltip_bloque(
                                    ui,
                                    nombre_materia,
                                    codigo_materia,
                                    comision,
                                    b,
                                );
                            });
                        }
                    }
                }
            });
    }

    fn render_pestanas_principales(&mut self, ui: &mut egui::Ui) {
        let es_dark = ui.visuals().dark_mode;
        let pestanas = [
            (PestanaPrincipal::Planificador, "Planificador".to_string()),
            (
                PestanaPrincipal::HorariosGuardados,
                format!("Horarios Guardados ({})", self.horarios_guardados.len()),
            ),
        ];

        ui.horizontal(|ui| {
            for (tab, etiqueta) in pestanas {
                let activa = self.pestana_principal == tab;
                let (fill, stroke_color, text_color) = if activa {
                    if es_dark {
                        (
                            Color32::from_gray(85),
                            Color32::from_gray(150),
                            Color32::WHITE,
                        )
                    } else {
                        (
                            Color32::from_gray(198),
                            Color32::from_gray(95),
                            Color32::from_gray(20),
                        )
                    }
                } else if es_dark {
                    (
                        Color32::from_gray(46),
                        Color32::from_gray(72),
                        Color32::from_gray(175),
                    )
                } else {
                    (
                        Color32::from_gray(238),
                        Color32::from_gray(200),
                        Color32::from_gray(90),
                    )
                };

                let font_family = if activa {
                    FontFamily::Name(INTER_BOLD_FAMILY.into())
                } else {
                    FontFamily::Proportional
                };

                let boton = egui::Button::new(
                    RichText::new(etiqueta)
                        .font(FontId::new(13.5, font_family))
                        .color(text_color),
                )
                .fill(fill)
                .stroke(Stroke::new(
                    if activa { 1.5_f32 } else { 1.0_f32 },
                    stroke_color,
                ))
                .corner_radius(CornerRadius::same(4));

                if ui.add(boton).clicked() {
                    self.pestana_principal = tab;
                }
            }
        });
    }
}

fn render_tooltip_bloque(
    ui: &mut egui::Ui,
    nombre: &str,
    codigo: &str,
    comision: &Comision,
    b: &BloqueHorario,
) {
    ui.strong(nombre);
    ui.small(format!("Código: {codigo} | NRC: {}", comision.nrc));
    if let Some(ref grupo) = comision.grupo {
        ui.small(format!("Sección: {grupo}"));
    }
    if let Some(ref mod_str) = comision.modalidad {
        ui.small(format!("Modalidad: {mod_str}"));
    }
    ui.label(format!(
        "{} {} - {}",
        b.dia.nombre(),
        b.hora_inicio.format("%H:%M"),
        b.hora_fin.format("%H:%M")
    ));
    if let Some(ref aula) = b.aula {
        ui.small(format!("Salón: {aula}"));
    }
    if let Some(ref prof) = comision.profesor {
        ui.small(format!("Profesor: {prof}"));
    }
    if let Some(ref fechas) = b.fechas {
        ui.small(format!("Fechas: {fechas}"));
    }
}

impl eframe::App for HorariosApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Barra superior de herramientas y navegación por pestañas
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

                if !self.confirmando_reinicio {
                    if ui.button("🗑 Reiniciar Todo").clicked() {
                        self.confirmando_reinicio = true;
                    }
                } else {
                    ui.colored_label(Color32::LIGHT_RED, "¿Borrar todo?");
                    if ui.button("Sí, borrar todo").clicked() {
                        self.reiniciar_todo();
                    }
                    if ui.button("Cancelar").clicked() {
                        self.confirmando_reinicio = false;
                    }
                }
            });

            ui.separator();

            // Navegación por pestañas principales: Planificador vs Horarios Guardados
            self.render_pestanas_principales(ui);

            ui.horizontal_wrapped(|ui| {
                ui.small(&self.mensaje_estado);
                if let Some(ref err) = self.error_mensaje {
                    ui.colored_label(Color32::RED, err);
                }
            });
        });

        match self.pestana_principal {
            PestanaPrincipal::Planificador => {
                // Panel lateral izquierdo: Materias, Filtros y Opciones
                egui::SidePanel::left("panel_izquierdo")
                    .resizable(true)
                    .default_width(350.0)
                    .min_width(300.0)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.selectable_value(
                                &mut self.pestana_lateral,
                                PestanaLateral::Materias,
                                format!("Materias ({})", self.materias.len()),
                            );
                            ui.selectable_value(
                                &mut self.pestana_lateral,
                                PestanaLateral::Filtros,
                                "Filtros",
                            );
                            ui.selectable_value(
                                &mut self.pestana_lateral,
                                PestanaLateral::Opciones,
                                format!("Opciones ({})", self.horarios_propuestos.len()),
                            );
                        });
                        ui.separator();

                        match self.pestana_lateral {
                            PestanaLateral::Materias => self.render_panel_materias(ui),
                            PestanaLateral::Filtros => self.render_panel_filtros(ui),
                            PestanaLateral::Opciones => self.render_panel_opciones(ui),
                        }
                    });
            }
            PestanaPrincipal::HorariosGuardados => {
                // Panel lateral dedicado a los Horarios Guardados y edición de notas
                egui::SidePanel::left("panel_horarios_guardados")
                    .resizable(true)
                    .default_width(430.0)
                    .min_width(320.0)
                    .show(ctx, |ui| {
                        self.render_panel_horarios_guardados(ui);
                    });
            }
        }

        // Panel central: Cuadrícula Semanal fija 07:00 - 19:00 (Lunes a Sábado)
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(
                RichText::new("Calendario Semanal (07:00 - 19:00)").font(FontId::new(
                    20.0,
                    FontFamily::Name(INTER_BOLD_FAMILY.into()),
                )),
            );
            ui.separator();
            self.render_cuadricula_calendario(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::path::Path;

    #[test]
    fn test_flujo_importacion_calendario_guardado_y_reinicio() {
        let tmp_file = env::temp_dir().join("test_ui_flujo_horarios.json");
        let _ = std::fs::remove_file(&tmp_file);

        let mut app = HorariosApp::desde_ruta(tmp_file.clone());
        assert!(app.materias.is_empty());
        assert_eq!(app.vista_calendario, VistaCalendario::Ninguno);
        assert_eq!(app.pestana_principal, PestanaPrincipal::Planificador);

        let analitica = Path::new("samples/Analitica.pdf");
        let software = Path::new("samples/Software.pdf");
        if analitica.exists() && software.exists() {
            app.importar_pdfs_desde_rutas(&[analitica.to_path_buf(), software.to_path_buf()]);
            assert_eq!(app.materias.len(), 2);
            // Al importar NO se vuelcan todas las secciones en el calendario
            assert_eq!(app.vista_calendario, VistaCalendario::Ninguno);
            assert!(app.asignaciones_para_calendario().is_none());
            assert!(tmp_file.exists());

            // Generar horarios -> ahora sí se muestra el horario en el calendario
            app.recalcular_horarios();
            assert!(!app.horarios_propuestos.is_empty());
            assert_eq!(app.vista_calendario, VistaCalendario::Propuesto(0));
            let (_, asig) = app
                .asignaciones_para_calendario()
                .expect("Debe existir horario activo en calendario");
            assert_eq!(asig.len(), 2);

            // Guardar horario con nota, editar nota y verificar persistencia al recargar
            app.nombre_nuevo_guardado = "Mi Opcion 1".to_string();
            app.nota_nuevo_guardado = "Nota inicial del horario".to_string();
            app.guardar_horario_actual();
            assert_eq!(app.horarios_guardados.len(), 1);
            assert_eq!(app.horarios_guardados[0].nota, "Nota inicial del horario");
            assert!(app.nota_nuevo_guardado.is_empty());

            app.actualizar_nota_horario_guardado(0, "Nota actualizada con profesor preferido");
            let app_recargada = HorariosApp::desde_ruta(tmp_file.clone());
            assert_eq!(app_recargada.horarios_guardados.len(), 1);
            assert_eq!(
                app_recargada.horarios_guardados[0].nota,
                "Nota actualizada con profesor preferido"
            );

            // Cargar horario guardado en el calendario semanal
            app.vista_calendario = VistaCalendario::Guardado(0);
            let (titulo_guardado, asig_guardado) = app
                .asignaciones_para_calendario()
                .expect("Debe poder visualizarse el horario guardado");
            assert!(titulo_guardado.contains("Mi Opcion 1"));
            assert_eq!(asig_guardado.len(), 2);

            // Eliminar horario guardado
            app.eliminar_horario_guardado(0);
            assert!(app.horarios_guardados.is_empty());

            // Eliminar una materia individual
            app.eliminar_materia(0);
            assert_eq!(app.materias.len(), 1);
            assert!(app.horarios_propuestos.is_empty());
            assert_eq!(app.vista_calendario, VistaCalendario::Ninguno);

            // Reiniciar todo limpia memoria y elimina el JSON
            app.reiniciar_todo();
            assert!(app.materias.is_empty());
            assert!(app.horarios_guardados.is_empty());
            assert!(!tmp_file.exists());
        }
    }
}
