//! GuionCraft: editor liviano para escribir guiones.
//!
//! Aspecto tomado de WordCraft (tema oscuro o claro, titulo con pestanas, cinta de herramientas,
//! hoja sobre fondo y barra de estado) pero solo con lo basico. El formato (fuente, tamano,
//! color de letra y resaltado) se aplica solo a lo que seleccionas: el editor guarda un estilo
//! por cada caracter y lo dibuja con un `layouter` de egui.
//!
//! Un guion tiene un titulo y bloques. El titulo es un campo aparte, centrado, encima del
//! texto (asi nunca se mezcla con las palabras del guion); Enter en el titulo pasa al texto.
//! Los bloques son lineas "Bloque 1", "Bloque 2"... que separan las partes. Ni el titulo ni
//! esas lineas cuentan como palabras habladas.
//!
//! Modo oscuro / claro: los colores del programa salen de `paleta()`. Los colores guardados en
//! el guion son siempre los del modo oscuro; en modo claro `adaptar` los cambia por su
//! equivalente legible (el texto "automatico" pasa de blanco a negro, los resaltados oscuros a
//! resaltados claros...). Asi el mismo guion se ve bien en los dos modos.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod archivo;
mod iconos;
mod mcp;
mod notas;
mod panel_notas;
mod pdf;
mod red;
mod youtube;

use std::sync::Arc;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, FontFamily, FontId, RichText};

/// Palabras de guion que equivalen a un minuto de video.
const PALABRAS_POR_MINUTO: f64 = 183.0;

/// Palabras aproximadas (redondeadas a la decena) que corresponden a `minutos` de video.
/// Las usan la etiqueta de la pestana Prompt y el prompt que se copia, para que den lo mismo.
fn palabras_para_minutos(minutos: u32) -> u32 {
    ((f64::from(minutos) * PALABRAS_POR_MINUTO) / 10.0).round() as u32 * 10
}

/// Interlineado de 1,15 como en Word: egui dibuja cada renglon con ~1,21 veces el tamano de la
/// letra, asi que la altura de linea es ese valor por 1,15.
const INTERLINEADO: f32 = 1.15;
const ALTURA_NATURAL: f32 = 1.21;

/// Tamano de letra del titulo.
const TAM_TITULO: f32 = 16.0;

/// Zoom de la hoja (1.10 = 110 %): escala el texto, el titulo y el ancho de la hoja.
const ZOOM_HOJA: f32 = 1.10;

/// Altura extra de la linea "Bloque N" (en puntos); se reparte mitad arriba y mitad abajo del
/// texto, asi que la mitad es el aire extra entre el bloque y su contenido.
const ESPACIO_BLOQUE: f32 = 8.0;

/// Al saltar a una nota su frase destella: segundos que dura en total y cuantos se queda a pleno
/// antes de empezar a apagarse.
const DESTELLO: f32 = 2.0;
const DESTELLO_PLENO: f32 = 0.5;

/// Modo actual (lo pone `GuionCraft::ui` al empezar cada cuadro; lo lee `paleta`).
static MODO_OSCURO: AtomicBool = AtomicBool::new(true);

/// `true` si la hoja se dibuja clara (modo claro, o modo oscuro con hoja blanca). Los colores
/// del texto (`adaptar`) y de lo que va dentro de la hoja dependen de esto, no del modo del programa.
static HOJA_CLARA: AtomicBool = AtomicBool::new(false);

/// Corre `f` con `MODO_OSCURO` puesto a `oscuro` y lo deja como estaba. Sirve para dibujar la
/// hoja con otros colores que el resto del programa (modo oscuro con hoja blanca).
fn con_modo<T>(oscuro: bool, f: impl FnOnce() -> T) -> T {
    let antes = MODO_OSCURO.swap(oscuro, Ordering::Relaxed);
    let r = f();
    MODO_OSCURO.store(antes, Ordering::Relaxed);
    r
}

/// Los colores del programa para el modo actual.
#[derive(Clone, Copy)]
struct Paleta {
    app: Color32,
    barra: Color32,
    cinta: Color32,
    fondo: Color32,
    pagina: Color32,
    entrada: Color32,
    borde: Color32,
    borde_fuerte: Color32,
    borde_campo: Color32,
    texto: Color32,
    rotulo: Color32,
    hover: Color32,
    presionado: Color32,
    rojo: Color32,
    seleccion: Color32,
}

fn paleta() -> Paleta {
    if MODO_OSCURO.load(Ordering::Relaxed) {
        // Paleta de WordCraft (tema oscuro).
        Paleta {
            app: Color32::from_rgb(0x7A, 0x93, 0xF0),
            barra: Color32::from_rgb(0x1F, 0x1F, 0x1F),
            cinta: Color32::from_rgb(0x29, 0x29, 0x29),
            fondo: Color32::from_rgb(0x14, 0x14, 0x14),
            pagina: Color32::from_rgb(0x26, 0x26, 0x26),
            entrada: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            borde: Color32::from_rgb(0x3A, 0x3A, 0x3A),
            borde_fuerte: Color32::from_rgb(0x55, 0x55, 0x55),
            borde_campo: Color32::from_rgb(0x7A, 0x7A, 0x7A),
            texto: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            rotulo: Color32::from_rgb(0xA0, 0xA0, 0xA0),
            hover: Color32::from_rgb(0x3D, 0x3D, 0x3D),
            presionado: Color32::from_rgb(0x4A, 0x4A, 0x4A),
            rojo: Color32::from_rgb(0xEE, 0x6A, 0x6A),
            // Azul de WordCraft con transparencia (valores ya premultiplicados).
            seleccion: Color32::from_rgba_premultiplied(0x29, 0x31, 0x50, 0x55),
        }
    } else {
        Paleta {
            app: Color32::from_rgb(0x2B, 0x57, 0xB5),
            barra: Color32::from_rgb(0xEB, 0xEB, 0xEB),
            cinta: Color32::from_rgb(0xF8, 0xF8, 0xF8),
            fondo: Color32::from_rgb(0xD6, 0xD6, 0xD6),
            pagina: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            entrada: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            borde: Color32::from_rgb(0xD0, 0xD0, 0xD0),
            borde_fuerte: Color32::from_rgb(0xB0, 0xB0, 0xB0),
            borde_campo: Color32::from_rgb(0x8A, 0x8A, 0x8A),
            texto: Color32::from_rgb(0x20, 0x20, 0x20),
            rotulo: Color32::from_rgb(0x66, 0x66, 0x66),
            hover: Color32::from_rgb(0xE4, 0xE4, 0xE4),
            presionado: Color32::from_rgb(0xD2, 0xD2, 0xD2),
            rojo: Color32::from_rgb(0xC6, 0x28, 0x28),
            seleccion: Color32::from_rgba_premultiplied(0x0E, 0x1F, 0x48, 0x55),
        }
    }
}

/// Color de texto "automatico": se guarda como blanco y se dibuja segun el modo.
const AUTO_TEXTO: Color32 = Color32::from_rgb(0xEE, 0xEE, 0xEE);
/// Color de las lineas "Bloque N".
const AZUL_BLOQUE: Color32 = Color32::from_rgb(0x7A, 0x93, 0xF0);

/// Cada color guardado (modo oscuro) y el que lo reemplaza en modo claro.
const EQUIVALENCIAS: &[(Color32, Color32)] = &[
    (AUTO_TEXTO, Color32::from_rgb(0x20, 0x20, 0x20)),
    (AZUL_BLOQUE, Color32::from_rgb(0x2B, 0x57, 0xB5)),
    // Colores de letra.
    (Color32::from_rgb(0xEE, 0x6A, 0x6A), Color32::from_rgb(0xC6, 0x28, 0x28)),
    (Color32::from_rgb(0x6C, 0x9B, 0xEA), Color32::from_rgb(0x1F, 0x5F, 0xC8)),
    (Color32::from_rgb(0x5B, 0xC0, 0x8A), Color32::from_rgb(0x1E, 0x8A, 0x4C)),
    (Color32::from_rgb(0xF0, 0xA0, 0x50), Color32::from_rgb(0xD9, 0x6A, 0x00)),
    (Color32::from_rgb(0xC0, 0x8F, 0xE0), Color32::from_rgb(0x8A, 0x3F, 0xC0)),
    // Resaltados.
    (Color32::from_rgb(0x8A, 0x72, 0x00), Color32::from_rgb(0xFF, 0xF1, 0x76)),
    (Color32::from_rgb(0x2E, 0x7D, 0x4F), Color32::from_rgb(0xA5, 0xE8, 0xB5)),
    (Color32::from_rgb(0x1F, 0x6F, 0x8B), Color32::from_rgb(0xA8, 0xE0, 0xF0)),
    (Color32::from_rgb(0x9C, 0x3D, 0x6E), Color32::from_rgb(0xF8, 0xB4, 0xD0)),
];

/// El color tal como se dibuja en el modo actual.
fn adaptar(c: Color32) -> Color32 {
    con_modo(!HOJA_CLARA.load(Ordering::Relaxed), || adaptar_segun_modo(c))
}

fn adaptar_segun_modo(c: Color32) -> Color32 {
    if MODO_OSCURO.load(Ordering::Relaxed) {
        return c;
    }
    EQUIVALENCIAS.iter().find(|(oscuro, _)| *oscuro == c).map_or(c, |(_, claro)| *claro)
}

/// Fondo de la frase de la nota resaltada. `segundos` es el tiempo desde que se salto a ella
/// (`None` = sin destello): empieza en amarillo y se apaga hasta el resaltado suave.
fn color_de_marca(segundos: Option<f32>) -> Color32 {
    let p = paleta();
    let Some(s) = segundos else { return p.seleccion };
    let apagado = ((s - DESTELLO_PLENO) / (DESTELLO - DESTELLO_PLENO)).clamp(0.0, 1.0);
    let amarillo = if MODO_OSCURO.load(Ordering::Relaxed) { Color32::from_rgb(0x9A, 0x7D, 0x00) } else { Color32::from_rgb(0xFF, 0xD5, 0x4F) };
    amarillo.lerp_to_gamma(p.seleccion, apagado)
}

const FUENTE_SERIF: &str = "serif";
const FUENTE_SANS_NEGRITA: &str = "sans_negrita";
const FUENTE_SERIF_NEGRITA: &str = "serif_negrita";

/// Sugerencia gris que se muestra bajo "Bloque N" mientras el bloque no tiene texto.
const PLACEHOLDER_BLOQUE: &str = "Escriba contenido del bloque ...";

#[derive(Clone, Copy, PartialEq)]
enum Fuente {
    Sans,
    Serif,
    Mono,
}

