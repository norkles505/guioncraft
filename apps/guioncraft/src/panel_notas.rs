//! Panel de notas (la columna de la derecha). Cada nota es una linea con un triangulo: un clic
//! en la frase la despliega y lleva a ella en el guion; el triangulo solo abre o cierra. Al
//! desplegarse muestra su comentario, sus links, sus archivos y sus imagenes. El
//! comentario, cada link, archivo o imagen es una tarjeta con una papelera a la derecha para
//! quitarla. Abajo de cada nota estan los iconos para agregar, en este orden: comentario, link,
//! imagen copiada, archivo y, aparte, "pegar lo copiado" (el programa detecta si es un link, la
//! ruta de un archivo, una imagen o un texto). A la derecha esta la X roja para borrar la nota,
//! que antes pregunta si de verdad se quiere borrar.

use egui::{Color32, FontId, RichText};

use crate::{GuionCraft, abrir_imagen, iconos, notas, paleta, youtube};

/// Lo que hay que hacer despues de dibujar el panel (no se puede tocar la lista de notas
/// mientras se recorre).
enum Cambio {
    QuitarComentario(usize),
    QuitarLink(usize, usize),
    QuitarArchivo(usize, usize),
    QuitarImagen(usize, usize),
    PedirComentario(usize),
    PedirLink(usize),
    AgregarLink(usize, String),
    ElegirArchivo(usize),
    PegarImagen(usize, bool),
    PegarLoCopiado(usize),
    Borrar(usize),
    /// Resalta la frase de la nota en el guion y desplaza la hoja hasta ella.
    /// Se pide con un clic en la frase, en la cabecera de la nota.
    Ir(usize),
}

