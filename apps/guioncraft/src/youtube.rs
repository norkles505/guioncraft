//! Vista previa de los links de las notas: videos de YouTube (miniatura, titulo y canal) e
//! imagenes (el link directo a un .png, .jpg, .jpeg, .gif o .webp).
//!
//! Cuando una nota tiene uno de esos links, los datos se piden en un hilo aparte (la ventana
//! nunca se traba esperando a internet):
//! - YouTube: titulo y canal con el servicio "oEmbed" (publico, sin clave) y la miniatura que
//!   YouTube publica para cada video;
//! - imagenes: se baja la imagen y se muestra reducida.
//!
//! Lo que llega se guarda en memoria mientras GuionCraft esta abierto (no va en el archivo
//! .guion). Si no hay internet, el video es privado o el sitio no deja bajar la imagen, la nota
//! muestra el link normal, con un boton para reintentar.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

/// Imagenes mas pesadas que esto no se bajan (en bytes).
const MAX_BYTES_IMAGEN: usize = 25_000_000;

/// Lado mas largo, en pixeles, al que se reduce una imagen para guardarla en memoria.
const LADO_MAX_IMAGEN: u32 = 480;

/// El codigo de 11 caracteres de un video, si el link es de YouTube
/// (`youtube.com/watch?v=`, `youtu.be/`, `/shorts/`, `/embed/` o `/live/`).
pub fn id_de(enlace: &str) -> Option<String> {
    let sin_ancla = enlace.split('#').next()?;
    let resto = sin_ancla.strip_prefix("https://").or_else(|| sin_ancla.strip_prefix("http://"))?;
    let (host, ruta) = resto.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let host = host.trim_start_matches("www.").trim_start_matches("m.");

    let candidato: &str = match host {
        "youtu.be" => ruta.split(['?', '&', '/']).next()?,
        "youtube.com" | "music.youtube.com" => {
            if let Some(consulta) = ruta.strip_prefix("watch?") {
                consulta.split('&').find_map(|par| par.strip_prefix("v="))?
            } else {
                let mut partes = ruta.split('/');
                match partes.next()? {
                    "shorts" | "embed" | "live" => partes.next()?.split(['?', '&']).next()?,
                    _ => return None,
                }
            }
        }
        _ => return None,
    };

    let valido = candidato.len() == 11 && candidato.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valido.then(|| candidato.to_string())
}

/// Si el link apunta directo a una imagen: termina en .png, .jpg, .jpeg, .gif o .webp
/// (lo que viene despues de `?` o `#` no cuenta).
pub fn es_imagen(enlace: &str) -> bool {
    let sin_resto = enlace.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|ext| sin_resto.ends_with(ext))
}

/// Lo que se descargo: un video de YouTube o una imagen.
struct Video {
    /// Titulo del video, o nombre del archivo en una imagen.
    titulo: String,
    /// Canal del video, o medidas originales en una imagen.
    canal: String,
    /// Tamano de la miniatura; 0 si no se pudo bajar (se muestra el titulo sin imagen).
    ancho: usize,
    alto: usize,
    rgba: Vec<u8>,
}

enum Estado {
    Cargando,
    Listo(Video),
    Error,
}

/// Lo que hay que dibujar ahora.
enum Vista {
    Cargando,
    Lista { titulo: String, canal: String },
    Error,
}

/// Como se dibuja una tarjeta.
#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    /// Miniatura chica a la izquierda; titulo y canal a la derecha.
    Video,
    /// Imagen mas grande, con su nombre y medidas debajo.
    Imagen,
}

/// Las vistas previas de los links de las notas (se piden una sola vez cada una).
pub struct Miniaturas {
    ctx: egui::Context,
    /// Clave: el codigo del video (YouTube) o el link completo (imagen).
    mapa: Arc<Mutex<HashMap<String, Estado>>>,
    /// Las imagenes ya convertidas en textura (esto solo se puede hacer en la ventana).
    texturas: HashMap<String, egui::TextureHandle>,
}

impl Miniaturas {
    pub fn nuevo(ctx: egui::Context) -> Self {
        Self { ctx, mapa: Arc::new(Mutex::new(HashMap::new())), texturas: HashMap::new() }
    }

