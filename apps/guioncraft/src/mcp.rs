//! Servidor MCP de GuionCraft: deja que una IA (Claude, ChatGPT...) lea el guion que tienes
//! abierto, en vivo (incluso lo que todavia no guardaste), junto con sus notas, y que cree,
//! edite o borre notas.
//!
//! Funciona igual que el puente de VS Code: GuionCraft abre un puerto local (solo 127.0.0.1),
//! y el programa `guioncraft-mcp` (carpeta `mcp/` del proyecto) habla MCP con la IA y le manda
//! a este puerto cada orden como un JSON: `{"type": "listar_notas", "params": {}}`. La
//! respuesta es `{"status": "success", "result": ...}` o `{"status": "error", "message": ...}`.
//!
//! El guion vive dentro de un `Mutex` que comparten la ventana y los hilos de red. La ventana
//! toma el candado solo mientras dibuja un cuadro; cada conexion lo toma el tiempo justo para
//! contestar la orden. Asi el servidor responde al instante aunque la ventana este en segundo
//! plano, tapada o minimizada y Windows no la este dibujando. Antes de cada cambio se guarda un
//! respaldo (en memoria y en la carpeta `respaldos`) para poder deshacerlo.
//! La IA puede cambiar las notas, el texto, el titulo y los bloques, guardar y abrir guiones.

use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::Duration;

use egui::{Color32, RichText};
use serde_json::{Value, json};

use crate::notas::{Nota, separar_enlaces};
use crate::{COLORES_LETRA, COLORES_RESALTADO, Estilo, GuionCraft, PALABRAS_POR_MINUTO, grupo, numero_de_bloque, paleta};

/// Cuantos estados anteriores se guardan en memoria para poder deshacer lo que hace la IA.
const MAX_HISTORIAL: usize = 10;

/// Cuantos respaldos en archivo se conservan (carpeta `respaldos` junto al guion).
const MAX_RESPALDOS: usize = 20;

/// El guion compartido entre la ventana y el servidor (referencia debil: no impide que el
/// programa se cierre).
pub type Compartido = Weak<Mutex<GuionCraft>>;

/// El servidor encendido. Al soltarlo (apagar el interruptor o cerrar el programa) se cierra el puerto.
pub struct Servidor {
    pub puerto: u16,
    parar: Arc<AtomicBool>,
}

impl Servidor {
    /// Abre el puerto `puerto` (solo en esta PC) y empieza a escuchar en otro hilo.
    pub fn iniciar(puerto: u16, ctx: egui::Context, guion: Compartido) -> Result<Self, String> {
        let escucha = TcpListener::bind(("127.0.0.1", puerto)).map_err(|e| format!("No se pudo abrir el puerto {puerto}: {e}"))?;
        escucha.set_nonblocking(true).map_err(|e| e.to_string())?;
        let parar = Arc::new(AtomicBool::new(false));
        let parar_hilo = Arc::clone(&parar);
        thread::spawn(move || aceptar(&escucha, &guion, &ctx, &parar_hilo));
        Ok(Self { puerto, parar })
    }
}