impl Fuente {
    const TODAS: [Fuente; 3] = [Fuente::Sans, Fuente::Serif, Fuente::Mono];

    fn nombre(self) -> &'static str {
        match self {
            Fuente::Sans => "Inter (sin serifa)",
            Fuente::Serif => "Source Serif (con serifa)",
            Fuente::Mono => "JetBrains Mono",
        }
    }

    fn familia(self, negrita: bool) -> FontFamily {
        match self {
            Fuente::Sans if negrita => FontFamily::Name(FUENTE_SANS_NEGRITA.into()),
            Fuente::Serif if negrita => FontFamily::Name(FUENTE_SERIF_NEGRITA.into()),
            Fuente::Sans => FontFamily::Proportional,
            Fuente::Serif => FontFamily::Name(FUENTE_SERIF.into()),
            Fuente::Mono => FontFamily::Monospace,
        }
    }
}

/// Formato de un caracter.
#[derive(Clone, Copy, PartialEq)]
struct Estilo {
    fuente: Fuente,
    tam: f32,
    negrita: bool,
    color: Color32,
    /// Solo para dibujar: la frase tiene una nota (se subraya). No se guarda en el archivo.
    marca: bool,
    /// `Color32::TRANSPARENT` = sin resaltado.
    fondo: Color32,
}

impl Default for Estilo {
    fn default() -> Self {
        Self { fuente: Fuente::Sans, tam: 16.0, negrita: false, color: AUTO_TEXTO, fondo: Color32::TRANSPARENT, marca: false }
    }
}

impl Estilo {
    /// Estilo de las lineas "Bloque N".
    fn bloque() -> Self {
        Self { color: AZUL_BLOQUE, negrita: true, ..Self::default() }
    }
}

/// Un cambio pedido desde la cinta.
#[derive(Clone, Copy)]
enum Accion {
    Fuente(Fuente),
    Tam(f32),
    Color(Color32),
    Fondo(Color32),
}

/// Algo que se inserta en el guion desde la pestana Insertar.
#[derive(Clone, Copy)]
enum Insercion {
    Titulo,
    Bloque,
}

/// Algo de la pestana Archivo (o de sus atajos Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Mayus+S).
#[derive(Clone, Copy)]
enum AccionArchivo {
    Nuevo,
    Abrir,
    Guardar,
    GuardarComo,
    ExportarTexto,
    ExportarPdf,
    CopiarTexto,
}

/// Pestanas de la cinta.
#[derive(Clone, Copy, PartialEq)]
enum Pestana {
    IA,
    Prompt,
    Archivo,
    Inicio,
    Insertar,
    Celular,
}

const COLORES_LETRA: [(Color32, &str); 6] = [
    (AUTO_TEXTO, "Automático"),
    (Color32::from_rgb(0xEE, 0x6A, 0x6A), "Rojo"),
    (Color32::from_rgb(0x6C, 0x9B, 0xEA), "Azul"),
    (Color32::from_rgb(0x5B, 0xC0, 0x8A), "Verde"),
    (Color32::from_rgb(0xF0, 0xA0, 0x50), "Naranja"),
    (Color32::from_rgb(0xC0, 0x8F, 0xE0), "Morado"),
];

/// Colores de resaltado (los oscuros se guardan; en modo claro se dibujan sus versiones claras).
const COLORES_RESALTADO: [(Color32, &str); 4] = [
    (Color32::from_rgb(0x8A, 0x72, 0x00), "Amarillo"),
    (Color32::from_rgb(0x2E, 0x7D, 0x4F), "Verde"),
    (Color32::from_rgb(0x1F, 0x6F, 0x8B), "Celeste"),
    (Color32::from_rgb(0x9C, 0x3D, 0x6E), "Rosa"),
];

/// Si la linea es un encabezado de bloque ("Bloque1", "Bloque 2"...), su numero.
fn numero_de_bloque(linea: &str) -> Option<u32> {
    let l = linea.trim();
    let prefijo = l.get(..6)?;
    if !prefijo.eq_ignore_ascii_case("bloque") {
        return None;
    }
    l[6..].trim().parse().ok()
}

/// Tiempos estimados de cada bloque, en orden: (segundo en que empieza, segundo en que termina).
/// El texto anterior al primer bloque tambien corre el reloj. Se redondea el total acumulado,
/// asi cada bloque empieza justo donde termina el anterior.
fn tiempos_de_bloques(texto: &str) -> Vec<(u32, u32)> {
    let segundos = |palabras: usize| (palabras as f64 / PALABRAS_POR_MINUTO * 60.0).round() as u32;
    // Palabras habladas acumuladas al empezar cada bloque (y al final del guion).
    let mut cortes = Vec::new();
    let mut palabras = 0;
    for linea in texto.split('\n') {
        if numero_de_bloque(linea).is_some() {
            cortes.push(palabras);
        } else {
            palabras += linea.split_whitespace().count();
        }
    }
    cortes.push(palabras);
    cortes.windows(2).map(|c| (segundos(c[0]), segundos(c[1]))).collect()
}

/// El caracter sin mayuscula ni acento, para que al buscar "cancion" se encuentre "Canción".
fn plegar(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        _ => c,
    }
}

/// Fondo de las coincidencias de la busqueda (Ctrl+F): `actual` es la que esta seleccionada.
fn color_busqueda(actual: bool) -> Color32 {
    if HOJA_CLARA.load(Ordering::Relaxed) {
        if actual { Color32::from_rgb(0xFF, 0xB7, 0x4D) } else { Color32::from_rgb(0xFF, 0xF1, 0x76) }
    } else if actual {
        Color32::from_rgb(0xB3, 0x6B, 0x00)
    } else {
        Color32::from_rgb(0x6B, 0x5A, 0x00)
    }
}

/// Un tiempo en segundos como `mm:ss`.
fn reloj(segundos: u32) -> String {
    format!("{:02}:{:02}", segundos / 60, segundos % 60)
}

struct GuionCraft {
    /// Servidor MCP (para que una IA lea el guion): `None` = apagado.
    mcp: Option<mcp::Servidor>,
    /// Puerto que se usara al encender el servidor MCP.
    mcp_puerto: String,
    /// El guion compartido con el servidor MCP (lo pone `main`): asi el servidor contesta aunque la ventana no dibuje.
    compartido: mcp::Compartido,
    /// Estados anteriores del guion (JSON) guardados antes de cada cambio de la IA, para poder deshacerlos.
    historial_mcp: Vec<String>,
    /// Titulo del guion (campo aparte, centrado). `None` = todavia no tiene.
    titulo: Option<String>,
    texto: String,
    /// El texto como estaba en el cuadro anterior, para saber que cambio al escribir.
    previo: Vec<char>,
    /// Un estilo por caracter (mismo largo que `previo`).
    estilos: Vec<Estilo>,
    /// Formato que se muestra en la cinta y que usa el texto nuevo que escribes.
    actual: Estilo,
    /// Seleccion (o cursor) en caracteres: inicio y fin.
    sel: (usize, usize),
    pestana: Pestana,
    /// Pagina abierta en la pantalla Archivo y guiones recientes (el mas nuevo primero).
    pagina_archivo: archivo::PaginaArchivo,
    recientes: Vec<std::path::PathBuf>,
    pendiente: Option<Accion>,
    insercion_pendiente: Option<Insercion>,
    /// Seleccion que hay que poner en el editor en el proximo cuadro (inicio, fin).
    cursor_pendiente: Option<(usize, usize)>,
    /// Posicion (en caracteres) hasta la que hay que desplazar la hoja, al saltar desde una nota.
    desplazar_a: Option<usize>,
    devolver_foco: bool,
    foco_titulo: bool,
    /// Archivo donde se guarda el guion (`None` = todavia no se guardo).
    ruta: Option<std::path::PathBuf>,
    /// Como estaba el guion al guardarlo o abrirlo, para saber si hay cambios sin guardar.
    json_guardado: String,
    /// Aviso corto en la barra de estado ("Guardado: ...").
    mensaje: String,
    archivo_pendiente: Option<AccionArchivo>,
    /// Modo oscuro (`true`) o claro (`false`).
    oscuro: bool,
    /// Solo en modo oscuro: la hoja se dibuja blanca.
    hoja_blanca: bool,
    /// Modo con el que se configuraron los colores de egui por ultima vez.
    tema_aplicado: Option<bool>,
    /// Conexion con el agente de la PC para mandar el guion al celular (se crea al primer uso).
    red: Option<red::Red>,
    ip: String,
    puerto: String,
    pin: String,
    /// El ultimo guion (JSON) que se mando al celular, para mandar solo cuando cambia.
    ultimo_enviado: String,
    ultimo_chequeo: Instant,
    /// Notas del video: que material poner en cada frase. No son parte del texto.
    notas: Vec<notas::Nota>,
    mostrar_notas: bool,
    /// Nota recien creada que debe recibir el foco para escribir en ella.
    nota_foco: Option<usize>,
    /// Nota que se esta escribiendo ahora en el panel: solo su frase se resalta en la hoja.
    nota_activa: Option<usize>,
    /// Link que se esta escribiendo en una nota (indice de la nota, texto, recien abierto).
    agregando_link: Option<(usize, String, bool)>,
    /// Miniatura y titulo de los links de YouTube de las notas (se crea al primer uso).
    miniaturas: Option<youtube::Miniaturas>,
    /// Se intento cerrar con cambios sin guardar: se muestra "¿Deseas guardar los cambios?".
    confirmar_cierre: bool,
    /// Ya se decidio cerrar (guardado o descartado): la proxima peticion de cierre pasa directo.
    cerrar_ya: bool,
    /// Las imagenes pegadas en las notas, ya convertidas en textura (clave: numero de la imagen).
    texturas_notas: std::collections::HashMap<u64, egui::TextureHandle>,
    /// Pestana Prompt: la premisa del video y los minutos que debe durar.
    prompt_premisa: String,
    prompt_minutos: u32,
    /// Buscar (Ctrl+F): si la barra esta abierta, lo que se busca, las coincidencias (inicio y fin
    /// en caracteres) y cual es la actual.
    buscar_abierto: bool,
    buscar_texto: String,
    buscar_coincidencias: Vec<(usize, usize)>,
    buscar_actual: usize,
    /// La barra se acaba de abrir: hay que darle el foco al campo y dejar su texto seleccionado.
    buscar_foco: bool,
}

