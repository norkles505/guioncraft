//! Pantalla "Archivo" al estilo de WordCraft: menu lateral azul y la pagina elegida al lado.
//! Tambien guarda la lista de guiones recientes (`recientes.json`, aparte de `config.json`
//! para no pisar la configuracion del servidor MCP).

use std::path::{Path, PathBuf};

use egui::{Color32, FontFamily, FontId, Rect, RichText, Sense, TextureHandle, Ui, pos2, vec2};

use crate::iconos::iconos;
use crate::{AccionArchivo, FUENTE_SANS_NEGRITA, GuionCraft, Pestana, paleta};

/// Cuantos guiones recientes se recuerdan.
const MAX_RECIENTES: usize = 10;

/// La pagina que se ve a la derecha del menu.
#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum PaginaArchivo {
    #[default]
    Inicio,
    Abrir,
    Exportar,
}

/// Lo que se toco en el menu lateral.
#[derive(Clone, Copy)]
enum Opcion {
    Pagina(PaginaArchivo),
    Accion(AccionArchivo),
}

fn ruta_recientes() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("GuionCraft").join("recientes.json"))
}

pub(crate) fn cargar_recientes() -> Vec<PathBuf> {
    ruta_recientes()
        .and_then(|r| std::fs::read_to_string(r).ok())
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

fn negrita(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name(FUENTE_SANS_NEGRITA.into()))
}

fn pintar_icono(ui: &Ui, icono: &TextureHandle, centro: egui::Pos2, lado: f32, color: Color32) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(icono.id(), Rect::from_center_size(centro, vec2(lado, lado)), uv, color);
}

fn titulo_pagina(ui: &mut Ui, texto: &str) {
    ui.label(RichText::new(texto).font(negrita(26.0)));
    ui.add_space(16.0);
}

impl GuionCraft {
    /// Pone `ruta` al principio de los recientes y guarda la lista.
    pub(crate) fn recordar_reciente(&mut self, ruta: &Path) {
        self.recientes.retain(|r| r != ruta);
        self.recientes.insert(0, ruta.to_path_buf());
        self.recientes.truncate(MAX_RECIENTES);
        let Some(destino) = ruta_recientes() else { return };
        if let Some(carpeta) = destino.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let lista: Vec<String> = self.recientes.iter().map(|r| r.to_string_lossy().into_owned()).collect();
        let _ = std::fs::write(destino, serde_json::json!(lista).to_string());
    }

    /// Carga el guion de `ruta` y, si se pudo, vuelve a la hoja.
    pub(crate) fn abrir_ruta(&mut self, ruta: PathBuf) {
        let cargado = std::fs::read_to_string(&ruta).map_err(|e| e.to_string()).and_then(|s| self.desde_json(&s));
        match cargado {
            Ok(()) => {
                self.json_guardado = self.a_json();
                self.recordar_reciente(&ruta);
                self.ruta = Some(ruta);
                self.mensaje = format!("Abierto: {}", self.nombre_archivo());
                self.pestana = Pestana::Inicio;
            }
            Err(e) => self.mensaje = format!("No se pudo abrir: {e}"),
        }
    }