impl Drop for Servidor {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

fn error(mensaje: &str) -> Value {
    json!({ "status": "error", "message": mensaje })
}

/// Acepta conexiones hasta que se apaga el servidor; cada una se atiende en su propio hilo.
fn aceptar(escucha: &TcpListener, guion: &Compartido, ctx: &egui::Context, parar: &Arc<AtomicBool>) {
    while !parar.load(Ordering::Relaxed) {
        match escucha.accept() {
            Ok((conexion, _)) => {
                let (guion, ctx, parar) = (guion.clone(), ctx.clone(), Arc::clone(parar));
                thread::spawn(move || atender_conexion(conexion, &guion, &ctx, &parar));
            }
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Lee ordenes JSON de una conexion y contesta cada una, hasta que el otro lado se desconecta.
fn atender_conexion(conexion: TcpStream, guion: &Compartido, ctx: &egui::Context, parar: &AtomicBool) {
    if conexion.set_nonblocking(false).is_err() {
        return;
    }
    let Ok(lectura) = conexion.try_clone() else { return };
    let ordenes = serde_json::Deserializer::from_reader(BufReader::new(lectura)).into_iter::<Value>();
    let mut escritura = conexion;
    for orden in ordenes {
        let Ok(orden) = orden else { break };
        let respuesta = consultar(&orden, guion, ctx, parar);
        if escritura.write_all(respuesta.to_string().as_bytes()).is_err() {
            break;
        }
    }
}

/// Contesta una orden tomando el candado del guion. No depende de que la ventana dibuje: la
/// ventana solo tiene el candado mientras arma un cuadro, asi que la espera es minima.
fn consultar(orden: &Value, guion: &Compartido, ctx: &egui::Context, parar: &AtomicBool) -> Value {
    if parar.load(Ordering::Relaxed) {
        return error("GuionCraft cerró el servidor MCP");
    }
    let Some(guion) = guion.upgrade() else {
        return error("GuionCraft cerró el servidor MCP");
    };
    let respuesta = {
        let mut guion = guion.lock().unwrap_or_else(PoisonError::into_inner);
        match guion.responder_mcp(orden) {
            Ok(resultado) => json!({ "status": "success", "result": resultado }),
            Err(mensaje) => error(&mensaje),
        }
    };
    // Pide un cuadro para que la ventana muestre el cambio en cuanto pueda dibujar.
    ctx.request_repaint();
    respuesta
}

/// Un bloque del guion: la linea "Bloque N" y todo lo que sigue hasta el proximo bloque.
struct Bloque {
    numero: u32,
    rotulo: String,
    /// Posicion (en caracteres) donde empieza la linea "Bloque N".
    ini: usize,
    texto: String,
}

impl Bloque {
    fn palabras(&self) -> usize {
        self.texto.split_whitespace().count()
    }
}

/// Duracion `m:ss` de `palabras` palabras habladas.
fn duracion_de(palabras: usize) -> String {
    let segundos = (palabras as f64 / PALABRAS_POR_MINUTO * 60.0).round() as u32;
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

/// El valor de texto de un parametro, si viene.
fn cadena<'a>(params: &'a Value, clave: &str) -> Option<&'a str> {
    params.get(clave).and_then(Value::as_str)
}

/// Una lista de textos de un parametro (sin vacios), si viene.
fn lista_cadenas(params: &Value, clave: &str) -> Option<Vec<String>> {
    let lista = params.get(clave)?.as_array()?;
    Some(lista.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
}

/// Pone en la nota lo que viene en los parametros: `links` y `archivos` reemplazan a los que
/// tenia; `comentario` reemplaza el comentario (y los links escritos dentro pasan a la lista).
fn aplicar_datos(nota: &mut Nota, params: &Value) {
    if let Some(lista) = lista_cadenas(params, "links") {
        nota.links.clear();
        for link in lista {
            nota.agregar_link(link);
        }
    }
    if let Some(lista) = lista_cadenas(params, "archivos") {
        nota.archivos.clear();
        for ruta in lista {
            nota.agregar_archivo(ruta);
        }
    }
    if let Some(comentario) = cadena(params, "comentario") {
        let (texto, links) = separar_enlaces(comentario);
        nota.texto = texto;
        for link in links {
            nota.agregar_link(link);
        }
    }
}

impl GuionCraft {
    /// Contesta una orden que llego por el puerto. La llama el hilo de cada conexion con el
    /// candado del guion tomado, sin esperar a que la ventana dibuje un cuadro.
    fn responder_mcp(&mut self, orden: &Value) -> Result<Value, String> {
        let params = orden.get("params").cloned().unwrap_or(Value::Null);
        match orden.get("type").and_then(Value::as_str).unwrap_or("") {
            "ping" => Ok(json!({ "mensaje": "pong" })),
            "get_guion_info" => Ok(self.info_mcp()),
            "get_guion_texto" => Ok(json!({ "titulo": self.titulo, "texto": self.texto })),
            "get_bloque" => self.bloque_mcp(&params),
            "estadisticas_bloques" => Ok(self.estadisticas_mcp()),
            "buscar" => self.buscar_mcp(&params),
            "listar_notas" => Ok(self.notas_mcp()),
            "crear_nota" => self.crear_nota_mcp(&params),
            "editar_nota" => self.editar_nota_mcp(&params),
            "borrar_nota" => self.borrar_nota_mcp(&params),
            "get_formato" => self.formato_mcp(&params),
            "get_imagen_nota" => self.imagen_nota_mcp(&params),
            "reemplazar_texto" => self.reemplazar_texto_mcp(&params),
            "insertar_texto" => self.insertar_texto_mcp(&params),
            "insertar_bloque" => self.insertar_bloque_mcp(&params),
            "poner_titulo" => self.poner_titulo_mcp(&params),
            "deshacer_cambio" => self.deshacer_mcp(),
            "guardar" => self.guardar_mcp(&params),
            "abrir" => self.abrir_mcp(&params),
            otra => Err(format!("Orden desconocida: {otra}")),
        }
    }

    /// Resumen del guion abierto.
    fn info_mcp(&self) -> Value {
        json!({
            "archivo": self.nombre_archivo(),
            "ruta": self.ruta.as_ref().map(|r| r.to_string_lossy().into_owned()),
            "titulo": self.titulo,
            "palabras": self.palabras(),
            "duracion_estimada": self.duracion(),
            "caracteres": self.previo.len(),
            "bloques": self.bloques_mcp().len(),
            "notas": self.notas.len(),
            "cambios_sin_guardar": self.hay_cambios(),
            "cambios_para_deshacer": self.historial_mcp.len(),
        })
    }

    /// Los bloques del guion, en orden.
    fn bloques_mcp(&self) -> Vec<Bloque> {
        let mut lista: Vec<Bloque> = Vec::new();
        let mut pos = 0;
        for linea in self.texto.split('\n') {
            match numero_de_bloque(linea) {
                Some(numero) => lista.push(Bloque { numero, rotulo: linea.trim().to_string(), ini: pos, texto: String::new() }),
                None => {
                    if let Some(bloque) = lista.last_mut() {
                        if !bloque.texto.is_empty() {
                            bloque.texto.push('\n');
                        }
                        bloque.texto.push_str(linea);
                    }
                }
            }
            pos += linea.chars().count() + 1;
        }
        for bloque in &mut lista {
            bloque.texto = bloque.texto.trim().to_string();
        }
        lista
    }

    /// El texto de un solo bloque, con sus palabras y su duracion.
    fn bloque_mcp(&self, params: &Value) -> Result<Value, String> {
        let numero = params.get("numero").and_then(Value::as_u64).ok_or("Falta el parámetro 'numero'")? as u32;
        let bloques = self.bloques_mcp();
        let bloque = bloques.iter().find(|b| b.numero == numero).ok_or_else(|| format!("No existe el Bloque {numero}"))?;
        let palabras = bloque.palabras();

        let notas: Vec<Value> = (0..self.notas.len())
            .filter(|&i| self.bloque_de(self.notas[i].ini).as_deref() == Some(bloque.rotulo.as_str()))
            .map(|i| self.nota_mcp(i))
            .collect();
        Ok(json!({
            "bloque": bloque.rotulo,
            "inicio": bloque.ini,
            "texto": bloque.texto,
            "palabras": palabras,
            "duracion_estimada": duracion_de(palabras),
            "notas": notas,
        }))
    }

    /// Palabras y duracion de cada bloque, para ver cuales son demasiado largos.
    fn estadisticas_mcp(&self) -> Value {
        let bloques = self.bloques_mcp();
        let total: usize = bloques.iter().map(Bloque::palabras).sum();
        let lista: Vec<Value> = bloques
            .iter()
            .map(|b| {
                let palabras = b.palabras();
                let porcentaje = if total == 0 { 0.0 } else { (palabras as f64 / total as f64 * 1000.0).round() / 10.0 };
                json!({
                    "bloque": b.rotulo,
                    "palabras": palabras,
                    "duracion_estimada": duracion_de(palabras),
                    "porcentaje_del_guion": porcentaje,
                })
            })
            .collect();
        json!({ "total_palabras": total, "duracion_total": duracion_de(total), "bloques": lista })
    }

    /// Posiciones (en caracteres) donde aparece `patron`, sin distinguir mayusculas.
    fn buscar_frase(&self, patron: &str) -> Vec<usize> {
        let minuscula = |c: char| c.to_lowercase().next().unwrap_or(c);
        let patron: Vec<char> = patron.chars().map(minuscula).collect();
        if patron.is_empty() || patron.len() > self.previo.len() {
            return Vec::new();
        }
        let texto: Vec<char> = self.previo.iter().copied().map(minuscula).collect();
        (0..=texto.len() - patron.len()).filter(|&i| texto[i..i + patron.len()] == patron[..]).collect()
    }

    /// Un pedazo de texto alrededor de `ini..fin`, en una sola linea.
    fn contexto(&self, ini: usize, fin: usize) -> String {
        let total = self.previo.len();
        let desde = ini.saturating_sub(40).min(total);
        let hasta = (fin + 40).min(total);
        self.previo[desde..hasta].iter().collect::<String>().replace('\n', " ")
    }

    /// Busca una frase en el guion y dice en que bloque esta cada vez que aparece.
    fn buscar_mcp(&self, params: &Value) -> Result<Value, String> {
        let patron = cadena(params, "texto").map(str::trim).filter(|t| !t.is_empty()).ok_or("Falta el parámetro 'texto'")?;
        let inicios = self.buscar_frase(patron);
        let largo = patron.chars().count();
        let resultados: Vec<Value> = inicios
            .iter()
            .take(50)
            .map(|&ini| json!({ "inicio": ini, "fin": ini + largo, "bloque": self.bloque_de(ini), "contexto": self.contexto(ini, ini + largo) }))
            .collect();
        Ok(json!({ "total": inicios.len(), "resultados": resultados }))
    }

    /// Todas las notas, en el orden en que aparecen en el guion.
    fn notas_mcp(&self) -> Value {
        let mut orden: Vec<usize> = (0..self.notas.len()).collect();
        orden.sort_by_key(|&i| self.notas[i].ini);
        let lista: Vec<Value> = orden.into_iter().map(|i| self.nota_mcp(i)).collect();
        json!({ "total": lista.len(), "notas": lista })
    }

    fn nota_mcp(&self, i: usize) -> Value {
        let n = &self.notas[i];
        let archivos: Vec<Value> = n.archivos.iter().map(|ruta| json!({ "ruta": ruta, "existe": Path::new(ruta).exists() })).collect();
        json!({
            "indice": i,
            "bloque": self.bloque_de(n.ini),
            "frase": self.frase_completa(n),
            "inicio": n.ini,
            "fin": n.fin,
            "comentario": n.texto,
            "links": n.links,
            "archivos": archivos,
            "imagenes": n.imagenes.len(),
            "problemas": problemas_de(n),
        })
    }

    /// El indice de nota que viene en los parametros, comprobando que exista.
    fn indice_nota(&self, params: &Value) -> Result<usize, String> {
        let i = params.get("indice").and_then(Value::as_u64).ok_or("Falta el parámetro 'indice' (el que muestra listar_notas)")? as usize;
        if i < self.notas.len() {
            Ok(i)
        } else {
            Err(format!("No existe la nota {i}: hay {} notas", self.notas.len()))
        }
    }

    /// Crea una nota sobre una frase del guion (se busca el texto exacto, sin importar mayusculas).
    fn crear_nota_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let frase = cadena(params, "frase").map(str::trim).filter(|t| !t.is_empty()).ok_or("Falta el parámetro 'frase'")?;
        let inicios = self.buscar_frase(frase);
        if inicios.is_empty() {
            return Err(format!("No encontré esa frase en el guion: {frase}"));
        }
        let ocurrencia = params.get("ocurrencia").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
        let ini = *inicios
            .get(ocurrencia - 1)
            .ok_or_else(|| format!("La frase aparece {} vez/veces: no existe la ocurrencia {ocurrencia}", inicios.len()))?;
        self.respaldar_mcp();
        let mut nota = Nota::nueva(ini, ini + frase.chars().count());
        nota.abierta = false;
        aplicar_datos(&mut nota, params);
        self.notas.push(nota);
        let indice = self.notas.len() - 1;
        self.mensaje = "La IA agregó una nota".to_string();
        Ok(json!({ "ocurrencias_de_la_frase": inicios.len(), "nota": self.nota_mcp(indice) }))
    }

    /// Cambia el comentario, los links o los archivos de una nota (solo lo que viene en la orden).
    fn editar_nota_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let i = self.indice_nota(params)?;
        self.respaldar_mcp();
        aplicar_datos(&mut self.notas[i], params);
        self.mensaje = "La IA editó una nota".to_string();
        Ok(json!({ "nota": self.nota_mcp(i) }))
    }

    /// Borra una nota. Los indices de las notas siguientes bajan en uno.
    fn borrar_nota_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let i = self.indice_nota(params)?;
        self.respaldar_mcp();
        self.notas.remove(i);
        // El panel recuerda notas por su indice: se sueltan para que no apunten a otra.
        self.nota_activa = None;
        self.nota_foco = None;
        self.agregando_link = None;
        self.mensaje = "La IA borró una nota".to_string();
        Ok(json!({ "borrada": i, "quedan": self.notas.len() }))
    }

    /// Guarda el estado actual para poder deshacerlo (en memoria y en la carpeta `respaldos`).
    fn respaldar_mcp(&mut self) {
        let json = self.a_json();
        let _ = escribir_respaldo(self.ruta.as_deref(), &json);
        self.historial_mcp.push(json);
        if self.historial_mcp.len() > MAX_HISTORIAL {
            self.historial_mcp.remove(0);
        }
    }

    /// El estilo que se le da al texto nuevo: el del caracter `desde` (sin la marca de nota). Si es
    /// el de una linea "Bloque N", se usa el normal para que el texto no salga azul y en negrita.
    fn estilo_para_texto(&self, desde: usize) -> Estilo {
        let mut e = self.estilos.get(desde).copied().unwrap_or_default();
        e.marca = false;
        let bloque = Estilo::bloque();
        if e.negrita == bloque.negrita && e.color == bloque.color {
            e = Estilo::default();
        }
        e
    }

    /// Cambia `ini..fin` (en caracteres) por `nuevo`, sin pasar por `sincronizar`: ajusta a la vez
    /// el texto, los estilos por caracter y las notas. Las notas que marcaban justo lo que se
    /// reemplaza pasan a marcar el texto nuevo (no quedan huerfanas).
    fn cambiar_texto(&mut self, ini: usize, fin: usize, nuevo: &str, muestra: usize) {
        let total = self.previo.len();
        let ini = ini.min(total);
        let fin = fin.min(total).max(ini);
        if self.estilos.len() != self.previo.len() {
            self.estilos.resize(self.previo.len(), self.actual);
        }
        let estilo = self.estilo_para_texto(muestra);
        let nuevos: Vec<char> = nuevo.chars().collect();
        let (quitados, puestos) = (fin - ini, nuevos.len());
        let iguales: Vec<usize> = (0..self.notas.len())
            .filter(|&i| quitados > 0 && puestos > 0 && self.notas[i].ini == ini && self.notas[i].fin == fin)
            .collect();
        let byte_ini = byte_de(&self.texto, ini);
        let byte_fin = byte_de(&self.texto, fin);
        self.texto.replace_range(byte_ini..byte_fin, nuevo);
        self.previo.splice(ini..fin, nuevos);
        self.estilos.splice(ini..fin, std::iter::repeat_n(estilo, puestos));
        crate::notas::ajustar(&mut self.notas, ini, quitados, puestos);
        for i in iguales {
            self.notas[i].ini = ini;
            self.notas[i].fin = ini + puestos;
        }
        let mover = |p: usize| if p <= ini { p } else if p >= fin { p - quitados + puestos } else { ini + puestos };
        self.sel = (mover(self.sel.0), mover(self.sel.1));
        self.cursor_pendiente = Some(self.sel);
    }

    /// Donde empieza (en caracteres) la ocurrencia `ocurrencia` de una frase del guion.
    fn inicio_de(&self, frase: &str, ocurrencia: usize) -> Result<usize, String> {
        let inicios = self.buscar_frase(frase);
        if inicios.is_empty() {
            return Err(format!("No encontré esa frase en el guion: {frase}"));
        }
        inicios
            .get(ocurrencia - 1)
            .copied()
            .ok_or_else(|| format!("La frase aparece {} vez/veces: no existe la ocurrencia {ocurrencia}", inicios.len()))
    }

    /// Donde estan (en caracteres) las lineas "Bloque N": `(inicio, fin)` de cada una. El
    /// reemplazo de texto no las toca, para que un cambio masivo no deje el guion sin bloques.
    fn encabezados_mcp(&self) -> Vec<(usize, usize)> {
        let mut rangos = Vec::new();
        let mut pos = 0;
        for linea in self.texto.split('\n') {
            let largo = linea.chars().count();
            if numero_de_bloque(linea).is_some() {
                rangos.push((pos, pos + largo));
            }
            pos += largo + 1;
        }
        rangos
    }

    /// Deja las lineas "Bloque N" numeradas 1, 2, 3... en el orden en que aparecen. Devuelve
    /// cuantos encabezados cambiaron de numero. Conserva el formato (azul y negrita) del
    /// encabezado y las notas siguen pegadas a su frase.
    fn renumerar_bloques(&mut self) -> usize {
        // (inicio, fin, numero actual) de cada encabezado, sin los espacios de los costados.
        let mut encabezados: Vec<(usize, usize, u32)> = Vec::new();
        let mut pos = 0;
        for linea in self.texto.split('\n') {
            let largo = linea.chars().count();
            if let Some(numero) = numero_de_bloque(linea) {
                let izquierda = linea.chars().take_while(|c| c.is_whitespace()).count();
                let util = linea.trim().chars().count();
                encabezados.push((pos + izquierda, pos + izquierda + util, numero));
            }
            pos += largo + 1;
        }
        // De atras hacia adelante: "Bloque 9" -> "Bloque 10" mueve lo que viene despues, no lo anterior.
        let mut cambiados = 0;
        for (k, &(ini, fin, numero)) in encabezados.iter().enumerate().rev() {
            let esperado = k as u32 + 1;
            if numero == esperado {
                continue;
            }
            let mut estilo = self.estilos.get(ini).copied().unwrap_or_else(Estilo::bloque);
            estilo.marca = false;
            let rotulo = format!("Bloque {esperado}");
            self.cambiar_texto(ini, fin, &rotulo, ini);
            // cambiar_texto le pondria el estilo normal a un encabezado: se le devuelve el suyo.
            let hasta = (ini + rotulo.chars().count()).min(self.estilos.len());
            for e in &mut self.estilos[ini..hasta] {
                *e = estilo;
            }
            cambiados += 1;
        }
        cambiados
    }

    /// Reemplaza una frase del guion por otra (la primera aparicion, la que se elija o todas).
    fn reemplazar_texto_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let buscar = cadena(params, "buscar").filter(|t| !t.trim().is_empty()).ok_or("Falta el parámetro 'buscar'")?;
        let reemplazo = cadena(params, "reemplazo").ok_or("Falta el parámetro 'reemplazo'")?;
        let largo = buscar.chars().count();
        let mut inicios = self.buscar_frase(buscar);
        if inicios.is_empty() {
            return Err(format!("No encontré esa frase en el guion: {buscar}"));
        }
        // Las lineas "Bloque N" no se tocan (salvo con incluir_encabezados=true): si no, un cambio
        // como "bloque" -> "parte" con todas=true dejaria el guion sin bloques.
        let mut en_encabezados = 0usize;
        if !params.get("incluir_encabezados").and_then(Value::as_bool).unwrap_or(false) {
            let encabezados = self.encabezados_mcp();
            let antes = inicios.len();
            inicios.retain(|&p| !encabezados.iter().any(|&(desde, hasta)| p < hasta && p + largo > desde));
            en_encabezados = antes - inicios.len();
            if inicios.is_empty() {
                return Err(format!(
                    "La frase solo aparece dentro de encabezados \"Bloque N\", que no se tocan: {buscar} (usa incluir_encabezados=true si de verdad quieres cambiarlos)"
                ));
            }
        }
        let elegidas: Vec<usize> = if params.get("todas").and_then(Value::as_bool).unwrap_or(false) {
            let mut lista: Vec<usize> = Vec::new();
            for &p in &inicios {
                if lista.last().is_none_or(|&ultima| p >= ultima + largo) {
                    lista.push(p);
                }
            }
            lista
        } else {
            let ocurrencia = params.get("ocurrencia").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
            let p = *inicios
                .get(ocurrencia - 1)
                .ok_or_else(|| format!("La frase aparece {} vez/veces: no existe la ocurrencia {ocurrencia}", inicios.len()))?;
            vec![p]
        };
        self.respaldar_mcp();
        // De atras hacia adelante, para que las posiciones que faltan no se muevan.
        for &p in elegidas.iter().rev() {
            self.cambiar_texto(p, p + largo, reemplazo, p);
        }
        self.mensaje = "La IA reemplazó texto del guion".to_string();
        Ok(json!({
            "reemplazos": elegidas.len(),
            "palabras": self.palabras(),
            "primer_cambio_en": self.bloque_de(elegidas[0]),
            "omitidos_en_encabezados": en_encabezados,
        }))
    }