impl Default for GuionCraft {
    fn default() -> Self {
        Self {
            mcp: None,
            mcp_puerto: "9878".to_string(),
            compartido: mcp::Compartido::new(),
            historial_mcp: Vec::new(),
            titulo: None,
            texto: String::new(),
            previo: Vec::new(),
            estilos: Vec::new(),
            actual: Estilo::default(),
            sel: (0, 0),
            pestana: Pestana::Archivo,
            pagina_archivo: archivo::PaginaArchivo::Inicio,
            recientes: archivo::cargar_recientes(),
            pendiente: None,
            insercion_pendiente: None,
            cursor_pendiente: None,
            desplazar_a: None,
            devolver_foco: false,
            foco_titulo: false,
            ruta: None,
            json_guardado: String::new(),
            mensaje: String::new(),
            archivo_pendiente: None,
            oscuro: true,
            hoja_blanca: false,
            tema_aplicado: Some(true),
            red: None,
            // El agente corre en esta misma PC; solo hay que escribir el PIN que muestra.
            ip: "127.0.0.1".to_string(),
            puerto: "8765".to_string(),
            pin: String::new(),
            ultimo_enviado: String::new(),
            ultimo_chequeo: Instant::now(),
            notas: Vec::new(),
            mostrar_notas: false,
            nota_foco: None,
            nota_activa: None,
            agregando_link: None,
            miniaturas: None,
            confirmar_cierre: false,
            cerrar_ya: false,
            texturas_notas: std::collections::HashMap::new(),
            prompt_premisa: String::new(),
            prompt_minutos: 8,
            buscar_abierto: false,
            buscar_texto: String::new(),
            buscar_coincidencias: Vec::new(),
            buscar_actual: 0,
            buscar_foco: false,
        }
    }
}

impl GuionCraft {
    /// Palabras para hablar: el titulo no esta en el texto y se saltan las lineas "Bloque N".
    fn palabras(&self) -> usize {
        self.texto.split('\n').filter(|l| numero_de_bloque(l).is_none()).map(|l| l.split_whitespace().count()).sum()
    }

    fn palabras_seleccion(&self) -> usize {
        let (a, b) = self.sel;
        let fin = b.min(self.previo.len());
        if a >= fin {
            return 0;
        }
        self.previo[a..fin].iter().collect::<String>().split_whitespace().count()
    }

    /// Duracion estimada del video, como `m:ss`.
    fn duracion(&self) -> String {
        let segundos = (self.palabras() as f64 / PALABRAS_POR_MINUTO * 60.0).round() as u32;
        format!("{}:{:02}", segundos / 60, segundos % 60)
    }

    /// Pone al dia `previo` y `estilos` despues de que el usuario escribio, borro o pego.
    fn sincronizar(&mut self) {
        let nuevo: Vec<char> = self.texto.chars().collect();
        if self.estilos.len() != self.previo.len() {
            self.estilos.resize(self.previo.len(), self.actual);
        }
        let inicio = self.previo.iter().zip(&nuevo).take_while(|(x, y)| x == y).count();
        let max_final = self.previo.len().min(nuevo.len()) - inicio;
        let final_igual = self.previo.iter().rev().zip(nuevo.iter().rev()).take(max_final).take_while(|(x, y)| x == y).count();
        let quitados = self.previo.len() - inicio - final_igual;
        let puestos = nuevo.len() - inicio - final_igual;
        self.estilos.drain(inicio..inicio + quitados);
        let e = self.actual;
        self.estilos.splice(inicio..inicio, std::iter::repeat_n(e, puestos));
        // Las notas siguen pegadas a su frase aunque se escriba antes o dentro de ella.
        notas::ajustar(&mut self.notas, inicio, quitados, puestos);
        self.previo = nuevo;
    }

    /// Toma de la seleccion (o del caracter anterior al cursor) el formato que muestra la cinta.
    fn actualizar_actual(&mut self) {
        let (a, b) = self.sel;
        let idx = if a < b { Some(a) } else { a.checked_sub(1) };
        if let Some(e) = idx.and_then(|i| self.estilos.get(i)) {
            self.actual = *e;
        }
    }

    fn aplicar(&mut self, accion: Accion) {
        let cambiar = |e: &mut Estilo| match accion {
            Accion::Fuente(f) => e.fuente = f,
            Accion::Tam(t) => e.tam = t,
            Accion::Color(c) => e.color = c,
            Accion::Fondo(c) => e.fondo = c,
        };
        let (a, b) = self.sel;
        let fin = b.min(self.estilos.len());
        if a < fin {
            for e in &mut self.estilos[a..fin] {
                cambiar(e);
            }
        }
        cambiar(&mut self.actual);
        self.devolver_foco = true;
    }

    /// Mete `s` en la posicion `pos` (en caracteres) con un solo estilo, sin pasar por `sincronizar`.
    fn insertar_con_estilo(&mut self, pos: usize, s: &str, estilo: Estilo) {
        let pos = pos.min(self.previo.len());
        let byte = self.texto.char_indices().nth(pos).map(|(b, _)| b).unwrap_or(self.texto.len());
        self.texto.insert_str(byte, s);
        if self.estilos.len() != self.previo.len() {
            self.estilos.resize(self.previo.len(), self.actual);
        }
        let nuevos: Vec<char> = s.chars().collect();
        let n = nuevos.len();
        self.previo.splice(pos..pos, nuevos);
        notas::ajustar(&mut self.notas, pos, 0, n);
        self.estilos.splice(pos..pos, std::iter::repeat_n(estilo, n));
    }

    fn poner_cursor(&mut self, inicio: usize, fin: usize) {
        self.sel = (inicio, fin);
        self.cursor_pendiente = Some((inicio, fin));
        self.devolver_foco = true;
    }

    /// Inserta "Bloque N" (el siguiente numero) en su propia linea, en el cursor, y deja el
    /// cursor debajo para escribir el texto del bloque. El texto de ejemplo no es texto real:
    /// es una sugerencia que dibuja `pagina` mientras esa linea esta vacia.
    fn insertar_bloque(&mut self) {
        let pos = self.sel.1.min(self.previo.len());
        let cursor = self.insertar_bloque_en(pos);
        self.poner_cursor(cursor, cursor);
    }

    /// Lo mismo que `insertar_bloque`, pero en la posicion `pos` (en caracteres) y sin mover el
    /// cursor del editor. Devuelve donde queda el cursor: la linea de debajo de "Bloque N".
    fn insertar_bloque_en(&mut self, pos: usize) -> usize {
        let pos = pos.min(self.previo.len());
        // (la posicion ya viene dada por quien llama)
        let numero = self.texto.split('\n').filter_map(numero_de_bloque).max().unwrap_or(0) + 1;
        let rotulo = format!("Bloque {numero}");
        let salto_antes = pos > 0 && self.previo.get(pos - 1) != Some(&'\n');
        // Como en Word: una linea en blanco arriba del bloque.
        let espacio_arriba = pos > 0;
        let hay_texto_despues = self.previo.get(pos).is_some_and(|c| *c != '\n');
        // Cada insercion va en `pos`, asi que se hacen de atras hacia adelante.
        if hay_texto_despues {
            self.insertar_con_estilo(pos, "\n", Estilo::default());
        }
        self.insertar_con_estilo(pos, "\n", Estilo::default());
        self.insertar_con_estilo(pos, &rotulo, Estilo::bloque());
        if espacio_arriba {
            self.insertar_con_estilo(pos, "\n", Estilo::default());
        }
        if salto_antes {
            self.insertar_con_estilo(pos, "\n", Estilo::default());
        }
        self.actual = Estilo::default();
        let cursor = pos + usize::from(salto_antes) + usize::from(espacio_arriba) + rotulo.chars().count() + 1;
        cursor
    }

    /// Crea el titulo (si no hay) y le da el foco para escribir.
    fn insertar_titulo(&mut self) {
        if self.titulo.is_none() {
            self.titulo = Some(String::new());
        }
        self.foco_titulo = true;
    }

    /// El guion completo como texto JSON: titulo, texto y el formato de cada tramo de letras.
    fn a_json(&self) -> String {
        self.json_del_guion(true)
    }

    /// El guion que se manda al celular: igual que el del archivo pero sin las notas, que no se
    /// leen en voz alta ni las usa el teleprompter.
    fn a_json_celular(&self) -> String {
        self.json_del_guion(false)
    }

    fn json_del_guion(&self, con_notas: bool) -> String {
        let mut tramos: Vec<serde_json::Value> = Vec::new();
        let total = self.previo.len();
        let rgba = |c: Color32| [c.r(), c.g(), c.b(), c.a()];
        let mut i = 0;
        while i < total {
            let e = self.estilos.get(i).copied().unwrap_or(self.actual);
            let mut n = 1;
            while i + n < total && self.estilos.get(i + n).copied().unwrap_or(self.actual) == e {
                n += 1;
            }
            let fuente = match e.fuente {
                Fuente::Sans => 0,
                Fuente::Serif => 1,
                Fuente::Mono => 2,
            };
            tramos.push(serde_json::json!({
                "n": n,
                "fuente": fuente,
                "tam": e.tam,
                "negrita": e.negrita,
                "color": rgba(e.color),
                "fondo": rgba(e.fondo),
            }));
            i += n;
        }
        let notas_json: Vec<serde_json::Value> = self
            .notas
            .iter()
            .filter(|_| con_notas)
            .map(notas::Nota::a_json)
            .collect();
        let doc = serde_json::json!({
            "formato": "guioncraft",
            "version": 1,
            "titulo": self.titulo,
            "texto": self.texto,
            "tramos": tramos,
            "notas": notas_json,
        });
        serde_json::to_string_pretty(&doc).unwrap_or_default()
    }

