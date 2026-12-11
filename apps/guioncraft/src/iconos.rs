//! Iconos SVG de la interfaz (los archivos estan en `assets/icons`).
//!
//! egui no dibuja SVG por si solo, asi que cada icono se convierte una sola vez en una imagen
//! blanca con transparencia (64 x 64) y se pinta con el color del tema (`tint`). Se lee lo
//! basico del SVG: el `viewBox`, un `translate(...)` si lo tiene, y los `<path>`, sean rellenos
//! (con la regla par-impar si el archivo la pide) o con trazo (como la carpeta). El dibujo lo
//! hace un rasterizador chico con 4 x 4 muestras por pixel para que los bordes salgan suaves.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use kurbo::{Affine, BezPath, Cap, Join, PathEl, Point, Stroke, StrokeOpts};

const COMENTARIO: &str = include_str!("../../../assets/icons/comentario.svg");
const LINK: &str = include_str!("../../../assets/icons/link.svg");
const IMAGEN: &str = include_str!("../../../assets/icons/imagen.svg");
const ARCHIVO: &str = include_str!("../../../assets/icons/archivo.svg");
const PEGAR: &str = include_str!("../../../assets/icons/pegar.svg");
const AGREGAR: &str = include_str!("../../../assets/icons/agregar.svg");
const CANCELAR: &str = include_str!("../../../assets/icons/cancelar.svg");

// Iconos de la pantalla Archivo (trazos de 24 x 24, estilo Lucide). Van aqui mismo, sin archivo aparte.
const ATRAS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M15 18l-6-6 6-6" stroke="white" stroke-width="2"/></svg>"#;
const INICIO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" stroke="white" stroke-width="2"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" stroke="white" stroke-width="2"/></svg>"#;
const NUEVO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z" stroke="white" stroke-width="2"/><path d="M14 2v6h6" stroke="white" stroke-width="2"/><path d="M12 18v-6" stroke="white" stroke-width="2"/><path d="M9 15h6" stroke="white" stroke-width="2"/></svg>"#;
const ABRIR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" stroke="white" stroke-width="2"/></svg>"#;
const GUARDAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" stroke="white" stroke-width="2"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7" stroke="white" stroke-width="2"/><path d="M7 3v4a1 1 0 0 0 1 1h7" stroke="white" stroke-width="2"/></svg>"#;
const GUARDAR_COMO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z" stroke="white" stroke-width="2"/><path d="M14 2v6h6" stroke="white" stroke-width="2"/><path d="M12 18v-6" stroke="white" stroke-width="2"/><path d="m9 15 3 3 3-3" stroke="white" stroke-width="2"/></svg>"#;
const EXPORTAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" stroke="white" stroke-width="2"/><path d="m16 17 5-5-5-5" stroke="white" stroke-width="2"/><path d="M21 12H9" stroke="white" stroke-width="2"/></svg>"#;

/// Lado (en pixeles) de la imagen de cada icono.
const LADO: usize = 64;
/// Muestras por lado de pixel para suavizar los bordes.
const MUESTRAS: usize = 4;

/// Las imagenes de los iconos, listas para pintar.
#[derive(Clone)]
pub(crate) struct Iconos {
    pub comentario: TextureHandle,
    pub link: TextureHandle,
    pub imagen: TextureHandle,
    pub archivo: TextureHandle,
    pub pegar: TextureHandle,
    pub agregar: TextureHandle,
    pub cancelar: TextureHandle,
    // Pantalla Archivo.
    pub atras: TextureHandle,
    pub inicio: TextureHandle,
    pub nuevo: TextureHandle,
    pub abrir: TextureHandle,
    pub guardar: TextureHandle,
    pub guardar_como: TextureHandle,
    pub exportar: TextureHandle,
}

/// Los iconos de la interfaz. Se crean la primera vez que se piden y se guardan en el contexto.
pub(crate) fn iconos(ctx: &Context) -> Iconos {
    #[allow(deprecated)]
    let id = egui::Id::new("iconos_svg_guioncraft");
    if let Some(ya_creados) = ctx.data(|d| d.get_temp::<Iconos>(id)) {
        return ya_creados;
    }
    let nuevos = Iconos {
        comentario: textura(ctx, "icono-comentario", COMENTARIO),
        link: textura(ctx, "icono-link", LINK),
        imagen: textura(ctx, "icono-imagen", IMAGEN),
        archivo: textura(ctx, "icono-archivo", ARCHIVO),
        pegar: textura(ctx, "icono-pegar", PEGAR),
        agregar: textura(ctx, "icono-agregar", AGREGAR),
        cancelar: textura(ctx, "icono-cancelar", CANCELAR),
        atras: textura(ctx, "icono-atras", ATRAS),
        inicio: textura(ctx, "icono-inicio", INICIO),
        nuevo: textura(ctx, "icono-nuevo", NUEVO),
        abrir: textura(ctx, "icono-abrir", ABRIR),
        guardar: textura(ctx, "icono-guardar", GUARDAR),
        guardar_como: textura(ctx, "icono-guardar-como", GUARDAR_COMO),
        exportar: textura(ctx, "icono-exportar", EXPORTAR),
    };
    ctx.data_mut(|d| d.insert_temp(id, nuevos.clone()));
    nuevos
}

fn textura(ctx: &Context, nombre: &str, svg: &str) -> TextureHandle {
    let rgba: Vec<u8> = rasterizar(svg).into_iter().flat_map(|alfa| [255, 255, 255, alfa]).collect();
    let imagen = ColorImage::from_rgba_unmultiplied([LADO, LADO], &rgba);
    ctx.load_texture(nombre, imagen, TextureOptions::LINEAR)
}