    /// Inserta texto despues de una frase, antes de una frase o al final del guion.
    fn insertar_texto_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let texto = cadena(params, "texto").filter(|t| !t.is_empty()).ok_or("Falta el parámetro 'texto'")?;
        let ocurrencia = params.get("ocurrencia").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
        let pos = if let Some(frase) = cadena(params, "despues_de").filter(|f| !f.trim().is_empty()) {
            self.inicio_de(frase, ocurrencia)? + frase.chars().count()
        } else if let Some(frase) = cadena(params, "antes_de").filter(|f| !f.trim().is_empty()) {
            self.inicio_de(frase, ocurrencia)?
        } else {
            self.previo.len()
        };
        self.respaldar_mcp();
        self.cambiar_texto(pos, pos, texto, pos.saturating_sub(1));
        self.mensaje = "La IA insertó texto en el guion".to_string();
        Ok(json!({
            "inicio": pos,
            "fin": pos + texto.chars().count(),
            "bloque": self.bloque_de(pos),
            "palabras": self.palabras(),
        }))
    }

    /// Inserta un "Bloque N" nuevo (el siguiente numero), al final o despues de un bloque.
    fn insertar_bloque_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let texto = cadena(params, "texto").map(str::trim).filter(|t| !t.is_empty());
        let mut pos = match params.get("despues_de_bloque").and_then(Value::as_u64) {
            Some(n) => {
                let bloques = self.bloques_mcp();
                let i = bloques.iter().position(|b| u64::from(b.numero) == n).ok_or_else(|| format!("No existe el Bloque {n}"))?;
                bloques.get(i + 1).map_or(self.previo.len(), |b| b.ini)
            }
            None => self.previo.len(),
        };
        // Justo despues del ultimo texto del bloque, sin los saltos de linea que lo separan del siguiente.
        while pos > 0 && self.previo[pos - 1] == '\n' {
            pos -= 1;
        }
        self.respaldar_mcp();
        let numero = self.texto.split('\n').filter_map(numero_de_bloque).max().unwrap_or(0) + 1;
        let cursor = self.insertar_bloque_en(pos);
        if let Some(t) = texto {
            self.cambiar_texto(cursor, cursor, t, cursor.saturating_sub(1));
        }
        // Si se inserto en medio, los bloques se renumeran 1, 2, 3... (el nuevo tomo el siguiente
        // numero libre, que es unico: de ahi se saca su lugar antes de renumerar).
        let en_medio = params.get("despues_de_bloque").and_then(Value::as_u64).is_some();
        let (numero, renumerados) = if en_medio {
            let orden: Vec<u32> = self.texto.split('\n').filter_map(numero_de_bloque).collect();
            let lugar = orden.iter().position(|&n| n == numero).map_or(numero, |i| i as u32 + 1);
            (lugar, self.renumerar_bloques())
        } else {
            (numero, 0)
        };
        let aviso = if en_medio { "Los bloques se renumeraron 1, 2, 3... en orden" } else { "Se agregó al final con el siguiente número libre" };
        self.mensaje = format!("La IA insertó el Bloque {numero}");
        Ok(json!({
            "bloque": format!("Bloque {numero}"),
            "renumerados": renumerados,
            "aviso": aviso,
        }))
    }

    /// Pone, cambia o quita (con texto vacio) el titulo del guion.
    fn poner_titulo_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let titulo = cadena(params, "titulo").ok_or("Falta el parámetro 'titulo'")?.trim().to_string();
        self.respaldar_mcp();
        self.titulo = if titulo.is_empty() { None } else { Some(titulo) };
        self.mensaje = "La IA cambió el título".to_string();
        Ok(json!({ "titulo": self.titulo }))
    }

    /// Vuelve al estado que tenia el guion antes del ultimo cambio de la IA.
    fn deshacer_mcp(&mut self) -> Result<Value, String> {
        let json = self.historial_mcp.pop().ok_or("No hay cambios de la IA para deshacer")?;
        self.desde_json(&json)?;
        self.nota_activa = None;
        self.nota_foco = None;
        self.agregando_link = None;
        self.mensaje = "La IA deshizo el último cambio".to_string();
        Ok(json!({ "quedan_para_deshacer": self.historial_mcp.len(), "palabras": self.palabras(), "notas": self.notas.len() }))
    }

    /// Guarda el guion en su archivo, o en `ruta` (guardar como).
    fn guardar_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let ruta = match ruta_guion(params)? {
            Some(nueva) => {
                let es_la_actual = self.ruta.as_ref() == Some(&nueva);
                let sobrescribir = params.get("sobrescribir").and_then(Value::as_bool).unwrap_or(false);
                if nueva.exists() && !es_la_actual && !sobrescribir {
                    return Err(format!("Ya existe {}: pasa sobrescribir=true si quieres reemplazarlo", nueva.display()));
                }
                nueva
            }
            None => self.ruta.clone().ok_or("El guion todavía no tiene archivo: indica 'ruta' (termina en .guion)")?,
        };
        let json = self.a_json();
        std::fs::write(&ruta, &json).map_err(|e| format!("No se pudo guardar: {e}"))?;
        self.json_guardado = json;
        self.recordar_reciente(&ruta);
        self.ruta = Some(ruta.clone());
        self.mensaje = format!("La IA guardó: {}", self.nombre_archivo());
        Ok(json!({ "guardado": ruta.to_string_lossy(), "archivo": self.nombre_archivo() }))
    }

    /// Abre un guion (.guion). Si hay cambios sin guardar hace falta `descartar_cambios=true`.
    fn abrir_mcp(&mut self, params: &Value) -> Result<Value, String> {
        let ruta = ruta_guion(params)?.ok_or("Falta el parámetro 'ruta' (termina en .guion)")?;
        let descartar = params.get("descartar_cambios").and_then(Value::as_bool).unwrap_or(false);
        if self.hay_cambios() && !descartar {
            return Err("Hay cambios sin guardar: usa 'guardar' primero o llama con descartar_cambios=true (queda un respaldo)".to_string());
        }
        let contenido = std::fs::read_to_string(&ruta).map_err(|e| format!("No se pudo leer {}: {e}", ruta.display()))?;
        if self.hay_cambios() {
            self.respaldar_mcp();
        }
        self.desde_json(&contenido)?;
        self.json_guardado = self.a_json();
        self.ruta = Some(ruta);
        // Lo que se podia deshacer era del guion anterior.
        self.historial_mcp.clear();
        self.nota_activa = None;
        self.nota_foco = None;
        self.agregando_link = None;
        self.mensaje = format!("La IA abrió: {}", self.nombre_archivo());
        if let Some(r) = self.ruta.clone() {
            self.recordar_reciente(&r);
        }
        Ok(json!({ "archivo": self.nombre_archivo(), "titulo": self.titulo, "palabras": self.palabras(), "notas": self.notas.len() }))
    }

    /// El formato del texto: los tramos con negrita, color, resaltado, fuente o tamano distintos
    /// del normal (o todos con `incluir_sin_formato`). Con `bloque`, solo los de ese bloque.
    fn formato_mcp(&self, params: &Value) -> Result<Value, String> {
        let total = self.previo.len();
        let (desde, hasta) = match params.get("bloque").and_then(Value::as_u64) {
            Some(n) => {
                let bloques = self.bloques_mcp();
                let i = bloques.iter().position(|b| u64::from(b.numero) == n).ok_or_else(|| format!("No existe el Bloque {n}"))?;
                (bloques[i].ini, bloques.get(i + 1).map_or(total, |b| b.ini))
            }
            None => (0, total),
        };
        let (desde, hasta) = (desde.min(total), hasta.min(total));
        let incluir_todo = params.get("incluir_sin_formato").and_then(Value::as_bool).unwrap_or(false);
        let (normal, de_bloque) = (Estilo::default(), Estilo::bloque());
        let estilo_en = |i: usize| self.estilos.get(i).copied().unwrap_or(normal);
        let mut tramos: Vec<Value> = Vec::new();
        let mut i = desde;
        while i < hasta {
            let e = estilo_en(i);
            let mut j = i + 1;
            while j < hasta && estilo_en(j) == e {
                j += 1;
            }
            if incluir_todo || (e != normal && e != de_bloque) {
                let texto: String = self.previo[i..j].iter().collect();
                let resaltado = if e.fondo == Color32::TRANSPARENT { Value::Null } else { describir_color(e.fondo, &COLORES_RESALTADO) };
                tramos.push(json!({
                    "inicio": i,
                    "fin": j,
                    "bloque": self.bloque_de(i),
                    "texto": recortar(&texto, 120),
                    "fuente": e.fuente.nombre(),
                    "tam": e.tam,
                    "negrita": e.negrita,
                    "color": describir_color(e.color, &COLORES_LETRA),
                    "resaltado": resaltado,
                }));
            }
            i = j;
        }
        let total_tramos = tramos.len();
        tramos.truncate(200);
        Ok(json!({ "total_tramos": total_tramos, "tramos": tramos }))
    }

    /// Una imagen pegada en una nota, como PNG en base64 (reducida si es mas grande que `max_lado`).
    fn imagen_nota_mcp(&self, params: &Value) -> Result<Value, String> {
        use base64::Engine as _;
        let i = self.indice_nota(params)?;
        let k = params.get("imagen").and_then(Value::as_u64).unwrap_or(0) as usize;
        let nota = &self.notas[i];
        let imagen = nota
            .imagenes
            .get(k)
            .ok_or_else(|| format!("La nota {i} tiene {} imagen(es): no existe la imagen {k}", nota.imagenes.len()))?;
        let max_lado = params.get("max_lado").and_then(Value::as_u64).unwrap_or(1024).clamp(64, 1280) as u32;
        let original = image::load_from_memory(&imagen.png).map_err(|e| format!("No se pudo leer la imagen: {e}"))?;
        let (ancho_original, alto_original) = (original.width(), original.height());
        let (png, ancho, alto) = if ancho_original.max(alto_original) > max_lado {
            let chica = original.thumbnail(max_lado, max_lado);
            let mut salida = Vec::new();
            chica
                .write_to(&mut std::io::Cursor::new(&mut salida), image::ImageFormat::Png)
                .map_err(|e| format!("No se pudo preparar la imagen: {e}"))?;
            (salida, chica.width(), chica.height())
        } else {
            (imagen.png.clone(), ancho_original, alto_original)
        };
        Ok(json!({
            "nota": i,
            "imagen": k,
            "ancho": ancho,
            "alto": alto,
            "ancho_original": ancho_original,
            "alto_original": alto_original,
            "png_base64": base64::engine::general_purpose::STANDARD.encode(png),
        }))
    }

    /// Lee la configuracion guardada (puerto y si el servidor estaba encendido) y lo enciende solo.
    pub fn cargar_config(&mut self, ctx: &egui::Context) {
        let Some(ruta) = ruta_config() else { return };
        let Ok(contenido) = std::fs::read_to_string(ruta) else { return };
        let Ok(config) = serde_json::from_str::<Value>(&contenido) else { return };
        if let Some(puerto) = config.get("mcp_puerto").and_then(Value::as_str) {
            self.mcp_puerto = puerto.to_string();
        }
        if config.get("mcp_activo").and_then(Value::as_bool).unwrap_or(false) {
            self.activar_mcp(ctx);
        }
    }

    /// Guarda el puerto y si el servidor esta encendido, para recordarlo la proxima vez.
    fn guardar_config(&self) {
        let Some(ruta) = ruta_config() else { return };
        if let Some(carpeta) = ruta.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let config = json!({ "mcp_activo": self.mcp.is_some(), "mcp_puerto": self.mcp_puerto.trim() });
        let _ = std::fs::write(ruta, config.to_string());
    }

    /// El texto de la frase que marca la nota (vacio si la frase se borro).
    fn frase_completa(&self, n: &Nota) -> String {
        let total = self.previo.len();
        let (ini, fin) = (n.ini.min(total), n.fin.min(total));
        if ini >= fin {
            return String::new();
        }
        self.previo[ini..fin].iter().collect::<String>().trim().to_string()
    }

    /// El ultimo encabezado "Bloque N" que hay antes de la posicion `pos` (en caracteres).
    fn bloque_de(&self, pos: usize) -> Option<String> {
        let mut inicio_linea = 0;
        let mut actual = None;
        for linea in self.texto.split('\n') {
            if inicio_linea > pos {
                break;
            }
            if numero_de_bloque(linea).is_some() {
                actual = Some(linea.trim().to_string());
            }
            inicio_linea += linea.chars().count() + 1;
        }
        actual
    }

    /// Pestana "IA": interruptor del servidor MCP.
    pub fn cinta_ia(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut cambio: Option<bool> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            grupo(ui, "Servidor MCP", |ui| {
                let mut activo = self.mcp.is_some();
                if ui.checkbox(&mut activo, "Activar").changed() {
                    cambio = Some(activo);
                }
                ui.label("Puerto");
                ui.add_enabled(self.mcp.is_none(), egui::TextEdit::singleline(&mut self.mcp_puerto).desired_width(46.0));
            });
            grupo(ui, "Estado", |ui| {
                let p = paleta();
                match &self.mcp {
                    Some(s) => ui.label(RichText::new(format!("Activo · 127.0.0.1:{}", s.puerto)).color(p.app)),
                    None => ui.label(RichText::new("Apagado").color(p.rotulo)),
                };
            });
            grupo(ui, "Cómo conectar", |ui| {
                let ayuda = "En tu IA registra el comando guioncraft-mcp con la variable GUIONCRAFT_MCP_PORT igual al puerto";
                ui.label(RichText::new(ayuda).color(paleta().rotulo));
            });
        });
        match cambio {
            Some(true) => {
                self.activar_mcp(&ctx);
                self.guardar_config();
            }
            Some(false) => {
                self.mcp = None;
                self.guardar_config();
                self.mensaje = "Servidor MCP apagado".to_string();
            }
            None => {}
        }
    }

    fn activar_mcp(&mut self, ctx: &egui::Context) {
        let Ok(puerto) = self.mcp_puerto.trim().parse::<u16>() else {
            self.mensaje = "El puerto debe ser un número entre 1 y 65535".to_string();
            return;
        };
        match Servidor::iniciar(puerto, ctx.clone(), self.compartido.clone()) {
            Ok(servidor) => {
                self.mcp = Some(servidor);
                self.mensaje = format!("Servidor MCP activo en el puerto {puerto}");
            }
            Err(e) => self.mensaje = e,
        }
    }
}