    /// Carga un guion guardado con `a_json`. Si el archivo no sirve, no cambia nada.
    fn desde_json(&mut self, s: &str) -> Result<(), String> {
        use serde_json::Value;
        let v: Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if v.get("formato").and_then(Value::as_str) != Some("guioncraft") {
            return Err("no es un guion de GuionCraft".into());
        }
        let texto = v.get("texto").and_then(Value::as_str).unwrap_or("").to_string();
        let titulo = v.get("titulo").and_then(Value::as_str).map(str::to_string);
        let mut estilos: Vec<Estilo> = Vec::new();
        for t in v.get("tramos").and_then(Value::as_array).into_iter().flatten() {
            let n = t.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
            let color = |clave: &str, por_defecto: Color32| -> Color32 {
                match t.get(clave).and_then(Value::as_array) {
                    Some(a) if a.len() == 4 => {
                        let g = |i: usize| a[i].as_u64().unwrap_or(0) as u8;
                        Color32::from_rgba_premultiplied(g(0), g(1), g(2), g(3))
                    }
                    _ => por_defecto,
                }
            };
            let e = Estilo {
                fuente: match t.get("fuente").and_then(Value::as_u64) {
                    Some(1) => Fuente::Serif,
                    Some(2) => Fuente::Mono,
                    _ => Fuente::Sans,
                },
                tam: t.get("tam").and_then(Value::as_f64).unwrap_or(16.0) as f32,
                negrita: t.get("negrita").and_then(Value::as_bool).unwrap_or(false),
                color: color("color", AUTO_TEXTO),
                fondo: color("fondo", Color32::TRANSPARENT),
                marca: false,
            };
            estilos.extend(std::iter::repeat_n(e, n));
        }
        estilos.resize(texto.chars().count(), Estilo::default());
        self.previo = texto.chars().collect();
        self.texto = texto;
        self.estilos = estilos;
        self.titulo = titulo;
        let total = self.previo.len();
        self.notas = v
            .get("notas")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|n| {
                let ini = (n.get("ini")?.as_u64()? as usize).min(total);
                let fin = (n.get("fin")?.as_u64()? as usize).min(total).max(ini);
                let texto_guardado = n.get("texto")?.as_str()?.to_string();
                // En guiones viejos los links estaban escritos dentro del texto: pasan a la lista de links.
                let (texto, viejos) = notas::separar_enlaces(&texto_guardado);
                let cadenas = |clave: &str| -> Vec<String> {
                    n.get(clave).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
                };
                let mut links = cadenas("links");
                for viejo in viejos {
                    if !links.contains(&viejo) {
                        links.push(viejo);
                    }
                }
                let archivos = cadenas("archivos");
                let imagenes = n
                    .get("imagenes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter_map(notas::ImagenNota::desde_base64)
                    .collect();
                Some(notas::Nota { ini, fin, texto, links, archivos, imagenes, abierta: false, comentando: false, elegida: false, destello: None, traer: false })
            })
            .collect();
        self.nota_foco = None;
        self.actual = Estilo::default();
        self.poner_cursor(0, 0);
        Ok(())
    }

    fn nombre_archivo(&self) -> String {
        match &self.ruta {
            Some(r) => r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            None => "Sin guardar".to_string(),
        }
    }

    /// Hay algo escrito que no esta guardado.
    fn hay_cambios(&self) -> bool {
        let vacio = self.texto.is_empty() && self.titulo.is_none();
        !vacio && self.a_json() != self.json_guardado
    }

    /// Antes de reemplazar el guion: si hay cambios sin guardar, pregunta si se descartan.
    fn confirmar_descartar(&self) -> bool {
        if !self.hay_cambios() {
            return true;
        }
        rfd::MessageDialog::new()
            .set_title("GuionCraft")
            .set_description("Hay cambios sin guardar. ¿Quieres descartarlos?")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
    }

    fn guardar_en(&mut self, ruta: std::path::PathBuf) {
        match std::fs::write(&ruta, self.a_json()) {
            Ok(()) => {
                self.json_guardado = self.a_json();
                self.ruta = Some(ruta);
                self.mensaje = format!("Guardado: {}", self.nombre_archivo());
                if let Some(r) = self.ruta.clone() {
                    self.recordar_reciente(&r);
                }
                if self.pestana == Pestana::Archivo {
                    self.pestana = Pestana::Inicio;
                }
            }
            Err(e) => self.mensaje = format!("No se pudo guardar: {e}"),
        }
    }

    fn guardar_como(&mut self) {
        let dialogo = rfd::FileDialog::new().add_filter("Guion de GuionCraft", &["guion"]).set_file_name("Guion.guion");
        if let Some(mut ruta) = dialogo.save_file() {
            if ruta.extension().is_none() {
                ruta.set_extension("guion");
            }
            self.guardar_en(ruta);
        }
    }

    fn ejecutar_archivo(&mut self, accion: AccionArchivo) {
        match accion {
            AccionArchivo::Nuevo => {
                if !self.confirmar_descartar() {
                    return;
                }
                let destino = if self.pestana == Pestana::Archivo { Pestana::Inicio } else { self.pestana };
                let (pestana, oscuro, tema) = (destino, self.oscuro, self.tema_aplicado);
                let hoja_blanca = self.hoja_blanca;
                // La conexion con el celular sigue aunque empieces un guion nuevo.
                let celular = (self.red.take(), std::mem::take(&mut self.ip), std::mem::take(&mut self.puerto), std::mem::take(&mut self.pin));
                // El servidor MCP tambien sigue encendido al empezar un guion nuevo.
                let mcp = (self.mcp.take(), std::mem::take(&mut self.mcp_puerto));
                let compartido = self.compartido.clone();
                *self = Self::default();
                self.pestana = pestana;
                self.oscuro = oscuro;
                self.hoja_blanca = hoja_blanca;
                (self.red, self.ip, self.puerto, self.pin) = celular;
                (self.mcp, self.mcp_puerto) = mcp;
                self.compartido = compartido;
                self.tema_aplicado = tema;
                self.poner_cursor(0, 0);
            }
            AccionArchivo::Abrir => {
                if !self.confirmar_descartar() {
                    return;
                }
                let dialogo = rfd::FileDialog::new().add_filter("Guion de GuionCraft", &["guion"]);
                let Some(ruta) = dialogo.pick_file() else { return };
                self.abrir_ruta(ruta);
            }
            AccionArchivo::Guardar => match self.ruta.clone() {
                Some(ruta) => self.guardar_en(ruta),
                None => self.guardar_como(),
            },
            AccionArchivo::GuardarComo => self.guardar_como(),
            AccionArchivo::ExportarTexto => self.exportar_texto(),
            AccionArchivo::ExportarPdf => self.exportar_pdf(),
            AccionArchivo::CopiarTexto => self.copiar_texto_limpio(),
        }
    }

