//! Notas del guion: apuntes sobre una frase (que imagen, clip o link poner ahi cuando se edite
//! el video). Viven aparte del texto: no salen en la hoja, no cuentan como palabras y no van al
//! teleprompter ni al celular. Cada nota guarda que frase marca (inicio y fin, en caracteres),
//! un comentario, sus links, los archivos de la PC a los que apunta y las imagenes que se le
//! pegaron.
//!
//! Cuando se escribe o se borra algo, `ajustar` mueve las notas para que sigan pegadas a su frase.

use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Para darle a cada imagen un numero propio (sirve para reconocer su textura).
static PROXIMO_ID: AtomicU64 = AtomicU64::new(1);

/// Una imagen pegada en una nota, guardada como PNG (ya reducida) para que ocupe poco.
pub struct ImagenNota {
    /// Numero unico mientras GuionCraft esta abierto; no se guarda en el archivo.
    pub id: u64,
    pub png: Vec<u8>,
}

impl ImagenNota {
    pub fn desde_png(png: Vec<u8>) -> Self {
        Self { id: PROXIMO_ID.fetch_add(1, Ordering::Relaxed), png }
    }

    /// El PNG como texto, para guardarlo dentro del archivo .guion.
    pub fn a_base64(&self) -> String {
        STANDARD.encode(&self.png)
    }

    /// Lo contrario de `a_base64`. `None` si el texto no es una imagen guardada.
    pub fn desde_base64(texto: &str) -> Option<Self> {
        let png = STANDARD.decode(texto).ok()?;
        Some(Self::desde_png(png))
    }
}

/// Una nota sobre la frase `ini..fin` (en caracteres) del texto del guion.
pub struct Nota {
    pub ini: usize,
    pub fin: usize,
    /// Comentario libre ("poner esto en camara lenta"). Los links no van aqui: van en `links`.
    pub texto: String,
    /// Links (YouTube, imagenes, paginas...), sin repetir.
    pub links: Vec<String>,
    /// Rutas de archivos de la PC (clips, videos...) a los que apunta la nota.
    pub archivos: Vec<String>,
    pub imagenes: Vec<ImagenNota>,
    /// Solo para el panel: la nota esta desplegada (se ve su contenido). No se guarda en el archivo.
    pub abierta: bool,
    /// Solo para el panel: se eligio "Comentario" en "+ Agregar", asi que se ve el campo del
    /// comentario aunque todavia este vacio. No se guarda en el archivo.
    pub comentando: bool,
    /// Solo para el panel: es la nota elegida (su frase queda resaltada y la tarjeta con borde).
    /// No se guarda en el archivo.
    pub elegida: bool,
    /// Cuando se salto a su frase, para el destello. No se guarda en el archivo.
    pub destello: Option<std::time::Instant>,
    /// El panel tiene que desplazarse hasta esta nota. No se guarda en el archivo.
    pub traer: bool,
}

impl Nota {
    /// Una nota nueva y vacia sobre la frase `ini..fin`, abierta para escribir en ella.
    pub fn nueva(ini: usize, fin: usize) -> Self {
        Self { ini, fin, texto: String::new(), links: Vec::new(), archivos: Vec::new(), imagenes: Vec::new(), abierta: true, comentando: false, elegida: false, destello: None, traer: false }
    }

    /// Agrega un link (si todavia no esta).
    pub fn agregar_link(&mut self, link: String) {
        if !self.links.contains(&link) {
            self.links.push(link);
        }
    }

    /// Agrega la ruta de un archivo (si todavia no esta).
    pub fn agregar_archivo(&mut self, ruta: String) {
        if !self.archivos.contains(&ruta) {
            self.archivos.push(ruta);
        }
    }

    /// Lo que tiene la nota, en una linea ("comentario · 2 links · 1 archivo · 1 imagen").
    pub fn resumen(&self) -> String {
        let plural = |n: usize, uno: &str, varios: &str| if n == 1 { format!("1 {uno}") } else { format!("{n} {varios}") };
        let mut partes: Vec<String> = Vec::new();
        if !self.texto.trim().is_empty() {
            partes.push("comentario".to_string());
        }
        if !self.links.is_empty() {
            partes.push(plural(self.links.len(), "link", "links"));
        }
        if !self.archivos.is_empty() {
            partes.push(plural(self.archivos.len(), "archivo", "archivos"));
        }
        if !self.imagenes.is_empty() {
            partes.push(plural(self.imagenes.len(), "imagen", "imágenes"));
        }
        if partes.is_empty() {
            "Nota vacía".to_string()
        } else {
            partes.join(" · ")
        }
    }

    /// La nota tal como se guarda en el archivo .guion.
    pub fn a_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ini": self.ini,
            "fin": self.fin,
            "texto": self.texto,
            "links": self.links,
            "archivos": self.archivos,
            "imagenes": self.imagenes.iter().map(ImagenNota::a_base64).collect::<Vec<_>>(),
        })
    }
}