    /// Dibuja el video `id` (del link `enlace`): miniatura, titulo y canal; un clic abre el link.
    pub fn mostrar(&mut self, ui: &mut egui::Ui, id: &str, enlace: &str) {
        self.tarjeta(ui, id, enlace, Tipo::Video);
    }

    /// Dibuja la imagen del link `enlace`; un clic la abre en el navegador.
    pub fn mostrar_imagen(&mut self, ui: &mut egui::Ui, enlace: &str) {
        self.tarjeta(ui, enlace, enlace, Tipo::Imagen);
    }

    fn tarjeta(&mut self, ui: &mut egui::Ui, clave: &str, enlace: &str, tipo: Tipo) {
        self.pedir(clave, tipo);
        match self.vista(clave) {
            Vista::Cargando => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("Cargando vista previa…");
                });
                ui.hyperlink_to(corto(enlace), enlace);
            }
            Vista::Error => {
                ui.hyperlink_to(corto(enlace), enlace);
                ui.horizontal(|ui| {
                    ui.weak(if tipo == Tipo::Imagen { "No se pudo cargar la imagen." } else { "Sin vista previa." });
                    if ui.small_button("Reintentar").clicked() {
                        self.reintentar(clave);
                    }
                });
            }
            Vista::Lista { titulo, canal } => match tipo {
                Tipo::Video => {
                    ui.horizontal(|ui| {
                        if let Some(textura) = self.texturas.get(clave) {
                            let miniatura = egui::Image::new(textura)
                                .fit_to_exact_size(egui::vec2(128.0, 72.0))
                                .sense(egui::Sense::click());
                            let respuesta = ui.add(miniatura).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if respuesta.clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(enlace));
                            }
                        }
                        ui.vertical(|ui| {
                            ui.hyperlink_to(egui::RichText::new(titulo).strong(), enlace);
                            if !canal.is_empty() {
                                ui.weak(canal);
                            }
                        });
                    });
                }
                Tipo::Imagen => {
                    if let Some(textura) = self.texturas.get(clave) {
                        // Mantiene las proporciones: cabe en 240 x 170 sin deformarse.
                        let imagen = egui::Image::new(textura)
                            .max_size(egui::vec2(240.0, 170.0))
                            .sense(egui::Sense::click());
                        let respuesta = ui.add(imagen).on_hover_cursor(egui::CursorIcon::PointingHand);
                        if respuesta.clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(enlace));
                        }
                    }
                    ui.hyperlink_to(titulo, enlace);
                    if !canal.is_empty() {
                        ui.weak(canal);
                    }
                }
            },
        }
    }

    /// Vuelve a pedir los datos (por si fallo por falta de internet).
    fn reintentar(&mut self, clave: &str) {
        self.mapa.lock().unwrap_or_else(|e| e.into_inner()).remove(clave);
        self.texturas.remove(clave);
        self.ctx.request_repaint();
    }

    /// Empieza a descargar si todavia no se pidio.
    fn pedir(&self, clave: &str, tipo: Tipo) {
        {
            let mut mapa = self.mapa.lock().unwrap_or_else(|e| e.into_inner());
            if mapa.contains_key(clave) {
                return;
            }
            mapa.insert(clave.to_string(), Estado::Cargando);
        }
        let mapa = Arc::clone(&self.mapa);
        let ctx = self.ctx.clone();
        let clave = clave.to_string();
        std::thread::spawn(move || {
            let resultado = match tipo {
                Tipo::Video => descargar_video(&clave),
                Tipo::Imagen => descargar_imagen(&clave),
            };
            let estado = match resultado {
                Some(video) => Estado::Listo(video),
                None => Estado::Error,
            };
            mapa.lock().unwrap_or_else(|e| e.into_inner()).insert(clave, estado);
            ctx.request_repaint();
        });
    }

    /// El estado actual; si ya llego la imagen, la convierte en textura.
    fn vista(&mut self, clave: &str) -> Vista {
        let mapa = self.mapa.lock().unwrap_or_else(|e| e.into_inner());
        match mapa.get(clave) {
            None | Some(Estado::Cargando) => Vista::Cargando,
            Some(Estado::Error) => Vista::Error,
            Some(Estado::Listo(video)) => {
                if video.ancho > 0 && !self.texturas.contains_key(clave) {
                    let imagen = egui::ColorImage::from_rgba_unmultiplied([video.ancho, video.alto], &video.rgba);
                    let textura = self.ctx.load_texture(format!("vista-{clave}"), imagen, egui::TextureOptions::LINEAR);
                    self.texturas.insert(clave.to_string(), textura);
                }
                Vista::Lista { titulo: video.titulo.clone(), canal: video.canal.clone() }
            }
        }
    }
}