    /// "¿Deseas guardar los cambios?" con Guardar, No guardar y Cancelar, como en Word.
    /// Aparece al cerrar la ventana si hay cambios sin guardar. Esc o un clic fuera = Cancelar.
    fn dialogo_cierre(&mut self, ctx: &egui::Context) {
        let nombre = if self.ruta.is_some() { self.nombre_archivo() } else { "el guion".to_string() };
        let mut eleccion: Option<u8> = None;
        #[allow(deprecated)]
        let id = egui::Id::new("confirmar_cierre");
        let respuesta = egui::Modal::new(id).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new("GuionCraft").strong().color(paleta().app));
            ui.add_space(8.0);
            ui.label(format!("¿Deseas guardar los cambios en {nombre}?"));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button("Guardar").clicked() {
                    eleccion = Some(0);
                }
                if ui.button("No guardar").clicked() {
                    eleccion = Some(1);
                }
                if ui.button("Cancelar").clicked() {
                    eleccion = Some(2);
                }
            });
        });
        if eleccion.is_none() && respuesta.should_close() {
            eleccion = Some(2);
        }
        match eleccion {
            Some(0) => {
                match self.ruta.clone() {
                    Some(ruta) => self.guardar_en(ruta),
                    None => self.guardar_como(),
                }
                self.confirmar_cierre = false;
                // Si no se pudo guardar (o se cancelo "Guardar como"), la ventana se queda abierta.
                if !self.hay_cambios() {
                    self.cerrar_ya = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Some(1) => {
                self.confirmar_cierre = false;
                self.cerrar_ya = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(2) => self.confirmar_cierre = false,
            _ => {}
        }
    }

    /// El guion para exportar: el titulo (si hay) y el texto, sin las lineas "Bloque N" y con una
    /// sola linea en blanco entre parrafos. Las notas no se incluyen.
    fn texto_limpio(&self) -> String {
        let mut salida: Vec<&str> = Vec::new();
        if let Some(t) = self.titulo.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            salida.push(t);
            salida.push("");
        }
        for linea in self.texto.split('\n') {
            if numero_de_bloque(linea).is_some() {
                continue;
            }
            let linea = linea.trim_end();
            if linea.is_empty() && salida.last().map_or(true, |l| l.is_empty()) {
                continue;
            }
            salida.push(linea);
        }
        while salida.last().is_some_and(|l| l.is_empty()) {
            salida.pop();
        }
        salida.join("\n")
    }

    /// Guarda el guion limpio en un .txt (el nombre sugerido es el del archivo del guion).
    fn exportar_texto(&mut self) {
        let texto = self.texto_limpio();
        if texto.is_empty() {
            self.mensaje = "No hay texto para exportar".to_string();
            return;
        }
        let sugerido = match &self.ruta {
            Some(r) => r.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Guion".to_string()),
            None => "Guion".to_string(),
        };
        let dialogo = rfd::FileDialog::new().add_filter("Texto", &["txt"]).set_file_name(format!("{sugerido}.txt"));
        let Some(mut ruta) = dialogo.save_file() else { return };
        if ruta.extension().is_none() {
            ruta.set_extension("txt");
        }
        match std::fs::write(&ruta, texto) {
            Ok(()) => self.mensaje = format!("Exportado: {}", ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Err(e) => self.mensaje = format!("No se pudo exportar: {e}"),
        }
    }

    /// Guarda el guion limpio en un PDF (titulo centrado y el texto debajo; sin "Bloque N" ni notas).
    fn exportar_pdf(&mut self) {
        let completo = self.texto_limpio();
        if completo.is_empty() {
            self.mensaje = "No hay texto para exportar".to_string();
            return;
        }
        // `texto_limpio` empieza con el titulo (si hay) y una linea en blanco: se separan.
        let titulo = self.titulo.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let cuerpo = match titulo {
            Some(t) => completo.strip_prefix(t).unwrap_or(&completo).trim_start_matches('\n'),
            None => &completo,
        };
        let sugerido = match &self.ruta {
            Some(r) => r.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Guion".to_string()),
            None => "Guion".to_string(),
        };
        let dialogo = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(format!("{sugerido}.pdf"));
        let Some(mut ruta) = dialogo.save_file() else { return };
        if ruta.extension().is_none() {
            ruta.set_extension("pdf");
        }
        match std::fs::write(&ruta, pdf::crear(titulo, cuerpo)) {
            Ok(()) => self.mensaje = format!("Exportado: {}", ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Err(e) => self.mensaje = format!("No se pudo exportar: {e}"),
        }
    }

    /// Copia el guion limpio al portapapeles.
    fn copiar_texto_limpio(&mut self) {
        let texto = self.texto_limpio();
        if texto.is_empty() {
            self.mensaje = "No hay texto para copiar".to_string();
            return;
        }
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(texto)) {
            Ok(()) => self.mensaje = "Guion copiado (sin Bloque N ni notas)".to_string(),
            Err(e) => self.mensaje = format!("No se pudo copiar: {e}"),
        }
    }

    fn barra_titulo(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("GuionCraft").strong().color(paleta().app));
            ui.add_space(14.0);
            for (pestana, nombre) in [(Pestana::Archivo, "Archivo"), (Pestana::Inicio, "Inicio"), (Pestana::Insertar, "Insertar"), (Pestana::Celular, "Celular"), (Pestana::IA, "IA"), (Pestana::Prompt, "Prompt")] {
                if ui.selectable_label(self.pestana == pestana, nombre).clicked() {
                    self.pagina_archivo = archivo::PaginaArchivo::Inicio;
                    self.pestana = pestana;
                }
            }
            // Cambiar entre modo oscuro y claro, a la derecha.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let actual = if !self.oscuro {
                    "Claro"
                } else if self.hoja_blanca {
                    "Oscuro con hoja blanca"
                } else {
                    "Oscuro"
                };
                let mut cambio = false;
                egui::ComboBox::from_id_salt("modo").selected_text(actual).width(180.0).show_ui(ui, |ui| {
                    for (nombre, oscuro, blanca) in [("Oscuro", true, false), ("Oscuro con hoja blanca", true, true), ("Claro", false, false)] {
                        if ui.selectable_label(nombre == actual, nombre).clicked() {
                            self.oscuro = oscuro;
                            self.hoja_blanca = blanca;
                            cambio = true;
                        }
                    }
                });
                ui.label(RichText::new("Modo").color(paleta().rotulo));
                if cambio {
                    // El modo ya cambio arriba; se redibuja con los colores nuevos.
                    ui.ctx().request_repaint();
                }
            });
        });
    }

    fn cinta(&mut self, ui: &mut egui::Ui) {
        match self.pestana {
            // Archivo no tiene cinta: es una pantalla completa (ver `archivo.rs`).
            Pestana::Archivo => {}
            Pestana::Inicio => self.cinta_inicio(ui),
            Pestana::Insertar => self.cinta_insertar(ui),
            Pestana::Celular => self.cinta_celular(ui),
            Pestana::IA => self.cinta_ia(ui),
            Pestana::Prompt => self.cinta_prompt(ui),
        }
    }

    fn red(&mut self, ctx: &egui::Context) -> &red::Red {
        self.red.get_or_insert_with(|| red::Red::nueva(ctx.clone()))
    }

    /// Pestana Celular: conexion con el agente de la PC para mandar el guion al teleprompter.
    /// Una vez conectado, el guion se manda solo cada vez que cambia (ver `enviar_si_cambio`).
    fn cinta_celular(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let info = self.red.as_ref().map(|r| r.info()).unwrap_or_default();
        let conectado = info.estado == red::Estado::Conectado;
        let conectando = info.estado == red::Estado::Conectando;
        let desconectado = info.estado == red::Estado::Desconectado;
        let mut conectar = false;
        let mut desconectar = false;
        let mut reenviar = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            grupo(ui, "Agente de la PC", |ui| {
                ui.label("IP");
                ui.add(egui::TextEdit::singleline(&mut self.ip).desired_width(100.0));
                ui.label("Puerto");
                ui.add(egui::TextEdit::singleline(&mut self.puerto).desired_width(46.0));
                ui.label("PIN");
                ui.add(egui::TextEdit::singleline(&mut self.pin).desired_width(40.0));
                let texto = if conectado { "Reconectar" } else { "Conectar" };
                if ui.add_enabled(!conectando, egui::Button::new(texto)).clicked() {
                    conectar = true;
                }
                if !desconectado && ui.button("Desconectar").clicked() {
                    desconectar = true;
                }
            });
            grupo(ui, "Estado", |ui| {
                let p = paleta();
                let (texto, color) = match &info.estado {
                    red::Estado::Desconectado => ("Sin conexión".to_string(), p.rotulo),
                    red::Estado::Conectando => ("Conectando…".to_string(), p.rotulo),
                    red::Estado::Conectado => match info.celulares {
                        Some(0) => ("Conectado · ningún celular recibe todavía".to_string(), p.app),
                        Some(n) => (format!("Conectado · guion enviado a {n} celular(es)"), p.app),
                        None => ("Conectado".to_string(), p.app),
                    },
                    red::Estado::Error(e) => (e.clone(), p.rojo),
                };
                ui.label(RichText::new(texto).color(color));
                if conectado && ui.button("Enviar ahora").clicked() {
                    reenviar = true;
                }
            });
        });
        if desconectar {
            if let Some(r) = &self.red {
                r.desconectar();
            }
        }
        if conectar {
            let (ip, puerto, pin) = (self.ip.clone(), self.puerto.clone(), self.pin.clone());
            self.ultimo_enviado.clear();
            self.red(&ctx).conectar(ip, puerto, pin);
        }
        if reenviar {
            self.ultimo_enviado.clear();
        }
    }

    /// Con el agente conectado, manda el guion al celular cada vez que cambia. Se revisa cada
    /// ~0,4 s (comparando el guion completo con el ultimo que se mando), asi no hace falta
    /// avisar desde cada lugar donde se puede cambiar algo.
    fn enviar_si_cambio(&mut self, ctx: &egui::Context) {
        let Some(red) = self.red.as_ref() else { return };
        if !matches!(red.info().estado, red::Estado::Conectado | red::Estado::Error(_)) {
            return;
        }
        let cada = Duration::from_millis(400);
        ctx.request_repaint_after(cada);
        if self.ultimo_chequeo.elapsed() < cada {
            return;
        }
        self.ultimo_chequeo = Instant::now();
        let json = self.a_json_celular();
        if json != self.ultimo_enviado {
            red.enviar(json.clone());
            self.ultimo_enviado = json;
        }
    }

    /// Crea una nota sobre la frase seleccionada y abre el panel para escribirla.
    fn agregar_nota(&mut self) {
        let (a, b) = self.sel;
        let fin = b.min(self.previo.len());
        if a >= fin {
            return;
        }
        self.notas.push(notas::Nota::nueva(a, fin));
        self.mostrar_notas = true;
        self.nota_foco = Some(self.notas.len() - 1);
    }

    /// La frase a la que pertenece la nota `i`, en una sola linea y recortada si es larga.
    /// Vacia si la frase se borro.
    fn frase_de(&self, i: usize) -> String {
        let n = &self.notas[i];
        let fin = n.fin.min(self.previo.len());
        if n.ini >= fin {
            return String::new();
        }
        let frase: String = self.previo[n.ini..fin].iter().collect();
        let frase = frase.split_whitespace().collect::<Vec<_>>().join(" ");
        if frase.chars().count() > 70 {
            format!("{}…", frase.chars().take(70).collect::<String>())
        } else {
            frase
        }
    }

    /// La textura de la imagen `k` de la nota `i` (se crea la primera vez que se muestra).
    fn textura_de_nota(&mut self, ctx: &egui::Context, i: usize, k: usize) -> Option<egui::TextureHandle> {
        let id = self.notas.get(i)?.imagenes.get(k)?.id;
        if let Some(textura) = self.texturas_notas.get(&id) {
            return Some(textura.clone());
        }
        let decodificada = image::load_from_memory(&self.notas[i].imagenes[k].png).ok()?.into_rgba8();
        let (ancho, alto) = decodificada.dimensions();
        let color = egui::ColorImage::from_rgba_unmultiplied([ancho as usize, alto as usize], decodificada.as_raw());
        let textura = ctx.load_texture(format!("nota-{id}"), color, egui::TextureOptions::LINEAR);
        self.texturas_notas.insert(id, textura.clone());
        Some(textura)
    }

    /// Pega en la nota `i` la imagen que esta copiada en el portapapeles de Windows.
    /// Con `forzar` falso (Ctrl+V), si lo copiado tambien es texto no hace nada: se pega como texto.
    fn pegar_imagen(&mut self, i: usize, forzar: bool) -> Result<(), String> {
        let mut portapapeles = arboard::Clipboard::new().map_err(|e| format!("No se pudo leer el portapapeles: {e}"))?;
        if !forzar && portapapeles.get_text().is_ok_and(|t| !t.is_empty()) {
            return Ok(());
        }
        let copiada = portapapeles.get_image().map_err(|_| "No hay una imagen copiada en el portapapeles".to_string())?;
        let (ancho, alto) = (copiada.width as u32, copiada.height as u32);
        let rgba = image::RgbaImage::from_raw(ancho, alto, copiada.bytes.into_owned()).ok_or("La imagen copiada no se pudo leer")?;
        let mut imagen = image::DynamicImage::ImageRgba8(rgba);
        // Se reduce para que el archivo .guion no engorde: el lado mas largo queda en 1280 px como maximo.
        if ancho.max(alto) > 1280 {
            imagen = imagen.thumbnail(1280, 1280);
        }
        let mut png = Vec::new();
        imagen
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|e| format!("No se pudo guardar la imagen: {e}"))?;
        let nota = self.notas.get_mut(i).ok_or("La nota ya no existe")?;
        nota.imagenes.push(notas::ImagenNota::desde_png(png));
        self.mensaje = "Imagen pegada en la nota".to_string();
        Ok(())
    }


    /// Pestana Prompt: se escribe la premisa y los minutos, y el boton copia el pedido listo para
    /// pegarlo en la sesion de la IA (con GuionCraft conectado).
    fn cinta_prompt(&mut self, ui: &mut egui::Ui) {
        let mut copiar = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            grupo(ui, "Premisa", |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.prompt_premisa).desired_width(460.0).hint_text("De qué trata el video"));
            });
            grupo(ui, "Duración", |ui| {
                ui.add(egui::DragValue::new(&mut self.prompt_minutos).range(1..=60).suffix(" min"));
                let palabras = palabras_para_minutos(self.prompt_minutos);
                ui.label(RichText::new(format!("≈ {palabras} palabras")).color(paleta().rotulo));
            });
            grupo(ui, "Pedido", |ui| {
                let lista = !self.prompt_premisa.trim().is_empty();
                let boton = ui.add_enabled(lista, egui::Button::new("Copiar prompt"));
                if boton.on_hover_text("Copia el pedido para pegarlo en la sesión de la IA").clicked() {
                    copiar = true;
                }
            });
        });
        if copiar {
            self.copiar_prompt();
        }
    }

    /// Arma el pedido para la IA con la premisa y la duracion, y lo deja en el portapapeles.
    fn copiar_prompt(&mut self) {
        let palabras = palabras_para_minutos(self.prompt_minutos);
        let texto = format!(
            concat!(
                "Usa GuionCraft para hacer un guion de video.\n\n",
                "Premisa: {}\n",
                "Duración: {} minutos (unas {} palabras, en bloques de 100 a 200 palabras).\n\n",
                "Sigue este orden y no saltes pasos:\n\n",
                "1. Investigación. Lee guia_investigacion y guia_datos, investiga con búsqueda web y entrégame el dossier con fuentes. ",
                "Marca qué es estimación y qué no pudiste confirmar. Si no tienes búsqueda web, avísame. ",
                "Espera mi aprobación antes de escribir nada.\n\n",
                "2. Redacción. Lee guia_estilo (y GUIA_ESTILO_BLOQUES si aplica). ",
                "Si el guion abierto ya tiene bloques escritos, léelos con get_guion_texto y usa ese tono como base. ",
                "Si está vacío, toma el guion de referencia solo como apoyo de voz y ritmo, ",
                "sin forzar groserías, moralejas ni remates artificiales.\n\n",
                "3. Entrega. Muéstrame primero solo el Bloque 1 aquí en el chat, para validar tono y ritmo. ",
                "No sigas con el resto hasta que yo lo apruebe. ",
                "No insertes nada en el guion de GuionCraft hasta que yo lo apruebe."
            ),
            self.prompt_premisa.trim(),
            self.prompt_minutos,
            palabras
        );
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(texto)) {
            Ok(()) => self.mensaje = "Prompt copiado: pégalo en la sesión de la IA".to_string(),
            Err(e) => self.mensaje = format!("No se pudo copiar: {e}"),
        }
    }

    /// Abre la barra de busqueda (Ctrl+F). Si hay una frase seleccionada en el guion, la pone en el
    /// campo, como en Word.
    fn abrir_busqueda(&mut self) {
        if !self.buscar_abierto {
            let (a, b) = self.sel;
            let b = b.min(self.previo.len());
            if a < b && b - a <= 80 {
                let seleccion: String = self.previo[a..b].iter().collect();
                if !seleccion.contains('\n') {
                    self.buscar_texto = seleccion;
                }
            }
        }
        self.buscar_abierto = true;
        self.buscar_foco = true;
        self.recalcular_busqueda();
        let desde = self.sel.0;
        self.buscar_actual = self.buscar_coincidencias.iter().position(|(a, _)| *a >= desde).unwrap_or(0);
        self.ir_a_coincidencia();
    }

    /// Busca lo escrito en la barra en todo el guion, sin distinguir mayusculas ni acentos.
    /// Guarda el inicio y el fin (en caracteres) de cada coincidencia, sin traslapes.
    fn recalcular_busqueda(&mut self) {
        self.buscar_coincidencias.clear();
        let consulta: Vec<char> = self.buscar_texto.chars().map(plegar).collect();
        if !consulta.is_empty() {
            let texto: Vec<char> = self.previo.iter().copied().map(plegar).collect();
            let n = consulta.len();
            let mut i = 0;
            while i + n <= texto.len() {
                if texto[i..i + n] == consulta[..] {
                    self.buscar_coincidencias.push((i, i + n));
                    i += n;
                } else {
                    i += 1;
                }
            }
        }
        if self.buscar_actual >= self.buscar_coincidencias.len() {
            self.buscar_actual = 0;
        }
    }

    /// Lleva la hoja hasta la coincidencia actual.
    fn ir_a_coincidencia(&mut self) {
        if let Some(&(inicio, _)) = self.buscar_coincidencias.get(self.buscar_actual) {
            self.desplazar_a = Some(inicio);
        }
    }

    /// Salta a la siguiente (`dir` > 0) o a la anterior (`dir` < 0), dando la vuelta al llegar al final.
    fn mover_busqueda(&mut self, dir: i32) {
        let n = self.buscar_coincidencias.len();
        if n == 0 {
            return;
        }
        self.buscar_actual = if dir > 0 { (self.buscar_actual + 1) % n } else { (self.buscar_actual + n - 1) % n };
        self.ir_a_coincidencia();
    }

    /// Cierra la barra. La coincidencia actual queda seleccionada en el guion, como en Word.
    fn cerrar_busqueda(&mut self) {
        self.buscar_abierto = false;
        match self.buscar_coincidencias.get(self.buscar_actual).copied() {
            Some((a, b)) => self.poner_cursor(a, b),
            None => self.devolver_foco = true,
        }
        self.buscar_coincidencias.clear();
    }

    /// Barra de busqueda (Ctrl+F): campo, "3 de 12", Anterior, Siguiente y Cerrar.
    /// Enter va a la siguiente, Mayus+Enter a la anterior y Esc cierra.
    fn barra_busqueda(&mut self, ui: &mut egui::Ui) {
        #[allow(deprecated)]
        let id = egui::Id::new("campo_buscar");
        // El guion puede haber cambiado desde el cuadro anterior: se vuelve a buscar.
        self.recalcular_busqueda();
        if self.buscar_foco {
            let mut estado = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let n = self.buscar_texto.chars().count();
            estado.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            estado.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
            self.buscar_foco = false;
        }
        let p = paleta();
        let mut cambio = false;
        let mut mover = 0i32;
        let mut cerrar = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new("Buscar").color(p.rotulo));
            let resp = ui.add(egui::TextEdit::singleline(&mut self.buscar_texto).id(id).desired_width(260.0).hint_text("Palabra o frase"));
            cambio = resp.changed();
            let (enter, mayus, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.modifiers.shift, i.key_pressed(egui::Key::Escape)));
            if resp.lost_focus() && enter {
                mover = if mayus { -1 } else { 1 };
                resp.request_focus();
            }
            if escape && (resp.has_focus() || resp.lost_focus()) {
                cerrar = true;
            }
            let total = self.buscar_coincidencias.len();
            if !self.buscar_texto.is_empty() {
                if total == 0 {
                    ui.label(RichText::new("Sin resultados").color(p.rojo));
                } else {
                    ui.label(RichText::new(format!("{} de {}", self.buscar_actual + 1, total)).color(p.rotulo));
                }
            }
            if ui.add_enabled(total > 0, egui::Button::new("Anterior")).on_hover_text("Mayús+Enter o Mayús+F3").clicked() {
                mover = -1;
            }
            if ui.add_enabled(total > 0, egui::Button::new("Siguiente")).on_hover_text("Enter o F3").clicked() {
                mover = 1;
            }
            if ui.button("Cerrar").on_hover_text("Esc").clicked() {
                cerrar = true;
            }
        });
        if cambio {
            // Al escribir se salta a la primera coincidencia desde donde esta el cursor del guion.
            self.recalcular_busqueda();
            let desde = self.sel.0;
            self.buscar_actual = self.buscar_coincidencias.iter().position(|(a, _)| *a >= desde).unwrap_or(0);
            self.ir_a_coincidencia();
        }
        if mover != 0 {
            self.mover_busqueda(mover);
        }
        if cerrar {
            self.cerrar_busqueda();
        }
        if cambio || mover != 0 || cerrar {
            ui.ctx().request_repaint();
        }
    }

    fn cinta_insertar(&mut self, ui: &mut egui::Ui) {
        let mut insercion = None;
        let mut agregar_nota = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            grupo(ui, "Título", |ui| {
                if ui.button("Insertar título").clicked() {
                    insercion = Some(Insercion::Titulo);
                }
            });
            grupo(ui, "Bloques", |ui| {
                if ui.button("Insertar bloque").clicked() {
                    insercion = Some(Insercion::Bloque);
                }
            });
            grupo(ui, "Notas", |ui| {
                let hay_seleccion = self.sel.0 < self.sel.1;
                let boton = ui.add_enabled(hay_seleccion, egui::Button::new("Insertar nota"));
                if boton.on_hover_text("Selecciona una frase del guion y pulsa para anotar qué poner ahí").clicked() {
                    agregar_nota = true;
                }
                let texto = if self.mostrar_notas { "Ocultar notas" } else { "Mostrar notas" };
                if ui.button(texto).clicked() {
                    self.mostrar_notas = !self.mostrar_notas;
                }
            });
        });
        if agregar_nota {
            self.agregar_nota();
        }
        if insercion.is_some() {
            self.insercion_pendiente = insercion;
        }
    }

    fn cinta_inicio(&mut self, ui: &mut egui::Ui) {
        let actual = self.actual;
        let mut pendiente = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            grupo(ui, "Fuente", |ui| {
                egui::ComboBox::from_id_salt("fuente")
                    .selected_text(actual.fuente.nombre())
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for f in Fuente::TODAS {
                            if ui.selectable_label(actual.fuente == f, f.nombre()).clicked() {
                                pendiente = Some(Accion::Fuente(f));
                            }
                        }
                    });
                let mut tam = actual.tam;
                if ui.add(egui::DragValue::new(&mut tam).range(8.0..=120.0).suffix(" pt")).changed() {
                    pendiente = Some(Accion::Tam(tam));
                }
            });

            grupo(ui, "Color de letra", |ui| {
                for (color, nombre) in COLORES_LETRA {
                    if muestra(ui, color, nombre) {
                        pendiente = Some(Accion::Color(color));
                    }
                }
                let mut c = adaptar(actual.color);
                if ui.color_edit_button_srgba(&mut c).changed() {
                    pendiente = Some(Accion::Color(c));
                }
            });

            grupo(ui, "Resaltado", |ui| {
                for (color, nombre) in COLORES_RESALTADO {
                    if muestra(ui, color, nombre) {
                        pendiente = Some(Accion::Fondo(color));
                    }
                }
                if muestra(ui, Color32::TRANSPARENT, "Quitar resaltado") {
                    pendiente = Some(Accion::Fondo(Color32::TRANSPARENT));
                }
            });
        });
        if pendiente.is_some() {
            self.pendiente = pendiente;
        }
    }

    fn estado(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let palabras = self.palabras();
            ui.label(format!("{palabras} palabras"));
            let sel = self.palabras_seleccion();
            if sel > 0 {
                ui.separator();
                ui.label(format!("{sel} seleccionadas"));
            }
            ui.separator();
            ui.label(format!("≈ {} de video", self.duracion()));
            ui.separator();
            ui.label(format!("{} caracteres", self.previo.len()));
            ui.separator();
            ui.label(self.nombre_archivo());
            if !self.mensaje.is_empty() {
                ui.separator();
                ui.label(RichText::new(&self.mensaje).color(paleta().rotulo));
            }
        });
    }

    fn pagina(&mut self, ui: &mut egui::Ui) {
        let p = paleta();
        #[allow(deprecated)]
        let id = egui::Id::new("editor_guion");
        #[allow(deprecated)]
        let id_titulo = egui::Id::new("titulo_guion");
        if let Some((a, b)) = self.cursor_pendiente.take() {
            let mut estado = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            estado.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
            estado.store(ui.ctx(), id);
        }
        if self.foco_titulo {
            ui.memory_mut(|m| m.request_focus(id_titulo));
            self.foco_titulo = false;
        } else if self.devolver_foco {
            ui.memory_mut(|m| m.request_focus(id));
            self.devolver_foco = false;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let ancho = (ui.available_width() - 48.0).clamp(320.0, 794.0 * ZOOM_HOJA);
            ui.vertical_centered(|ui| {
                ui.add_space(22.0);
                egui::Frame::new()
                    .fill(p.pagina)
                    .shadow(egui::Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha(if self.oscuro && !self.hoja_blanca { 110 } else { 45 }) })
                    .inner_margin(egui::Margin::symmetric(56, 48))
                    .show(ui, |ui| {
                        ui.set_width(ancho - 112.0);
                        ui.set_min_height(980.0 * ZOOM_HOJA);
                        ui.scope(|ui| {
                            let v = ui.visuals_mut();
                            v.extreme_bg_color = p.pagina;
                            v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                            v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                            v.widgets.active.bg_stroke = egui::Stroke::NONE;
                            // Ojo: egui dibuja las letras seleccionadas con el color de este trazo; si fuera "ninguno"
                            // (Stroke::NONE) el texto seleccionado se veria invisible.
                            // Grosor 0: el mismo trazo tambien dibuja el marco del campo con foco, y no se quiere marco.
                            v.selection.stroke = egui::Stroke::new(0.0, p.texto);
                            // Dentro de la hoja: seleccion, cursor y texto suave segun el color de la hoja.
                            v.selection.bg_fill = p.seleccion;
                            v.text_cursor.stroke = egui::Stroke::new(2.0, p.texto);
                            v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.texto);

                            // Titulo: un campo aparte, centrado. Enter pasa al texto del guion.
                            let mut ir_al_texto = false;
                            let mut quitar_titulo = false;
                            if let Some(t) = self.titulo.as_mut() {
                                let resp = egui::TextEdit::singleline(t)
                                    .id(id_titulo)
                                    .font(FontId::new(TAM_TITULO * ZOOM_HOJA, FontFamily::Name(FUENTE_SANS_NEGRITA.into())))
                                    .text_color(p.texto)
                                    .horizontal_align(egui::Align::Center)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Título")
                                    .show(ui)
                                    .response;
                                if resp.lost_focus() {
                                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        ir_al_texto = true;
                                    }
                                    quitar_titulo = t.trim().is_empty();
                                }
                                ui.add_space(14.0);
                            }
                            if quitar_titulo {
                                self.titulo = None;
                            }
                            if ir_al_texto {
                                self.poner_cursor(0, 0);
                                ui.ctx().request_repaint();
                            }

                            let estilos = &self.estilos;
                            // Que caracteres estan dentro de una frase con nota (se subrayan).
                            let resaltada = self.notas.iter().find(|n| n.elegida).or_else(|| self.nota_activa.and_then(|i| self.notas.get(i))).filter(|_| self.mostrar_notas);
                            let destello = resaltada.and_then(|n| n.destello).map(|t| t.elapsed().as_secs_f32()).filter(|s| *s < DESTELLO);
                            if destello.is_some() {
                                ui.ctx().request_repaint();
                            }
                            let color_marca = color_de_marca(destello);
                            let marcadas = match resaltada {
                                Some(n) => notas::marcas(std::slice::from_ref(n), self.previo.len()),
                                None => Vec::new(),
                            };
                            let por_defecto = self.actual;
                            // Coincidencias de la busqueda (Ctrl+F) por caracter: 1 = coincidencia, 2 = la actual.
                            let mut busqueda: Vec<u8> = Vec::new();
                            if self.buscar_abierto && !self.buscar_coincidencias.is_empty() {
                                let total = self.previo.len();
                                busqueda = vec![0; total];
                                for (k, &(a, b)) in self.buscar_coincidencias.iter().enumerate() {
                                    let valor = if k == self.buscar_actual { 2 } else { 1 };
                                    for marca in busqueda.iter_mut().take(b.min(total)).skip(a.min(total)) {
                                        *marca = valor;
                                    }
                                }
                            }
                            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, ancho_linea: f32| {
                                let texto = buf.as_str();
                                let mut job = egui::text::LayoutJob::default();
                                job.wrap.max_width = ancho_linea;
                                let formato = |e: Estilo, busca: u8| egui::text::TextFormat {
                                    font_id: FontId::new(e.tam * ZOOM_HOJA, e.fuente.familia(e.negrita)),
                                    color: adaptar(e.color),
                                    // La frase de la nota elegida (o de la que se esta escribiendo) se resalta.
                                    background: match busca {
                                        2 => color_busqueda(true),
                                        1 => color_busqueda(false),
                                        _ if e.marca => color_marca,
                                        _ => adaptar(e.fondo),
                                    },
                                    // (Ya no se subrayan las frases con nota: se veia como un error en el guion.)
                                    line_height: Some(e.tam * ZOOM_HOJA * ALTURA_NATURAL * INTERLINEADO + if e.negrita { ESPACIO_BLOQUE * ZOOM_HOJA } else { 0.0 }),
                                    ..Default::default()
                                };
                                let mut corrida: Option<(Estilo, u8)> = None;
                                let mut inicio = 0;
                                for (i, (byte, _)) in texto.char_indices().enumerate() {
                                    let mut e = estilos.get(i).copied().unwrap_or(por_defecto);
                                    e.marca = marcadas.get(i).copied().unwrap_or(false);
                                    let busca = busqueda.get(i).copied().unwrap_or(0);
                                    if corrida != Some((e, busca)) {
                                        if let Some((c, bc)) = corrida {
                                            job.append(&texto[inicio..byte], 0.0, formato(c, bc));
                                        }
                                        inicio = byte;
                                        corrida = Some((e, busca));
                                    }
                                }
                                match corrida {
                                    Some((c, bc)) => job.append(&texto[inicio..], 0.0, formato(c, bc)),
                                    None => job.append("", 0.0, formato(por_defecto, 0)),
                                }
                                ui.painter().layout_job(job)
                            };

                            let salida = egui::TextEdit::multiline(&mut self.texto)
                                .id(id)
                                .desired_width(f32::INFINITY)
                                .desired_rows(30)
                                .layouter(&mut layouter)
                                .hint_text("Escribe o pega tu guion aquí…")
                                .show(ui);

                            if self.mostrar_notas {
                                // Un puntito en el margen junto al renglon donde empieza cada frase con nota.
                                for n in self.notas.iter().filter(|n| n.ini < n.fin) {
                                    let r = salida.galley.pos_from_cursor(egui::text::CCursor::new(n.ini)).translate(salida.galley_pos.to_vec2());
                                    ui.painter().circle_filled(egui::pos2(salida.response.rect.left() - 14.0, r.center().y), 3.5, p.app);
                                }
                                // Un clic en el texto quita el resaltado; si cae en una frase con nota, el panel la abre.
                                if salida.response.clicked() || salida.response.drag_started() {
                                    let pos = salida.cursor_range.filter(|_| salida.response.clicked()).map(|r| r.as_sorted_char_range().start.0);
                                    let cual = pos.and_then(|pos| notas::en_posicion(&self.notas, pos));
                                    notas::elegir(&mut self.notas, cual);
                                    if let Some(n) = cual.and_then(|i| self.notas.get_mut(i)) {
                                        n.abierta = true;
                                        n.traer = true;
                                    }
                                    ui.ctx().request_repaint();
                                }
                            }

                            // Al saltar desde una nota, la frase queda al centro de la vista.
                            if let Some(pos) = self.desplazar_a.take() {
                                let r = salida.galley.pos_from_cursor(egui::text::CCursor::new(pos)).translate(salida.galley_pos.to_vec2());
                                ui.scroll_to_rect(r, Some(egui::Align::Center));
                            }

                            // Sugerencia gris en la linea vacia que sigue a un "Bloque N": no es texto, se va al escribir.
                            {
                                let lineas: Vec<&str> = self.texto.split('\n').collect();
                                let mut li = 0usize;
                                let mut primera_fila = true;
                                // Junto a cada "Bloque N": de cuando a cuando va y cuanto dura (solo se dibuja).
                                let tiempos = tiempos_de_bloques(&self.texto);
                                let mut bloque = 0usize;
                                for fila in &salida.galley.rows {
                                    if primera_fila && lineas.get(li).is_some_and(|l| numero_de_bloque(l).is_some()) {
                                        if let Some(&(desde, hasta)) = tiempos.get(bloque) {
                                            let r = fila.rect().translate(salida.galley_pos.to_vec2());
                                            ui.painter().text(
                                                r.right_center() + egui::vec2(16.0 * ZOOM_HOJA, 0.0),
                                                egui::Align2::LEFT_CENTER,
                                                format!("{} – {}  ·  {}", reloj(desde), reloj(hasta), reloj(hasta - desde)),
                                                FontId::new(12.0 * ZOOM_HOJA, FontFamily::Proportional),
                                                p.rotulo,
                                            );
                                        }
                                        bloque += 1;
                                    }
                                    if primera_fila
                                        && li > 0
                                        && lineas.get(li).is_some_and(|l| l.is_empty())
                                        && numero_de_bloque(lineas[li - 1]).is_some()
                                    {
                                        let r = fila.rect().translate(salida.galley_pos.to_vec2());
                                        ui.painter().text(
                                            r.left_center(),
                                            egui::Align2::LEFT_CENTER,
                                            PLACEHOLDER_BLOQUE,
                                            FontId::new(16.0 * ZOOM_HOJA, FontFamily::Proportional),
                                            p.rotulo,
                                        );
                                    }
                                    primera_fila = fila.ends_with_newline;
                                    if fila.ends_with_newline {
                                        li += 1;
                                    }
                                }
                            }

                            let cambio = salida.response.changed();
                            if cambio {
                                self.sincronizar();
                            }
                            if let Some(r) = salida.cursor_range {
                                let rango = r.as_sorted_char_range();
                                let nueva = (rango.start.0, rango.end.0);
                                let movio = nueva != self.sel;
                                self.sel = nueva;
                                if movio && !cambio {
                                    self.actualizar_actual();
                                }
                            }
                        });
                    });
                ui.add_space(22.0);
            });
        });
    }
}