/// Deja como elegida solo la nota `cual` (o ninguna) y apaga cualquier destello.
pub fn elegir(notas: &mut [Nota], cual: Option<usize>) {
    for (i, n) in notas.iter_mut().enumerate() {
        n.elegida = cual == Some(i);
        n.destello = None;
    }
}

/// La nota cuya frase toca la posicion `pos` (en caracteres). Si hay varias, la de frase mas corta.
pub fn en_posicion(notas: &[Nota], pos: usize) -> Option<usize> {
    notas
        .iter()
        .enumerate()
        .filter(|(_, n)| n.ini < n.fin && n.ini <= pos && pos <= n.fin)
        .min_by_key(|(_, n)| n.fin - n.ini)
        .map(|(i, _)| i)
}

/// Ajusta las notas despues de un cambio en el texto: en la posicion `inicio` se quitaron
/// `quitados` caracteres y se pusieron `puestos`.
///
/// - Lo que se escribe justo antes de la frase, o justo despues, no entra en la nota.
/// - Lo que se escribe dentro de la frase la agranda.
/// - Si se borra toda la frase, la nota queda "huerfana" (`ini == fin`): sigue en la lista para
///   que decidas si la borras, pero ya no marca nada.
pub fn ajustar(notas: &mut [Nota], inicio: usize, quitados: usize, puestos: usize) {
    if quitados == 0 && puestos == 0 {
        return;
    }
    for n in notas.iter_mut() {
        if n.ini >= n.fin {
            // Huerfana: solo acompana al texto, sin marcar nada.
            let p = mover_fin(n.fin, inicio, quitados, puestos);
            n.ini = p;
            n.fin = p;
            continue;
        }
        let nuevo_ini = mover_ini(n.ini, inicio, quitados, puestos);
        let nuevo_fin = mover_fin(n.fin, inicio, quitados, puestos);
        if nuevo_ini >= nuevo_fin {
            n.ini = nuevo_fin;
            n.fin = nuevo_fin;
        } else {
            n.ini = nuevo_ini;
            n.fin = nuevo_fin;
        }
    }
}

/// Nueva posicion del inicio de una frase.
fn mover_ini(p: usize, inicio: usize, quitados: usize, puestos: usize) -> usize {
    if p < inicio {
        p
    } else if p >= inicio + quitados {
        p - quitados + puestos
    } else {
        // Estaba dentro de lo que se reemplazo: empieza despues de lo nuevo.
        inicio + puestos
    }
}

/// Nueva posicion del final de una frase.
fn mover_fin(p: usize, inicio: usize, quitados: usize, puestos: usize) -> usize {
    if p <= inicio {
        p
    } else if p >= inicio + quitados {
        p - quitados + puestos
    } else {
        // Estaba dentro de lo que se reemplazo: termina donde empezo el cambio.
        inicio
    }
}

/// Los links (http:// o https://) escritos en un texto, sin repetir y sin la puntuacion que
/// suele quedar pegada al final (comas, puntos, parentesis...).
pub fn enlaces(texto: &str) -> Vec<String> {
    let mut lista: Vec<String> = Vec::new();
    for palabra in texto.split_whitespace() {
        // En minusculas solo ASCII: las posiciones son las mismas que en `palabra`.
        let minusculas = palabra.to_ascii_lowercase();
        let Some(inicio) = minusculas.find("http://").or_else(|| minusculas.find("https://")) else {
            continue;
        };
        let enlace = palabra[inicio..].trim_end_matches(|c: char| ".,;:!?)]}>\"'»”".contains(c));
        if enlace.len() > "https://".len() && !lista.iter().any(|e| e == enlace) {
            lista.push(enlace.to_string());
        }
    }
    lista
}

/// Separa un texto en (texto sin los links, links). Sirve para sacar los links que se pegaron
/// dentro de un comentario y para pasar a links las notas de guiones viejos, donde los links
/// estaban escritos en el texto.
pub fn separar_enlaces(texto: &str) -> (String, Vec<String>) {
    let links = enlaces(texto);
    if links.is_empty() {
        return (texto.to_string(), links);
    }
    let mut limpio: Vec<String> = Vec::new();
    for linea in texto.lines() {
        let resto = linea.split_whitespace().filter(|palabra| enlaces(palabra).is_empty()).collect::<Vec<_>>().join(" ");
        // Sin lineas en blanco seguidas ni al principio.
        if resto.is_empty() && limpio.last().is_none_or(|ultima| ultima.is_empty()) {
            continue;
        }
        limpio.push(resto);
    }
    while limpio.last().is_some_and(|linea| linea.is_empty()) {
        limpio.pop();
    }
    (limpio.join("\n"), links)
}

/// Para cada caracter del texto, si esta dentro de la frase de alguna nota (de las que se pasan).
pub fn marcas(notas: &[Nota], total: usize) -> Vec<bool> {
    let mut m = vec![false; total];
    for n in notas {
        for marca in m.iter_mut().take(n.fin.min(total)).skip(n.ini) {
            *marca = true;
        }
    }
    m
}