/// La posicion en bytes del caracter numero `pos` (o el final del texto).
fn byte_de(texto: &str, pos: usize) -> usize {
    texto.char_indices().nth(pos).map_or(texto.len(), |(byte, _)| byte)
}

/// El texto recortado a `max` caracteres (con "…" si era mas largo).
fn recortar(texto: &str, max: usize) -> String {
    if texto.chars().count() > max {
        format!("{}…", texto.chars().take(max).collect::<String>())
    } else {
        texto.to_string()
    }
}

/// Un color como `{ hex, nombre }`; el nombre sale de la paleta de la cinta (`null` si es otro color).
fn describir_color(color: Color32, paleta: &[(Color32, &str)]) -> Value {
    let nombre = paleta.iter().find(|(c, _)| *c == color).map(|(_, nombre)| *nombre);
    json!({ "hex": format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b()), "nombre": nombre })
}

/// La ruta de un guion que viene en los parametros (`None` si no viene). Tiene que ser .guion;
/// si no trae extension se la pone.
fn ruta_guion(params: &Value) -> Result<Option<PathBuf>, String> {
    let Some(texto) = cadena(params, "ruta").map(str::trim).filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let mut ruta = PathBuf::from(texto);
    match ruta.extension().and_then(|e| e.to_str()) {
        None => {
            ruta.set_extension("guion");
        }
        Some(e) if e.eq_ignore_ascii_case("guion") => {}
        Some(_) => return Err("La ruta tiene que terminar en .guion".to_string()),
    }
    Ok(Some(ruta))
}