impl eframe::App for GuionCraft {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // El modo se fija antes de dibujar nada: `paleta` y `adaptar` lo leen.
        MODO_OSCURO.store(self.oscuro, Ordering::Relaxed);
        HOJA_CLARA.store(!self.oscuro || self.hoja_blanca, Ordering::Relaxed);
        if self.tema_aplicado != Some(self.oscuro) {
            aplicar_tema(ui.ctx(), self.oscuro);
            self.tema_aplicado = Some(self.oscuro);
        }
        let p = paleta();

        // Al cerrar la ventana con cambios sin guardar se pregunta primero (como Word).
        if !self.cerrar_ya && ui.ctx().input(|i| i.viewport().close_requested()) && self.hay_cambios() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirmar_cierre = true;
        }

        // Ctrl+F abre la barra de busqueda; F3 y Mayus+F3 saltan a la siguiente y a la anterior.
        let (abrir_buscar, f3) = ui.input(|i| {
            let ctrl_f = i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::F);
            let f3 = if i.key_pressed(egui::Key::F3) { Some(if i.modifiers.shift { -1 } else { 1 }) } else { None };
            (ctrl_f, f3)
        });
        if abrir_buscar {
            if self.pestana == Pestana::Archivo {
                self.pestana = Pestana::Inicio;
            }
            self.abrir_busqueda();
        }
        if let (Some(dir), true) = (f3, self.buscar_abierto) {
            self.mover_busqueda(dir);
        }

        // La pantalla Archivo tapa el titulo, la cinta y la busqueda.
        let en_archivo = self.pestana == Pestana::Archivo;
        if !en_archivo {
        egui::Panel::top("titulo")
            .frame(egui::Frame::new().fill(p.barra).inner_margin(egui::Margin::symmetric(12, 5)))
            .show(ui, |ui| self.barra_titulo(ui));
        egui::Panel::top("cinta")
            .frame(egui::Frame::new().fill(p.cinta).inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ui, |ui| self.cinta(ui));
        }
        if self.buscar_abierto && !en_archivo {
            egui::Panel::top("buscar")
                .frame(egui::Frame::new().fill(p.barra).inner_margin(egui::Margin::symmetric(12, 5)))
                .show(ui, |ui| self.barra_busqueda(ui));
        }
        egui::Panel::bottom("estado")
            .frame(egui::Frame::new().fill(p.barra).inner_margin(egui::Margin::symmetric(12, 4)))
            .show(ui, |ui| self.estado(ui));

        let atajo = ui.input(|i| {
            let ctrl = i.modifiers.command;
            if ctrl && i.key_pressed(egui::Key::N) {
                Some(AccionArchivo::Nuevo)
            } else if ctrl && i.key_pressed(egui::Key::O) {
                Some(AccionArchivo::Abrir)
            } else if ctrl && i.modifiers.shift && i.key_pressed(egui::Key::S) {
                Some(AccionArchivo::GuardarComo)
            } else if ctrl && i.key_pressed(egui::Key::S) {
                Some(AccionArchivo::Guardar)
            } else {
                None
            }
        });
        if atajo.is_some() {
            self.archivo_pendiente = atajo;
        }
        if let Some(accion) = self.archivo_pendiente.take() {
            self.ejecutar_archivo(accion);
        }

        if let Some(accion) = self.pendiente.take() {
            self.aplicar(accion);
        }
        match self.insercion_pendiente.take() {
            Some(Insercion::Titulo) => self.insertar_titulo(),
            Some(Insercion::Bloque) => self.insertar_bloque(),
            None => {}
        }

        self.enviar_si_cambio(ui.ctx());
        // (El servidor MCP ya no se atiende aqui: contesta desde sus propios hilos, ver `mcp.rs`.)
        // Se mira `pestana` de nuevo: un atajo (Ctrl+N, Ctrl+O...) pudo haber salido de Archivo.
        if en_archivo {
            if self.pestana == Pestana::Archivo {
                if self.confirmar_cierre {
                    self.dialogo_cierre(ui.ctx());
                }
                self.pantalla_archivo(ui);
            } else {
                ui.ctx().request_repaint();
            }
            return;
        }
        self.panel_notas(ui);
        if self.confirmar_cierre {
            self.dialogo_cierre(ui.ctx());
        }

        // La hoja se dibuja con la paleta de su propio modo (blanca aunque el programa sea oscuro).
        let hoja_oscura = !HOJA_CLARA.load(Ordering::Relaxed);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.fondo))
            .show(ui, |ui| con_modo(hoja_oscura, || self.pagina(ui)));
    }
}