/// El valor de un atributo (`nombre="valor"`) dentro de un trozo de SVG.
fn atributo<'a>(texto: &'a str, nombre: &str) -> Option<&'a str> {
    let clave = format!(" {nombre}=\"");
    let inicio = texto.find(&clave)? + clave.len();
    let largo = texto[inicio..].find('"')?;
    Some(&texto[inicio..inicio + largo])
}

/// Lee `translate(x, y)`.
fn trasladar(texto: &str) -> Option<(f64, f64)> {
    let dentro = texto.strip_prefix("translate(")?.strip_suffix(')')?;
    let mut numeros = dentro.split(',').map(|n| n.trim().parse::<f64>());
    Some((numeros.next()?.ok()?, numeros.next()?.ok()?))
}

/// Dibuja el SVG y devuelve la transparencia (0 a 255) de cada pixel de la imagen de `LADO` x `LADO`.
fn rasterizar(svg: &str) -> Vec<u8> {
    let ancho_svg = atributo(svg, "viewBox")
        .and_then(|v| v.split_whitespace().nth(2).and_then(|n| n.parse::<f64>().ok()))
        .unwrap_or(24.0);
    let mover = atributo(svg, "transform").and_then(trasladar).unwrap_or((0.0, 0.0));
    let par_impar = svg.contains("fill-rule=\"evenodd\"");
    let lado_muestras = LADO * MUESTRAS;
    let escala = lado_muestras as f64 / ancho_svg;
    let transformacion = Affine::scale(escala) * Affine::translate(mover);

    let mut muestras = vec![false; lado_muestras * lado_muestras];
    let mut resto = svg;
    while let Some(pos) = resto.find("<path") {
        let fin = resto[pos..].find('>').map_or(resto.len(), |f| pos + f);
        let etiqueta = &resto[pos..fin];
        resto = &resto[fin..];
        let Some(Ok(mut camino)) = atributo(etiqueta, "d").map(BezPath::from_svg) else { continue };
        let con_trazo = atributo(etiqueta, "stroke").is_some_and(|s| s != "none");
        if con_trazo {
            let grosor = atributo(etiqueta, "stroke-width").and_then(|g| g.parse::<f64>().ok()).unwrap_or(1.0);
            let estilo = Stroke::new(grosor).with_caps(Cap::Round).with_join(Join::Round);
            camino = kurbo::stroke(camino.elements().iter().copied(), &estilo, &StrokeOpts::default(), 0.05);
        }
        camino.apply_affine(transformacion);
        rellenar(&aristas_de(&camino), par_impar && !con_trazo, &mut muestras, lado_muestras);
    }

    let mut alfa = vec![0u8; LADO * LADO];
    let total = (MUESTRAS * MUESTRAS) as u32;
    for py in 0..LADO {
        for px in 0..LADO {
            let mut dentro = 0u32;
            for sy in 0..MUESTRAS {
                for sx in 0..MUESTRAS {
                    if muestras[(py * MUESTRAS + sy) * lado_muestras + px * MUESTRAS + sx] {
                        dentro += 1;
                    }
                }
            }
            alfa[py * LADO + px] = (dentro * 255 / total) as u8;
        }
    }
    alfa
}

/// El contorno del camino como segmentos rectos (x1, y1, x2, y2), con cada tramo cerrado.
fn aristas_de(camino: &BezPath) -> Vec<[f64; 4]> {
    let mut aristas: Vec<[f64; 4]> = Vec::new();
    let mut inicio = Point::ZERO;
    let mut actual = Point::ZERO;
    kurbo::flatten(camino.elements().iter().copied(), 0.1, |el| match el {
        PathEl::MoveTo(p) => {
            if actual != inicio {
                aristas.push([actual.x, actual.y, inicio.x, inicio.y]);
            }
            inicio = p;
            actual = p;
        }
        PathEl::LineTo(p) => {
            aristas.push([actual.x, actual.y, p.x, p.y]);
            actual = p;
        }
        PathEl::ClosePath => {
            if actual != inicio {
                aristas.push([actual.x, actual.y, inicio.x, inicio.y]);
            }
            actual = inicio;
        }
        _ => {}
    });
    if actual != inicio {
        aristas.push([actual.x, actual.y, inicio.x, inicio.y]);
    }
    aristas
}

/// Pinta en `muestras` (un cuadrado de `lado` x `lado`) lo que queda dentro de las aristas.
fn rellenar(aristas: &[[f64; 4]], par_impar: bool, muestras: &mut [bool], lado: usize) {
    let mut cruces: Vec<(f64, i32)> = Vec::new();
    for fila in 0..lado {
        let y = fila as f64 + 0.5;
        cruces.clear();
        for &[x0, y0, x1, y1] in aristas {
            if (y0 <= y) != (y1 <= y) {
                let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                cruces.push((x, if y1 > y0 { 1 } else { -1 }));
            }
        }
        cruces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut vueltas = 0;
        for i in 0..cruces.len().saturating_sub(1) {
            vueltas += cruces[i].1;
            let dentro = if par_impar { vueltas % 2 != 0 } else { vueltas != 0 };
            if !dentro {
                continue;
            }
            let desde = (cruces[i].0 - 0.5).ceil().max(0.0) as usize;
            let hasta = ((cruces[i + 1].0 - 0.5).ceil().max(0.0) as usize).min(lado);
            for columna in desde..hasta {
                muestras[fila * lado + columna] = true;
            }
        }
    }
}