    /// La pantalla Archivo completa (ocupa el lugar de la cinta, la hoja y las notas).
    pub(crate) fn pantalla_archivo(&mut self, ui: &mut Ui) {
        let p = paleta();
        let ico = iconos(ui.ctx());
        // Azul del menu lateral de WordCraft en cada modo.
        let azul = if self.oscuro { Color32::from_rgb(0x27, 0x31, 0x5C) } else { Color32::from_rgb(0x3B, 0x5B, 0xDB) };
        let mut elegida = None;
        let mut volver = ui.input(|i| i.key_pressed(egui::Key::Escape)) && !self.confirmar_cierre;

        egui::Panel::left("archivo_menu")
            .exact_size(200.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(azul).inner_margin(egui::Margin { left: 0, right: 0, top: 12, bottom: 12 }))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (r, _) = ui.allocate_exact_size(vec2(200.0, 40.0), Sense::hover());
                let centro = pos2(r.min.x + 26.0, r.center().y);
                let atras = ui.interact(Rect::from_center_size(centro, vec2(28.0, 40.0)), ui.scope_id().with("atras"), Sense::click());
                pintar_icono(ui, &ico.atras, centro, 20.0, Color32::WHITE);
                if atras.on_hover_text("Volver (Esc)").clicked() {
                    volver = true;
                }
                ui.add_space(6.0);
                let opciones = [
                    ("Inicio", &ico.inicio, Opcion::Pagina(PaginaArchivo::Inicio)),
                    ("Nuevo", &ico.nuevo, Opcion::Accion(AccionArchivo::Nuevo)),
                    ("Abrir", &ico.abrir, Opcion::Pagina(PaginaArchivo::Abrir)),
                    ("Guardar", &ico.guardar, Opcion::Accion(AccionArchivo::Guardar)),
                    ("Guardar como", &ico.guardar_como, Opcion::Accion(AccionArchivo::GuardarComo)),
                    ("Exportar", &ico.exportar, Opcion::Pagina(PaginaArchivo::Exportar)),
                ];
                for (nombre, icono, opcion) in opciones {
                    let (r, resp) = ui.allocate_exact_size(vec2(200.0, 38.0), Sense::click());
                    let activa = matches!(opcion, Opcion::Pagina(pagina) if pagina == self.pagina_archivo);
                    if activa {
                        ui.painter().rect_filled(r, 0.0, Color32::from_white_alpha(46));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, 0.0, Color32::from_white_alpha(26));
                    }
                    pintar_icono(ui, icono, pos2(r.min.x + 31.0, r.center().y), 18.0, Color32::WHITE);
                    let fuente = if activa { negrita(14.0) } else { FontId::proportional(14.0) };
                    ui.painter().text(pos2(r.min.x + 52.0, r.center().y), egui::Align2::LEFT_CENTER, nombre, fuente, Color32::WHITE);
                    if resp.clicked() {
                        elegida = Some(opcion);
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.cinta).inner_margin(egui::Margin::symmetric(40, 30)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.pagina_archivo {
                    PaginaArchivo::Inicio => self.archivo_inicio(ui),
                    PaginaArchivo::Abrir => self.archivo_abrir(ui),
                    PaginaArchivo::Exportar => self.archivo_exportar(ui),
                });
            });

        match elegida {
            Some(Opcion::Pagina(pagina)) => self.pagina_archivo = pagina,
            Some(Opcion::Accion(accion)) => self.archivo_pendiente = Some(accion),
            None => {}
        }
        if volver {
            self.pestana = Pestana::Inicio;
            self.devolver_foco = true;
        }
        if elegida.is_some() || volver || self.archivo_pendiente.is_some() {
            ui.ctx().request_repaint();
        }
    }

    fn archivo_inicio(&mut self, ui: &mut Ui) {
        let p = paleta();
        titulo_pagina(ui, "Inicio");
        // Miniatura "Guion en blanco".
        let (r, resp) = ui.allocate_exact_size(vec2(150.0, 214.0), Sense::click());
        let hoja = Rect::from_min_size(r.min, vec2(150.0, 194.0));
        let borde = if resp.hovered() { egui::Stroke::new(2.0, p.app) } else { egui::Stroke::new(1.0, p.borde_fuerte) };
        ui.painter().rect(hoja, 2.0, Color32::WHITE, borde, egui::StrokeKind::Inside);
        ui.painter().text(pos2(r.min.x, hoja.max.y + 4.0), egui::Align2::LEFT_TOP, "Guion en blanco", FontId::proportional(12.5), p.texto);
        if resp.clicked() {
            self.archivo_pendiente = Some(AccionArchivo::Nuevo);
        }
        ui.add_space(24.0);
        self.lista_recientes(ui);
    }

    fn archivo_abrir(&mut self, ui: &mut Ui) {
        titulo_pagina(ui, "Abrir");
        if ui.button(RichText::new("Examinar…").size(14.0)).clicked() {
            self.archivo_pendiente = Some(AccionArchivo::Abrir);
        }
        ui.add_space(18.0);
        self.lista_recientes(ui);
    }

    fn archivo_exportar(&mut self, ui: &mut Ui) {
        titulo_pagina(ui, "Exportar");
        ui.label("El guion limpio, sin las líneas \"Bloque N\" ni las notas.");
        ui.add_space(12.0);
        if ui.button(RichText::new("Exportar texto (.txt)").size(14.0)).clicked() {
            self.archivo_pendiente = Some(AccionArchivo::ExportarTexto);
        }
        ui.add_space(8.0);
        if ui.button(RichText::new("Exportar PDF (.pdf)").size(14.0)).clicked() {
            self.archivo_pendiente = Some(AccionArchivo::ExportarPdf);
        }
        ui.add_space(8.0);
        if ui.button(RichText::new("Copiar texto").size(14.0)).clicked() {
            self.archivo_pendiente = Some(AccionArchivo::CopiarTexto);
        }
    }

    fn lista_recientes(&mut self, ui: &mut Ui) {
        let p = paleta();
        let ico = iconos(ui.ctx());
        ui.label(RichText::new("Recientes").font(negrita(16.0)));
        ui.add_space(6.0);
        if self.recientes.is_empty() {
            ui.label(RichText::new("Aquí aparecerán los guiones que abras o guardes.").color(p.rotulo));
        }
        let mut abrir = None;
        for ruta in &self.recientes {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(700.0), 40.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, p.hover);
            }
            pintar_icono(ui, &ico.nuevo, pos2(r.min.x + 18.0, r.center().y), 22.0, p.texto);
            let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let completa = ruta.to_string_lossy().into_owned();
            let pintor = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            pintor.text(pos2(r.min.x + 40.0, r.min.y + 13.0), egui::Align2::LEFT_CENTER, nombre, FontId::proportional(13.0), p.texto);
            pintor.text(pos2(r.min.x + 40.0, r.min.y + 29.0), egui::Align2::LEFT_CENTER, &completa, FontId::proportional(11.0), p.rotulo);
            if resp.on_hover_text(completa).clicked() {
                abrir = Some(ruta.clone());
            }
        }
        if let Some(ruta) = abrir {
            if self.confirmar_descartar() {
                self.abrir_ruta(ruta);
                ui.ctx().request_repaint();
            }
        }
    }
}