/// Abre una imagen de una nota en grande: la guarda en la carpeta temporal y la abre con el
/// navegador (o con lo que tengas configurado para abrir imagenes).
fn abrir_imagen(ctx: &egui::Context, imagen: &notas::ImagenNota) {
    let ruta = std::env::temp_dir().join(format!("guioncraft-nota-{}.png", imagen.id));
    if std::fs::write(&ruta, &imagen.png).is_ok() {
        let url = format!("file:///{}", ruta.to_string_lossy().replace('\\', "/").replace(' ', "%20"));
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}

/// Un grupo de la cinta: los controles arriba y el rotulo abajo, con una raya a la derecha.
fn grupo(ui: &mut egui::Ui, titulo: &str, controles: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| controles(ui));
        ui.label(RichText::new(titulo).size(10.5).color(paleta().rotulo));
    });
    ui.separator();
}

/// Cuadradito de color en la cinta. Devuelve `true` si lo tocaron.
/// `color` es el color guardado; en modo claro se dibuja su equivalente.
fn muestra(ui: &mut egui::Ui, color: Color32, nombre: &str) -> bool {
    let p = paleta();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
    let painter = ui.painter();
    let radio = egui::CornerRadius::same(3);
    if resp.hovered() {
        painter.rect_filled(rect.expand(2.0), radio, p.hover);
    }
    painter.rect_filled(rect, radio, p.borde_campo);
    if color == Color32::TRANSPARENT {
        painter.rect_filled(rect.shrink(1.0), radio, p.entrada);
        painter.line_segment([rect.left_bottom() + egui::vec2(3.0, -3.0), rect.right_top() + egui::vec2(-3.0, 3.0)], egui::Stroke::new(1.5, p.rojo));
    } else {
        painter.rect_filled(rect.shrink(1.0), radio, adaptar(color));
    }
    resp.on_hover_text(nombre).clicked()
}