impl GuionCraft {
    /// Panel de la derecha con las notas, ordenadas como aparecen en el guion.
    pub(crate) fn panel_notas(&mut self, ui: &mut egui::Ui) {
        if !self.mostrar_notas {
            return;
        }
        let p = paleta();
        let mut cambios: Vec<Cambio> = Vec::new();
        let mut activa = None;
        egui::Panel::right("notas")
            .frame(egui::Frame::new().fill(p.cinta).inner_margin(egui::Margin::symmetric(12, 10)))
            .show(ui, |ui| {
                ui.set_min_width(280.0);
                ui.label(RichText::new("Notas del video").strong());
                ui.label(RichText::new("Qué poner en cada frase. No salen en el guion ni en el teleprompter.").size(11.0).color(p.rotulo));
                ui.add_space(8.0);
                if self.notas.is_empty() {
                    ui.label(RichText::new("Selecciona una frase y pulsa Insertar → Insertar nota.").color(p.rotulo));
                } else {
                    ui.horizontal(|ui| {
                        if ui.small_button("Desplegar todo").clicked() {
                            for n in &mut self.notas {
                                n.abierta = true;
                            }
                        }
                        if ui.small_button("Contraer todo").clicked() {
                            for n in &mut self.notas {
                                n.abierta = false;
                                n.elegida = false;
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
                let mut orden: Vec<usize> = (0..self.notas.len()).collect();
                orden.sort_by_key(|&i| self.notas[i].ini);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for i in orden {
                        egui::Frame::new()
                            .stroke(if self.notas[i].elegida { egui::Stroke::new(2.0, p.app) } else { egui::Stroke::new(1.0, p.borde) })
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                if std::mem::take(&mut self.notas[i].traer) {
                                    ui.scroll_to_cursor(Some(egui::Align::Min));
                                }
                                self.nota_ui(ui, i, &mut cambios, &mut activa);
                            });
                        ui.add_space(8.0);
                    }
                });
            });
        self.nota_activa = activa;
        // Escribir en el comentario de otra nota le quita el resaltado a la elegida.
        if activa.is_some_and(|i| self.notas.get(i).is_some_and(|n| !n.elegida)) {
            notas::elegir(&mut self.notas, None);
        }
        self.confirmar_borrado(ui.ctx(), &mut cambios);
        for cambio in cambios {
            self.aplicar_cambio(cambio);
        }
    }

    /// Si se toco la X de una nota, pregunta "¿Deseas eliminar la nota?" antes de borrarla.
    /// El numero de la nota pendiente queda guardado en el contexto de egui.
    fn confirmar_borrado(&self, ctx: &egui::Context, cambios: &mut Vec<Cambio>) {
        #[allow(deprecated)]
        let id_pendiente = egui::Id::new("borrar_nota_pendiente");
        let Some(i) = ctx.data(|d| d.get_temp::<usize>(id_pendiente)) else { return };
        if i >= self.notas.len() {
            ctx.data_mut(|d| d.remove_temp::<usize>(id_pendiente));
            return;
        }
        let p = paleta();
        let frase = self.frase_de(i);
        let mut eleccion: Option<bool> = None;
        #[allow(deprecated)]
        let id_dialogo = egui::Id::new("confirmar_borrar_nota");
        let respuesta = egui::Modal::new(id_dialogo).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new("Eliminar nota").strong().color(p.app));
            ui.add_space(8.0);
            if !frase.is_empty() {
                ui.label(RichText::new(format!("“{frase}”")).color(p.rotulo));
                ui.add_space(4.0);
            }
            ui.label("¿Deseas eliminar la nota? Se borra todo lo que tenga dentro.");
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Eliminar").color(p.rojo)).clicked() {
                    eleccion = Some(true);
                }
                if ui.button("Cancelar").clicked() {
                    eleccion = Some(false);
                }
            });
        });
        // Esc o un clic fuera = Cancelar.
        if eleccion.is_none() && respuesta.should_close() {
            eleccion = Some(false);
        }
        if let Some(borrar) = eleccion {
            if borrar {
                cambios.push(Cambio::Borrar(i));
            }
            ctx.data_mut(|d| d.remove_temp::<usize>(id_pendiente));
        }
    }

    /// Dibuja la nota `i`: la cabecera (siempre) y, si esta abierta, su contenido.
    fn nota_ui(&mut self, ui: &mut egui::Ui, i: usize, cambios: &mut Vec<Cambio>, activa: &mut Option<usize>) {
        let p = paleta();
        let frase = self.frase_de(i);
        let (texto_cab, color_cab) = if frase.is_empty() {
            ("(la frase se borró)".to_string(), p.rojo)
        } else {
            (format!("“{frase}”"), p.app)
        };

        // Cabecera: triangulo + frase. Un clic en la linea abre o cierra la nota.
        let resumen = self.notas[i].resumen();
        let ancho_cab = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ancho_cab, 22.0), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, egui::CornerRadius::same(4), p.hover);
        }
        let c = rect.left_center() + egui::vec2(9.0, 0.0);
        let puntos = if self.notas[i].abierta {
            vec![c + egui::vec2(-5.0, -3.0), c + egui::vec2(5.0, -3.0), c + egui::vec2(0.0, 4.0)]
        } else {
            vec![c + egui::vec2(-3.0, -5.0), c + egui::vec2(-3.0, 5.0), c + egui::vec2(4.0, 0.0)]
        };
        ui.painter().add(egui::Shape::convex_polygon(puntos, p.rotulo, egui::Stroke::NONE));
        let mut trabajo = egui::text::LayoutJob::simple(texto_cab, FontId::proportional(13.0), color_cab, (ancho_cab - 26.0).max(20.0));
        trabajo.wrap.max_rows = 1;
        trabajo.wrap.break_anywhere = true;
        let galley = ui.painter().layout_job(trabajo);
        let pos = egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, color_cab);
        if resp.clicked() {
            // El triangulo abre o cierra; la frase abre la nota y lleva a ella en el guion.
            // Si la frase se borro no hay adonde ir: toda la linea abre o cierra.
            let en_triangulo = resp.interact_pointer_pos().is_some_and(|pos| pos.x < rect.left() + 22.0);
            if en_triangulo || frase.is_empty() {
                self.notas[i].abierta = !self.notas[i].abierta;
                if !self.notas[i].abierta {
                    self.notas[i].elegida = false;
                }
            } else {
                self.notas[i].abierta = true;
                cambios.push(Cambio::Ir(i));
            }
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(resumen);

        // Cerrada: solo se ve la cabecera (y no se cargan sus imagenes).
        if !self.notas[i].abierta {
            return;
        }
        ui.add_space(4.0);

        // Comentario: aparece al tocar el icono de comentario (o si la nota ya tenia texto).
        // Si se pega algo con links, los links pasan a su lista.
        if self.notas[i].comentando || !self.notas[i].texto.is_empty() {
            ui.add_space(6.0);
            let quitar = con_papelera(ui, ("comentario", i), |ui| {
                let caja = ui.add(
                    egui::TextEdit::multiline(&mut self.notas[i].texto)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2)
                        .hint_text("Escribe el comentario…"),
                );
                let pego = caja.has_focus()
                    && ui.input(|inp| {
                        inp.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || (inp.modifiers.command && inp.key_pressed(egui::Key::V))
                    });
                if pego {
                    let (resto, links) = notas::separar_enlaces(&self.notas[i].texto);
                    if !links.is_empty() {
                        self.notas[i].texto = resto;
                        for link in links {
                            self.notas[i].agregar_link(link);
                        }
                    }
                    // Si lo copiado era una imagen (y no texto), se pega como imagen.
                    cambios.push(Cambio::PegarImagen(i, false));
                }
                if caja.has_focus() {
                    *activa = Some(i);
                }
                if self.nota_foco == Some(i) {
                    caja.request_focus();
                    self.nota_foco = None;
                }
            });
            if quitar {
                cambios.push(Cambio::QuitarComentario(i));
            }
        } else if self.nota_foco == Some(i) {
            self.nota_foco = None;
        }

        // Links: YouTube con miniatura, imagenes a la vista, el resto como enlace.
        for k in 0..self.notas[i].links.len() {
            ui.add_space(6.0);
            let enlace = self.notas[i].links[k].clone();
            let quitar = con_papelera(ui, ("link", i, k), |ui| match youtube::id_de(&enlace) {
                Some(video) => {
                    let ctx = ui.ctx().clone();
                    self.miniaturas.get_or_insert_with(|| youtube::Miniaturas::nuevo(ctx)).mostrar(ui, &video, &enlace);
                }
                None if youtube::es_imagen(&enlace) => {
                    let ctx = ui.ctx().clone();
                    self.miniaturas.get_or_insert_with(|| youtube::Miniaturas::nuevo(ctx)).mostrar_imagen(ui, &enlace);
                }
                None => {
                    ui.hyperlink_to(recortar(&enlace), enlace.clone());
                }
            });
            if quitar {
                cambios.push(Cambio::QuitarLink(i, k));
            }
        }

        // Archivos de la PC: un clic abre el clip con el programa que tengas para eso.
        for k in 0..self.notas[i].archivos.len() {
            ui.add_space(6.0);
            let ruta = self.notas[i].archivos[k].clone();
            let existe = std::path::Path::new(&ruta).exists();
            let nombre = std::path::Path::new(&ruta)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| ruta.clone());
            let quitar = con_papelera(ui, ("archivo", i, k), |ui| {
                egui::Frame::new().fill(p.entrada).corner_radius(egui::CornerRadius::same(4)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let color = if existe { p.app } else { p.rojo };
                    let etiqueta = egui::Label::new(RichText::new(nombre).color(color).underline()).sense(egui::Sense::click()).truncate();
                    let r = ui.add(etiqueta);
                    let r = if existe {
                        r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(ruta.clone())
                    } else {
                        r.on_hover_text(format!("No se encuentra: {ruta}"))
                    };
                    if r.clicked() && existe {
                        abrir_ruta(&ruta, false);
                    }
                    if existe {
                        ui.horizontal(|ui| {
                            if ui.small_button("Abrir").clicked() {
                                abrir_ruta(&ruta, false);
                            }
                            if ui.small_button("Carpeta").on_hover_text("Mostrar en el explorador de archivos").clicked() {
                                abrir_ruta(&ruta, true);
                            }
                        });
                    } else {
                        ui.label(RichText::new("No se encuentra el archivo (¿lo moviste o lo borraste?)").size(11.0).color(p.rojo));
                    }
                });
            });
            if quitar {
                cambios.push(Cambio::QuitarArchivo(i, k));
            }
        }

        // Imagenes pegadas: un clic en la imagen la abre en grande.
        for k in 0..self.notas[i].imagenes.len() {
            ui.add_space(6.0);
            let Some(textura) = self.textura_de_nota(ui.ctx(), i, k) else { continue };
            let quitar = con_papelera(ui, ("imagen", i, k), |ui| {
                let imagen = egui::Image::new(&textura).max_size(egui::vec2(240.0, 170.0)).sense(egui::Sense::click());
                let respuesta = ui.add(imagen).on_hover_cursor(egui::CursorIcon::PointingHand);
                if respuesta.clicked() {
                    abrir_imagen(ui.ctx(), &self.notas[i].imagenes[k]);
                }
            });
            if quitar {
                cambios.push(Cambio::QuitarImagen(i, k));
            }
        }

        // Campo para escribir o pegar un link nuevo (aparece al tocar el icono de link).
        if self.agregando_link.as_ref().is_some_and(|(n, _, _)| *n == i) {
            ui.add_space(4.0);
            let mut agregar = false;
            let mut cancelar = false;
            ui.horizontal(|ui| {
                if let Some((_, texto, primera)) = self.agregando_link.as_mut() {
                    let r = ui.add(egui::TextEdit::singleline(texto).desired_width(150.0).hint_text("Pega el link aquí…"));
                    if *primera {
                        r.request_focus();
                        *primera = false;
                    }
                    if r.lost_focus() && ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
                        agregar = true;
                    }
                    if r.has_focus() && ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                        cancelar = true;
                    }
                }
                let ic = iconos::iconos(ui.ctx());
                if boton_icono(ui, &ic.agregar, "Agregar") {
                    agregar = true;
                }
                if boton_icono(ui, &ic.cancelar, "Cancelar") {
                    cancelar = true;
                }
            });
            if agregar {
                if let Some((_, texto, _)) = self.agregando_link.take() {
                    let texto = texto.trim().to_string();
                    if !texto.is_empty() {
                        cambios.push(Cambio::AgregarLink(i, texto));
                    }
                }
            } else if cancelar {
                self.agregando_link = None;
            }
        }

        // Los iconos para agregar (a la vista) y, a la derecha, la X roja para borrar la nota.
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let ic = iconos::iconos(ui.ctx());
            if boton_icono(ui, &ic.comentario, "Comentario") {
                cambios.push(Cambio::PedirComentario(i));
            }
            if boton_icono(ui, &ic.link, "Link") {
                cambios.push(Cambio::PedirLink(i));
            }
            if boton_icono(ui, &ic.imagen, "Imagen copiada") {
                cambios.push(Cambio::PegarImagen(i, true));
            }
            if boton_icono(ui, &ic.archivo, "Archivo") {
                cambios.push(Cambio::ElegirArchivo(i));
            }
            ui.separator();
            if boton_icono(ui, &ic.pegar, "Pegar lo copiado (detecta si es un link, la ruta de un archivo, una imagen o un texto)") {
                cambios.push(Cambio::PegarLoCopiado(i));
            }
            // La X no borra directo: deja la nota pendiente y `confirmar_borrado` pregunta.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if boton_x(ui) {
                    #[allow(deprecated)]
                    let id = egui::Id::new("borrar_nota_pendiente");
                    ui.ctx().data_mut(|d| d.insert_temp(id, i));
                }
            });
        });
    }

    fn aplicar_cambio(&mut self, cambio: Cambio) {
        match cambio {
            Cambio::QuitarComentario(i) => {
                if let Some(nota) = self.notas.get_mut(i) {
                    nota.texto.clear();
                    nota.comentando = false;
                }
            }
            Cambio::QuitarLink(i, k) => {
                if let Some(nota) = self.notas.get_mut(i) {
                    if k < nota.links.len() {
                        nota.links.remove(k);
                    }
                }
            }
            Cambio::QuitarArchivo(i, k) => {
                if let Some(nota) = self.notas.get_mut(i) {
                    if k < nota.archivos.len() {
                        nota.archivos.remove(k);
                    }
                }
            }
            Cambio::QuitarImagen(i, k) => {
                if let Some(nota) = self.notas.get_mut(i) {
                    if k < nota.imagenes.len() {
                        nota.imagenes.remove(k);
                    }
                }
            }
            Cambio::PedirComentario(i) => {
                if let Some(nota) = self.notas.get_mut(i) {
                    nota.comentando = true;
                    self.nota_foco = Some(i);
                }
            }
            Cambio::PedirLink(i) => self.agregando_link = Some((i, String::new(), true)),
            Cambio::AgregarLink(i, texto) => {
                // Si no empieza con http, se le pone https:// (por ejemplo "youtu.be/abc").
                let minusculas = texto.to_ascii_lowercase();
                let link = if minusculas.starts_with("http://") || minusculas.starts_with("https://") { texto } else { format!("https://{texto}") };
                if let Some(nota) = self.notas.get_mut(i) {
                    nota.agregar_link(link);
                }
            }
            Cambio::ElegirArchivo(i) => {
                let Some(ruta) = rfd::FileDialog::new().set_title("Elegir un clip o archivo").pick_file() else { return };
                if let Some(nota) = self.notas.get_mut(i) {
                    nota.agregar_archivo(ruta.to_string_lossy().into_owned());
                }
            }
            Cambio::PegarImagen(i, forzar) => {
                if let Err(e) = self.pegar_imagen(i, forzar) {
                    self.mensaje = e;
                }
            }
            Cambio::PegarLoCopiado(i) => {
                if let Err(e) = self.pegar_lo_copiado(i) {
                    self.mensaje = e;
                }
            }
            Cambio::Borrar(i) => {
                if i < self.notas.len() {
                    self.notas.remove(i);
                }
                self.nota_foco = None;
                self.agregando_link = None;
            }
            Cambio::Ir(i) => {
                if let Some(nota) = self.notas.get(i) {
                    let a = nota.ini;
                    // No se selecciona el texto: asi una tecla suelta no borra la frase.
                    notas::elegir(&mut self.notas, Some(i));
                    self.notas[i].destello = Some(std::time::Instant::now());
                    self.desplazar_a = Some(a);
                }
            }
        }
    }

    /// Mira que hay copiado y lo pone donde corresponde en la nota `i`: la ruta de un archivo
    /// que existe va a los archivos, los links van a los links, una imagen se pega como imagen
    /// y cualquier otro texto se suma al comentario.
    fn pegar_lo_copiado(&mut self, i: usize) -> Result<(), String> {
        let texto = {
            let mut portapapeles = arboard::Clipboard::new().map_err(|e| format!("No se pudo leer el portapapeles: {e}"))?;
            portapapeles.get_text().unwrap_or_default()
        };
        // "Copiar como ruta" de Windows deja la ruta entre comillas.
        let texto = texto.trim().trim_matches('"').trim().to_string();
        if texto.is_empty() {
            return self.pegar_imagen(i, true);
        }
        let nota = self.notas.get_mut(i).ok_or("La nota ya no existe")?;
        if std::path::Path::new(&texto).is_file() {
            nota.agregar_archivo(texto);
            self.mensaje = "Archivo agregado a la nota".to_string();
            return Ok(());
        }
        let (resto, links) = notas::separar_enlaces(&texto);
        let hubo_links = !links.is_empty();
        for link in links {
            nota.agregar_link(link);
        }
        let resto = resto.trim();
        if !resto.is_empty() {
            if !nota.texto.is_empty() {
                nota.texto.push('\n');
            }
            nota.texto.push_str(resto);
        }
        self.mensaje = if hubo_links { "Link agregado a la nota" } else { "Texto agregado a la nota" }.to_string();
        Ok(())
    }
}

