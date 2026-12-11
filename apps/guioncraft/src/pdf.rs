//! Generador minimo de PDF para exportar el guion limpio (sin dependencias).
//!
//! Hoja A4, letra Helvetica (una de las 14 fuentes que todo lector de PDF ya trae, asi el archivo
//! no lleva fuentes dentro), con acentos, enie y signos de apertura. Parte las lineas largas por
//! palabras y pasa a otra pagina cuando se acaba la hoja.

const ANCHO: f32 = 595.28;
const ALTO: f32 = 841.89;
const MARGEN: f32 = 72.0;

const TAM_TEXTO: f32 = 12.0;
const INTERLINEA: f32 = 18.0;
/// Espacio que se deja entre un parrafo y otro (cuando hay una linea en blanco).
const ESPACIO_PARRAFO: f32 = 12.0;
const TAM_TITULO: f32 = 20.0;
const INTERLINEA_TITULO: f32 = 26.0;
/// Las letras en negrita son un poco mas anchas que las normales: se mide con este factor.
const FACTOR_NEGRITA: f32 = 1.08;

/// La letra sin acento, para medirla como su letra base.
fn sin_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ñ' => 'N',
        'Ç' => 'C',
        _ => c,
    }
}

/// Ancho de la letra en Helvetica, en milesimas de tamano (tabla AFM estandar).
fn ancho_letra(c: char) -> f32 {
    let c = sin_acento(c);
    let w = match c {
        ' ' | '!' | ',' | '.' | '/' | ':' | ';' | '[' | '\\' | ']' | 'f' | 't' | 'I' => 278,
        '"' => 355,
        '#' | '$' | '0'..='9' | '?' | '_' | 'a' | 'b' | 'd' | 'e' | 'g' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' | 'L' => 556,
        '%' => 889,
        '&' | 'A' | 'B' | 'E' | 'K' | 'P' | 'S' | 'V' | 'X' | 'Y' => 667,
        '\'' => 191,
        '(' | ')' | '-' | '`' | 'r' | '¡' => 333,
        '*' => 389,
        '+' | '<' | '=' | '>' | '~' => 584,
        '@' => 1015,
        'C' | 'D' | 'H' | 'N' | 'R' | 'U' | 'w' => 722,
        'F' | 'T' | 'Z' | '¿' => 611,
        'G' | 'O' | 'Q' => 778,
        'J' | 'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' => 500,
        'M' | 'm' => 833,
        'W' => 944,
        '^' => 469,
        'i' | 'j' | 'l' | '‘' | '’' => 222,
        '{' | '}' => 334,
        '|' => 260,
        '—' | '…' => 1000,
        '“' | '”' => 333,
        '•' => 350,
        _ => 556,
    };
    w as f32
}

fn ancho_texto(texto: &str, tam: f32, factor: f32) -> f32 {
    texto.chars().map(ancho_letra).sum::<f32>() * tam / 1000.0 * factor
}

/// El caracter como byte de la codificacion WinAnsi (la que usa el PDF). Lo que no existe en
/// ella sale como "?".
fn a_winansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\t' => b' ',
        '€' => 0x80,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '\u{A0}'..='\u{FF}' => c as u32 as u8,
        _ => b'?',
    }
}

/// El texto listo para ir entre parentesis en el PDF.
fn escapar(texto: &str) -> String {
    let mut s = String::new();
    for c in texto.chars() {
        let b = a_winansi(c);
        match b {
            b'(' | b')' | b'\\' => {
                s.push('\\');
                s.push(b as char);
            }
            32..=126 => s.push(b as char),
            _ => s.push_str(&format!("\\{b:03o}")),
        }
    }
    s
}

/// Parte `texto` en renglones que no pasen de `max` puntos de ancho. Una palabra mas larga que
/// el renglon se corta por letras.
fn envolver(texto: &str, tam: f32, factor: f32, max: f32) -> Vec<String> {
    let mut renglones = Vec::new();
    let mut actual = String::new();
    for palabra in texto.split_whitespace() {
        let mut palabra = palabra.to_string();
        // Palabra que sola ya no cabe: se corta en pedazos.
        while ancho_texto(&palabra, tam, factor) > max {
            let mut corte = 0;
            let mut acumulado = 0.0;
            for (i, c) in palabra.char_indices() {
                acumulado += ancho_letra(c) * tam / 1000.0 * factor;
                if acumulado > max {
                    break;
                }
                corte = i + c.len_utf8();
            }
            if corte == 0 {
                corte = palabra.chars().next().map_or(0, char::len_utf8);
            }
            if !actual.is_empty() {
                renglones.push(std::mem::take(&mut actual));
            }
            renglones.push(palabra[..corte].to_string());
            palabra = palabra[corte..].to_string();
        }
        let prueba = if actual.is_empty() { palabra.clone() } else { format!("{actual} {palabra}") };
        if actual.is_empty() || ancho_texto(&prueba, tam, factor) <= max {
            actual = prueba;
        } else {
            renglones.push(std::mem::replace(&mut actual, palabra));
        }
    }
    if !actual.is_empty() {
        renglones.push(actual);
    }
    renglones
}