fn instalar_fuentes(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let mut agregar = |nombre: &str, bytes: &'static [u8]| {
        f.font_data.insert(nombre.into(), Arc::new(egui::FontData::from_static(bytes)));
    };
    agregar("Inter", include_bytes!("../../../assets/fonts/Inter-Regular.ttf"));
    agregar("Mono", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"));
    agregar("Serif", include_bytes!("../../../assets/fonts/SourceSerif4-Regular.ttf"));
    agregar("InterNegrita", include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"));
    agregar("SerifNegrita", include_bytes!("../../../assets/fonts/SourceSerif4-Bold.ttf"));
    if let Some(p) = f.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "Inter".into());
    }
    if let Some(m) = f.families.get_mut(&FontFamily::Monospace) {
        m.insert(0, "Mono".into());
    }
    let mut serif = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    serif.insert(0, "Serif".into());
    f.families.insert(FontFamily::Name(FUENTE_SERIF.into()), serif);
    let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut sans_negrita = base.clone();
    sans_negrita.insert(0, "InterNegrita".into());
    f.families.insert(FontFamily::Name(FUENTE_SANS_NEGRITA.into()), sans_negrita);
    let mut serif_negrita = base;
    serif_negrita.insert(0, "SerifNegrita".into());
    f.families.insert(FontFamily::Name(FUENTE_SERIF_NEGRITA.into()), serif_negrita);
    ctx.set_fonts(f);
}

/// Los colores y espaciados de WordCraft, en modo oscuro o claro.
/// Usa `paleta()`, asi que `MODO_OSCURO` tiene que estar al dia antes de llamarla.
fn aplicar_tema(ctx: &egui::Context, oscuro: bool) {
    let p = paleta();
    let mut v = if oscuro { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.cinta;
    v.window_fill = p.cinta;
    v.extreme_bg_color = p.entrada;
    v.faint_bg_color = p.pagina;
    v.window_stroke = egui::Stroke::new(1.0, p.borde_fuerte);
    v.window_corner_radius = egui::CornerRadius::same(8);
    v.menu_corner_radius = egui::CornerRadius::same(6);
    v.selection.bg_fill = p.seleccion;
    v.selection.stroke = egui::Stroke::new(1.0, p.app);
    v.hyperlink_color = p.app;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.borde);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.texto);
    v.widgets.inactive.bg_fill = p.entrada;
    v.widgets.inactive.weak_bg_fill = p.entrada;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, p.borde_campo);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.texto);
    v.widgets.inactive.corner_radius = egui::CornerRadius::same(4);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.borde_fuerte);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, p.texto);
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(4);
    v.widgets.active.bg_fill = p.presionado;
    v.widgets.active.weak_bg_fill = p.presionado;
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, p.texto);
    v.widgets.active.corner_radius = egui::CornerRadius::same(4);
    v.widgets.open.bg_fill = p.presionado;
    v.widgets.open.weak_bg_fill = p.presionado;
    let tema = if oscuro { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_visuals_of(tema, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size = egui::vec2(24.0, 22.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.0));
    });
    ctx.options_mut(|o| {
        o.fallback_theme = tema;
        o.theme_preference = if oscuro { egui::ThemePreference::Dark } else { egui::ThemePreference::Light };
    });
}

/// El icono de GuionCraft (icono/guion.ico) para la ventana y la barra de tareas.
/// Va dentro del programa, asi que no hace falta el archivo para abrirlo.
fn icono_ventana() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../../../icono/guion.ico")) {
        Ok(imagen) => {
            let rgba = imagen.into_rgba8();
            let (width, height) = rgba.dimensions();
            egui::IconData { rgba: rgba.into_raw(), width, height }
        }
        // Si no se pudiera leer, queda el icono por defecto.
        Err(_) => egui::IconData::default(),
    }
}

/// La ventana de eframe. El guion vive en un `Mutex` compartido con el servidor MCP: la ventana
/// toma el candado solo mientras arma cada cuadro, y el servidor lo toma el tiempo justo para
/// contestar una orden. Asi la IA recibe respuesta aunque Windows no este dibujando la ventana.
struct Envoltura(Arc<std::sync::Mutex<GuionCraft>>);

impl eframe::App for Envoltura {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let mut guion = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        eframe::App::ui(&mut *guion, ui, frame);
    }
}

fn main() -> eframe::Result {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GuionCraft")
            .with_icon(icono_ventana())
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([560.0, 380.0]),
        ..Default::default()
    };
    eframe::run_native(
        "GuionCraft",
        opciones,
        Box::new(|cc| {
            instalar_fuentes(&cc.egui_ctx);
            // Arranca en modo oscuro (`MODO_OSCURO` ya vale `true`).
            aplicar_tema(&cc.egui_ctx, true);
            // Si el servidor MCP estaba encendido la ultima vez, se enciende solo con el puerto guardado.
            let compartido = Arc::new(std::sync::Mutex::new(GuionCraft::default()));
            {
                let mut app = compartido.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                app.compartido = Arc::downgrade(&compartido);
                app.cargar_config(&cc.egui_ctx);
            }
            Ok(Box::new(Envoltura(compartido)))
        }),
    )
}