/// Boton cuadrado con un icono (blanco en modo oscuro, oscuro en modo claro). Devuelve `true`
/// si lo tocaron. `ayuda` sale al dejar el mouse encima.
fn boton_icono(ui: &mut egui::Ui, textura: &egui::TextureHandle, ayuda: &str) -> bool {
    boton_icono_color(ui, textura, ayuda, paleta().texto)
}

/// Igual que `boton_icono`, pero con el icono de un color dado (por ejemplo, rojo).
fn boton_icono_color(ui: &mut egui::Ui, textura: &egui::TextureHandle, ayuda: &str, color: Color32) -> bool {
    let p = paleta();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 28.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(4), p.hover);
    }
    let icono = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(textura.id(), icono, uv, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(ayuda).clicked()
}

/// La X roja para borrar la nota. Devuelve `true` si la tocaron.
fn boton_x(ui: &mut egui::Ui) -> bool {
    let p = paleta();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(4), p.hover);
    }
    let trazo = egui::Stroke::new(2.2, p.rojo);
    let m = 6.5;
    let c = rect.center();
    ui.painter().line_segment([c + egui::vec2(-m, -m), c + egui::vec2(m, m)], trazo);
    ui.painter().line_segment([c + egui::vec2(-m, m), c + egui::vec2(m, -m)], trazo);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Eliminar nota").clicked()
}