/// Donde se guarda la configuracion del servidor MCP (puerto y si esta encendido).
fn ruta_config() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("GuionCraft").join("config.json"))
}

/// Escribe una copia del guion en la carpeta `respaldos` (junto al archivo, o en la carpeta
/// temporal si todavia no se guardo) y deja solo las ultimas `MAX_RESPALDOS`.
fn escribir_respaldo(ruta: Option<&Path>, json: &str) -> std::io::Result<()> {
    let (carpeta, nombre) = match ruta {
        Some(r) => (
            r.parent().unwrap_or_else(|| Path::new(".")).join("respaldos"),
            r.file_stem().map_or_else(|| "guion".to_string(), |n| n.to_string_lossy().into_owned()),
        ),
        None => (std::env::temp_dir().join("guioncraft-respaldos"), "sin-guardar".to_string()),
    };
    std::fs::create_dir_all(&carpeta)?;
    let marca = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    std::fs::write(carpeta.join(format!("{nombre}-{marca}.guion")), json)?;
    let prefijo = format!("{nombre}-");
    let mut archivos: Vec<PathBuf> = std::fs::read_dir(&carpeta)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefijo)))
        .collect();
    archivos.sort();
    while archivos.len() > MAX_RESPALDOS {
        let _ = std::fs::remove_file(archivos.remove(0));
    }
    Ok(())
}

/// Lo que le pasa a una nota y conviene revisar (vacia, huerfana, archivos que ya no existen).
fn problemas_de(n: &Nota) -> Vec<String> {
    let mut problemas = Vec::new();
    if n.ini >= n.fin {
        problemas.push("huérfana: la frase que marcaba se borró".to_string());
    }
    if n.texto.trim().is_empty() && n.links.is_empty() && n.archivos.is_empty() && n.imagenes.is_empty() {
        problemas.push("nota vacía".to_string());
    }
    for ruta in n.archivos.iter().filter(|ruta| !Path::new(ruta).exists()) {
        problemas.push(format!("el archivo no existe: {ruta}"));
    }
    problemas
}
