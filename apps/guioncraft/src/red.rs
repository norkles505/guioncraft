//! Envio del guion al celular.
//!
//! GuionCraft se conecta (por WebSocket) al agente de Teclado Movil que corre en la misma PC,
//! el mismo al que se conecta prompter-rec. Le manda el guion con el mensaje `guion_set` y el
//! agente lo reenvia a los celulares. Todo pasa en un hilo aparte para que la ventana nunca se
//! trabe esperando a la red; la ventana solo manda ordenes y lee el estado.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

type Socket = WebSocket<TcpStream>;

/// Como va la conexion con el agente.
#[derive(Clone, Default, PartialEq)]
pub enum Estado {
    #[default]
    Desconectado,
    Conectando,
    Conectado,
    Error(String),
}

/// Lo que la ventana muestra: el estado y a cuantos celulares llego el ultimo guion.
#[derive(Clone, Default)]
pub struct Info {
    pub estado: Estado,
    pub celulares: Option<u64>,
}

enum Orden {
    Conectar { ip: String, puerto: String, pin: String },
    Enviar(String),
    Desconectar,
}

pub struct Red {
    tx: Sender<Orden>,
    info: Arc<Mutex<Info>>,
}

impl Red {
    /// Crea el hilo de red. `ctx` sirve para pedirle a la ventana que se redibuje cuando cambia el estado.
    pub fn nueva(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let info = Arc::new(Mutex::new(Info::default()));
        let info_hilo = Arc::clone(&info);
        std::thread::spawn(move || hilo(rx, info_hilo, ctx));
        Self { tx, info }
    }

    pub fn info(&self) -> Info {
        self.info.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn conectar(&self, ip: String, puerto: String, pin: String) {
        let _ = self.tx.send(Orden::Conectar { ip, puerto, pin });
    }

    pub fn enviar(&self, json: String) {
        let _ = self.tx.send(Orden::Enviar(json));
    }

    pub fn desconectar(&self) {
        let _ = self.tx.send(Orden::Desconectar);
    }
}

fn hilo(rx: Receiver<Orden>, info: Arc<Mutex<Info>>, ctx: egui::Context) {
    let poner = |estado: Estado, celulares: Option<u64>| {
        {
            let mut g = info.lock().unwrap_or_else(|e| e.into_inner());
            g.estado = estado;
            g.celulares = celulares;
        }
        ctx.request_repaint();
    };

    let mut socket: Option<Socket> = None;
    // Los ultimos datos de conexion, para reconectar solo si se corta.
    let mut datos: Option<(String, String, String)> = None;

    for orden in rx {
        match orden {
            Orden::Conectar { ip, puerto, pin } => {
                poner(Estado::Conectando, None);
                datos = Some((ip.clone(), puerto.clone(), pin.clone()));
                match abrir(&ip, &puerto, &pin) {
                    Ok(s) => {
                        socket = Some(s);
                        poner(Estado::Conectado, None);
                    }
                    Err(e) => {
                        socket = None;
                        poner(Estado::Error(e), None);
                    }
                }
            }
            Orden::Desconectar => {
                if let Some(mut s) = socket.take() {
                    let _ = s.close(None);
                    let _ = s.flush();
                }
                datos = None;
                poner(Estado::Desconectado, None);
            }
            Orden::Enviar(json) => {
                if socket.is_none() {
                    // Se corto la conexion: un intento de reconectar con los mismos datos.
                    let Some((ip, puerto, pin)) = datos.clone() else { continue };
                    match abrir(&ip, &puerto, &pin) {
                        Ok(s) => socket = Some(s),
                        Err(e) => {
                            poner(Estado::Error(e), None);
                            continue;
                        }
                    }
                }
                if let Some(s) = socket.as_mut() {
                    match enviar(s, &json) {
                        Ok(celulares) => poner(Estado::Conectado, celulares),
                        Err(e) => {
                            socket = None;
                            poner(Estado::Error(e), None);
                        }
                    }
                }
            }
        }
    }
}

/// Abre la conexion y se autentica con el PIN que muestra el agente.
fn abrir(ip: &str, puerto: &str, pin: &str) -> Result<Socket, String> {
    let direccion = format!("{}:{}", ip.trim(), puerto.trim());
    let invalida = || "IP o puerto invalido".to_string();
    let destino = direccion.to_socket_addrs().map_err(|_| invalida())?.next().ok_or_else(invalida)?;

    let tcp = TcpStream::connect_timeout(&destino, Duration::from_secs(4))
        .map_err(|e| format!("No se pudo conectar al agente (¿esta abierto?): {e}"))?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(4)));

    let (mut socket, _) = tungstenite::client::client(format!("ws://{direccion}/"), tcp)
        .map_err(|e| format!("Fallo el saludo con el agente: {e}"))?;

    // "client" hace que el agente no cierre la ventana del QR del celular.
    let auth = json!({ "type": "auth", "pin": pin.trim(), "client": "guioncraft" });
    socket.send(Message::text(auth.to_string())).map_err(|e| format!("No se pudo enviar el PIN: {e}"))?;

    loop {
        match socket.read() {
            Ok(Message::Text(t)) => {
                let v: Value = serde_json::from_str(t.as_str()).unwrap_or(Value::Null);
                match v["type"].as_str() {
                    Some("auth_ok") => break,
                    Some("auth_fail") => return Err("PIN incorrecto".into()),
                    _ => {}
                }
            }
            Ok(Message::Close(_)) => return Err("El agente cerro la conexion".into()),
            Ok(_) => {}
            Err(e) => return Err(format!("El agente no respondio: {e}")),
        }
    }

    // Despues del saludo, la espera de la respuesta al guion es mas corta.
    let _ = socket.get_ref().set_read_timeout(Some(Duration::from_secs(2)));
    Ok(socket)
}

/// Manda el guion y espera la confirmacion del agente (a cuantos celulares llego).
/// Un agente viejo, sin la funcion del guion, no responde: en ese caso devuelve `None`.
fn enviar(socket: &mut Socket, guion: &str) -> Result<Option<u64>, String> {
    let mensaje = json!({ "type": "guion_set", "guion": guion });
    socket.send(Message::text(mensaje.to_string())).map_err(|e| format!("Se perdio la conexion: {e}"))?;

    loop {
        match socket.read() {
            Ok(Message::Text(t)) => {
                let v: Value = serde_json::from_str(t.as_str()).unwrap_or(Value::Null);
                if v["type"].as_str() == Some("guion_ok") {
                    return Ok(v["celulares"].as_u64());
                }
            }
            Ok(Message::Close(_)) => return Err("El agente cerro la conexion".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) =>
            {
                return Ok(None);
            }
            Err(e) => return Err(format!("Se perdio la conexion: {e}")),
        }
    }
}