/// Las paginas que se van armando: cada una es el contenido (comandos de dibujo) de la hoja.
struct Hojas {
    paginas: Vec<String>,
    /// Altura (desde abajo) donde va el siguiente renglon.
    y: f32,
}

impl Hojas {
    fn nueva() -> Self {
        Self { paginas: vec![String::new()], y: ALTO - MARGEN }
    }

    /// Deja lugar para un renglon de `alto`; si no cabe, pasa a la pagina siguiente.
    fn reservar(&mut self, alto: f32) {
        if self.y - alto < MARGEN {
            self.paginas.push(String::new());
            self.y = ALTO - MARGEN;
        }
        self.y -= alto;
    }

    fn renglon(&mut self, x: f32, texto: &str, fuente: &str, tam: f32) {
        let y = self.y;
        if let Some(pagina) = self.paginas.last_mut() {
            pagina.push_str(&format!("BT /{fuente} {tam} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n", escapar(texto)));
        }
    }
}

/// Arma el PDF: `titulo` centrado y en negrita (si hay) y el `cuerpo` debajo. En el cuerpo, una
/// linea en blanco separa parrafos.
pub(crate) fn crear(titulo: Option<&str>, cuerpo: &str) -> Vec<u8> {
    let util = ANCHO - 2.0 * MARGEN;
    let mut hojas = Hojas::nueva();

    if let Some(t) = titulo.map(str::trim).filter(|t| !t.is_empty()) {
        for renglon in envolver(t, TAM_TITULO, FACTOR_NEGRITA, util) {
            hojas.reservar(INTERLINEA_TITULO);
            let ancho = ancho_texto(&renglon, TAM_TITULO, FACTOR_NEGRITA);
            hojas.renglon(((ANCHO - ancho) / 2.0).max(MARGEN), &renglon, "F2", TAM_TITULO);
        }
        hojas.y -= INTERLINEA_TITULO - INTERLINEA;
    }

    let mut en_blanco = false;
    for linea in cuerpo.split('\n') {
        if linea.trim().is_empty() {
            en_blanco = true;
            continue;
        }
        if en_blanco {
            hojas.y -= ESPACIO_PARRAFO;
            en_blanco = false;
        }
        for renglon in envolver(linea, TAM_TEXTO, 1.0, util) {
            hojas.reservar(INTERLINEA);
            hojas.renglon(MARGEN, &renglon, "F1", TAM_TEXTO);
        }
    }

    ensamblar(&hojas.paginas)
}

/// Junta las paginas en un archivo PDF: catalogo, lista de paginas, las dos fuentes y, por
/// cada pagina, su objeto y su contenido; al final la tabla de posiciones (xref).
fn ensamblar(paginas: &[String]) -> Vec<u8> {
    let mut pdf: Vec<u8> = Vec::new();
    let mut posiciones: Vec<usize> = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut objeto = |pdf: &mut Vec<u8>, contenido: &[u8]| {
        posiciones.push(pdf.len());
        let numero = posiciones.len();
        pdf.extend_from_slice(format!("{numero} 0 obj\n").as_bytes());
        pdf.extend_from_slice(contenido);
        pdf.extend_from_slice(b"\nendobj\n");
    };

    let hijos: String = (0..paginas.len()).map(|i| format!("{} 0 R ", 5 + 2 * i)).collect();
    objeto(&mut pdf, b"<< /Type /Catalog /Pages 2 0 R >>");
    objeto(&mut pdf, format!("<< /Type /Pages /Kids [ {hijos}] /Count {} >>", paginas.len()).as_bytes());
    objeto(&mut pdf, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    objeto(&mut pdf, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
    for (i, contenido) in paginas.iter().enumerate() {
        let pagina = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {ANCHO} {ALTO}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
            6 + 2 * i
        );
        objeto(&mut pdf, pagina.as_bytes());
        let flujo = format!("<< /Length {} >>\nstream\n{contenido}endstream", contenido.len());
        objeto(&mut pdf, flujo.as_bytes());
    }

    let inicio_xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", posiciones.len() + 1).as_bytes());
    for p in &posiciones {
        pdf.extend_from_slice(format!("{p:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{inicio_xref}\n%%EOF\n", posiciones.len() + 1).as_bytes());
    pdf
}