/// El link recortado para mostrarlo en una linea.
fn corto(enlace: &str) -> String {
    recortar(enlace, 48)
}

fn recortar(texto: &str, max: usize) -> String {
    if texto.chars().count() > max {
        format!("{}…", texto.chars().take(max - 1).collect::<String>())
    } else {
        texto.to_string()
    }
}

/// Descarga titulo, canal y miniatura de un video. `None` solo si no se pudo conseguir nada.
fn descargar_video(id: &str) -> Option<Video> {
    let datos = titulo_y_canal(id);
    let imagen = miniatura(id);
    if datos.is_none() && imagen.is_none() {
        return None;
    }
    let (titulo, canal) = datos.unwrap_or_else(|| ("Video de YouTube".to_string(), String::new()));
    let (ancho, alto, rgba) = imagen.unwrap_or((0, 0, Vec::new()));
    Some(Video { titulo, canal, ancho, alto, rgba })
}

/// Descarga una imagen y la reduce para guardarla en memoria.
fn descargar_imagen(url: &str) -> Option<Video> {
    let respuesta = pedir_url(url)?;
    if respuesta.as_bytes().len() > MAX_BYTES_IMAGEN {
        return None;
    }
    let imagen = image::load_from_memory(respuesta.as_bytes()).ok()?;
    let (ancho_original, alto_original) = (imagen.width(), imagen.height());
    let reducida = imagen.thumbnail(LADO_MAX_IMAGEN, LADO_MAX_IMAGEN).into_rgba8();
    let (ancho, alto) = reducida.dimensions();
    Some(Video {
        titulo: nombre_de(url),
        canal: format!("{ancho_original} × {alto_original} px"),
        ancho: ancho as usize,
        alto: alto as usize,
        rgba: reducida.into_raw(),
    })
}

/// El nombre del archivo de un link (lo ultimo de la ruta), recortado si es largo.
fn nombre_de(url: &str) -> String {
    let sin_resto = url.split(['?', '#']).next().unwrap_or(url);
    let nombre = sin_resto.rsplit('/').next().unwrap_or("");
    if nombre.is_empty() { "Imagen".to_string() } else { recortar(nombre, 40) }
}

fn pedir_url(url: &str) -> Option<minreq::Response> {
    // Algunos sitios rechazan los programas que no parecen un navegador.
    let respuesta = minreq::get(url)
        .with_timeout(10)
        .with_header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) GuionCraft")
        .with_header("Accept", "image/*,application/json,*/*")
        .send()
        .ok()?;
    (200..300).contains(&respuesta.status_code).then_some(respuesta)
}

fn titulo_y_canal(id: &str) -> Option<(String, String)> {
    let url = format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}");
    let respuesta = pedir_url(&url)?;
    let v: Value = serde_json::from_str(respuesta.as_str().ok()?).ok()?;
    let titulo = v["title"].as_str()?.to_string();
    let canal = v["author_name"].as_str().unwrap_or("").to_string();
    Some((titulo, canal))
}

fn miniatura(id: &str) -> Option<(usize, usize, Vec<u8>)> {
    let respuesta = pedir_url(&format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))?;
    let imagen = image::load_from_memory(respuesta.as_bytes()).ok()?.into_rgba8();
    let (ancho, alto) = imagen.dimensions();
    Some((ancho as usize, alto as usize, imagen.into_raw()))
}