/// Un link en pocas letras, para mostrarlo en el panel.
fn recortar(enlace: &str) -> String {
    if enlace.chars().count() > 48 {
        format!("{}…", enlace.chars().take(47).collect::<String>())
    } else {
        enlace.to_string()
    }
}

/// Ancho de la columna de la papelera (el icono mas un respiro).
const ANCHO_PAPELERA: f32 = 28.0;

/// Dibuja `contenido` (una tarjeta) con un icono de papelera a su derecha, arriba. Devuelve
/// `true` si lo tocaron: la tarjeta se quita. `id` tiene que ser distinto para cada tarjeta.
#[allow(deprecated)]
fn con_papelera(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, contenido: impl FnOnce(&mut egui::Ui)) -> bool {
    let p = paleta();
    let ancho = ui.available_width();
    let origen = ui.next_widget_position();
    let salida = ui.scope(|ui| {
        ui.set_max_width((ancho - ANCHO_PAPELERA).max(60.0));
        contenido(ui);
    });
    let lado = 22.0;
    let zona = egui::Rect::from_min_size(egui::pos2(origen.x + ancho - lado, salida.response.rect.top()), egui::vec2(lado, lado));
    let resp = ui
        .interact(zona, egui::Id::new(("papelera_de_nota", id)), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Quitar");
    if resp.hovered() {
        ui.painter().rect_filled(zona, egui::CornerRadius::same(4), p.hover);
    }
    icono_papelera(ui.painter(), zona.shrink(3.0), p.texto);
    resp.clicked()
}

/// Tramos rectos del icono de papelera (dibujado sobre un cuadro de 24 x 24): x1, y1, x2, y2.
const PAPELERA_LINEAS: [[f32; 4]; 9] = [
    [4.0, 6.0, 20.0, 6.0],
    [14.0, 10.0, 14.0, 17.0],
    [10.0, 10.0, 10.0, 17.0],
    [18.0, 6.0, 17.1991, 18.0129],
    [14.0062, 21.0, 9.99377, 21.0],
    [6.80086, 18.0129, 6.0, 6.0],
    [16.0, 6.0, 15.7294, 5.18807],
    [12.6936, 3.0, 11.3064, 3.0],
    [8.27064, 5.18807, 8.0, 6.0],
];

/// Tramos curvos del icono de papelera (curvas de Bezier): 4 puntos, 8 numeros.
const PAPELERA_CURVAS: [[f32; 8]; 12] = [
    [17.1991, 18.0129, 17.129, 19.065, 17.0939, 19.5911, 16.8667, 19.99],
    [16.8667, 19.99, 16.6666, 20.3412, 16.3648, 20.6235, 16.0011, 20.7998],
    [16.0011, 20.7998, 15.588, 21.0, 15.0607, 21.0, 14.0062, 21.0],
    [9.99377, 21.0, 8.93927, 21.0, 8.41202, 21.0, 7.99889, 20.7998],
    [7.99889, 20.7998, 7.63517, 20.6235, 7.33339, 20.3412, 7.13332, 19.99],
    [7.13332, 19.99, 6.90607, 19.5911, 6.871, 19.065, 6.80086, 18.0129],
    [15.7294, 5.18807, 15.4671, 4.40125, 15.3359, 4.00784, 15.0927, 3.71698],
    [15.0927, 3.71698, 14.8779, 3.46013, 14.6021, 3.26132, 14.2905, 3.13878],
    [14.2905, 3.13878, 13.9376, 3.0, 13.523, 3.0, 12.6936, 3.0],
    [11.3064, 3.0, 10.477, 3.0, 10.0624, 3.0, 9.70951, 3.13878],
    [9.70951, 3.13878, 9.39792, 3.26132, 9.12208, 3.46013, 8.90729, 3.71698],
    [8.90729, 3.71698, 8.66405, 4.00784, 8.53292, 4.40125, 8.27064, 5.18807],
];

/// Dibuja la papelera dentro de `rect` con el color y el trazo pedidos. Es el mismo dibujo del
/// icono SVG (tapa, asa, cuerpo y dos rayitas), hecho con lineas para que tome el color del
/// tema (blanco en modo oscuro).
fn icono_papelera(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let escala = rect.width() / 24.0;
    let punto = |x: f32, y: f32| rect.min + egui::vec2(x * escala, y * escala);
    let trazo = egui::Stroke::new((2.0 * escala).max(1.3), color);
    for [x1, y1, x2, y2] in PAPELERA_LINEAS {
        painter.line_segment([punto(x1, y1), punto(x2, y2)], trazo);
    }
    for c in PAPELERA_CURVAS {
        let puntos = [punto(c[0], c[1]), punto(c[2], c[3]), punto(c[4], c[5]), punto(c[6], c[7])];
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(puntos, false, Color32::TRANSPARENT, trazo));
    }
}

/// Abre un archivo con el programa que tenga la PC para ese tipo de archivo, o (con
/// `en_carpeta`) abre su carpeta con el archivo seleccionado.
fn abrir_ruta(ruta: &str, en_carpeta: bool) {
    #[cfg(windows)]
    {
        let ruta = ruta.replace('/', "\\");
        let mut orden = std::process::Command::new("explorer");
        if en_carpeta {
            orden.arg(format!("/select,{ruta}"));
        } else {
            orden.arg(ruta);
        }
        let _ = orden.spawn();
    }
    #[cfg(not(windows))]
    {
        let objetivo = if en_carpeta {
            std::path::Path::new(ruta).parent().map(|c| c.to_string_lossy().into_owned()).unwrap_or_else(|| ruta.to_string())
        } else {
            ruta.to_string()
        };
        let _ = std::process::Command::new("xdg-open").arg(objetivo).spawn();
    }
}
