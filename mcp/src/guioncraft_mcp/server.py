"""Servidor MCP de GuionCraft.

Habla MCP (por STDIO) con la IA (Claude, ChatGPT...) y le pasa cada pedido a GuionCraft por un
puerto local, como un JSON: {"type": "listar_notas", "params": {}}. GuionCraft contesta
{"status": "success", "result": ...} o {"status": "error", "message": ...}.

Para que funcione, GuionCraft tiene que estar abierto con la pestaña "IA" > "Activar" encendido,
y el puerto debe coincidir con la variable GUIONCRAFT_MCP_PORT (por defecto 9878).
"""

import base64
import json
import os
import socket
from pathlib import Path
from typing import Any

from mcp.server.fastmcp import FastMCP, Image

HOST = "127.0.0.1"
PUERTO = int(os.environ.get("GUIONCRAFT_MCP_PORT", "9878"))
ESPERA = 35.0  # segundos; GuionCraft contesta como maximo a los 30

INSTRUCCIONES = (
    "Servidor de GuionCraft: lee y edita el guion abierto y sus notas. "
    "ANTES de crear o editar notas de producción (imágenes, clips, links, correcciones de datos) "
    "llama a la herramienta guia_notas y sigue esa guía: formato de cada nota, verificación de "
    "enlaces y reglas de rigor. No borres notas, no cambies el texto del guion ni guardes sin que "
    "el usuario lo pida. Si una llamada que crea algo da timeout, no la repitas sin antes "
    "comprobar con listar_notas o get_guion_info si ya se ejecutó. "
    "Si el usuario pide pulir, revisar o reformular un bloque o fragmento para narrarlo, llama "
    "ANTES a guia_pulido y sigue esa guía; no cambies el texto del guion salvo que pida aplicar "
    "los cambios. Antes de afirmar, escribir o corregir datos (cifras, fechas, causas, citas, "
    "datos técnicos) llama a guia_datos y sigue esa guía: busca la fuente, no uses la memoria, y "
    "di claramente qué no pudiste verificar. "
    "Si el usuario pide escribir, redactar o crear desde cero un bloque, intro, transición o "
    "remate nuevo, llama ANTES a guia_estilo, lee los bloques vecinos y sigue esa guía; muestra "
    "el borrador en el chat y no lo insertes en el guion salvo que el usuario lo pida. "
    "Si el usuario pide investigar un tema nuevo o armar la base de un video antes de escribir, "
    "llama ANTES a guia_investigacion y sigue esa guía: entrega un dossier con fuentes y no "
    "escribas el guion hasta que el usuario lo pida. "
    "Si el usuario da una premisa y una duración para un video nuevo (o solo la premisa: pregunta "
    "la duración una vez), sigue este orden: 1) investiga con guia_investigacion y guia_datos y "
    "entrega el dossier; 2) espera a que el usuario lo apruebe; 3) llama a guia_estilo y escribe "
    "los bloques con la voz del autor, calculando el largo con unas 180 palabras por minuto de "
    "duración pedida y bloques de unas 100 a 200 palabras; 4) muestra los bloques en el chat y no "
    "los insertes en el guion salvo que el usuario lo pida."
)

mcp = FastMCP("guioncraft", instructions=INSTRUCCIONES)


def _pedir(tipo: str, params: dict[str, Any] | None = None) -> Any:
    """Manda una orden a GuionCraft y devuelve su resultado (o lanza un error legible)."""
    orden = json.dumps({"type": tipo, "params": params or {}}).encode("utf-8")
    respuesta = None
    try:
        with socket.create_connection((HOST, PUERTO), timeout=ESPERA) as conexion:
            conexion.sendall(orden)
            datos = b""
            while respuesta is None:
                trozo = conexion.recv(65536)
                if not trozo:
                    break
                datos += trozo
                try:
                    respuesta = json.loads(datos.decode("utf-8"))
                except (json.JSONDecodeError, UnicodeDecodeError):
                    continue  # todavia falta un pedazo de la respuesta
    except OSError as e:  # incluye conexion rechazada y tiempo agotado
        raise RuntimeError(
            f"No pude conectar con GuionCraft en {HOST}:{PUERTO} ({e}). "
            "Abre GuionCraft, ve a la pestaña IA y activa el servidor MCP con ese mismo puerto."
        ) from e

    if respuesta is None:
        raise RuntimeError("GuionCraft cerró la conexión sin dar una respuesta completa.")
    if respuesta.get("status") != "success":
        raise RuntimeError(respuesta.get("message", "Error desconocido de GuionCraft"))
    return respuesta.get("result")


@mcp.tool()
def ping() -> Any:
    """Comprueba que GuionCraft está abierto y con el servidor MCP encendido."""
    return _pedir("ping")


@mcp.tool()
def get_guion_info() -> Any:
    """Resumen del guion abierto: archivo, título, palabras, duración estimada,
    cantidad de notas y si hay cambios sin guardar."""
    return _pedir("get_guion_info")


@mcp.tool()
def get_guion_texto() -> Any:
    """El título y el texto completo del guion abierto, en vivo (aunque no esté guardado).
    El texto incluye las líneas "Bloque N" que separan las partes."""
    return _pedir("get_guion_texto")


@mcp.tool()
def listar_notas() -> Any:
    """Todas las notas del guion, en el orden en que aparecen. De cada una: bloque, frase,
    comentario, links, archivos (y si existen), cantidad de imágenes y problemas detectados
    (nota vacía, frase borrada, archivo que ya no existe)."""
    return _pedir("listar_notas")


@mcp.tool()
def get_bloque(numero: int) -> Any:
    """El texto de un solo bloque ("Bloque N"), con sus palabras, su duración estimada y las
    notas que tiene. Más liviano que pedir el guion entero."""
    return _pedir("get_bloque", {"numero": numero})


@mcp.tool()
def estadisticas_bloques() -> Any:
    """Palabras, duración y porcentaje del guion de cada bloque. Sirve para ver qué bloques
    son demasiado largos o cortos."""
    return _pedir("estadisticas_bloques")


@mcp.tool()
def buscar(texto: str) -> Any:
    """Busca una frase en el guion (sin distinguir mayúsculas) y dice en qué bloque aparece
    cada vez, con un poco de texto alrededor."""
    return _pedir("buscar", {"texto": texto})


@mcp.tool()
def crear_nota(
    frase: str,
    comentario: str | None = None,
    links: list[str] | None = None,
    archivos: list[str] | None = None,
    ocurrencia: int = 1,
) -> Any:
    """Crea una nota sobre una frase del guion. Para notas de PRODUCCIÓN (material para el video, links, correcciones de datos) llama ANTES a guia_notas (y a guia_datos si hay cifras o fechas) y sigue esas guías. 'frase' debe estar escrita igual que en el
    guion (no importan las mayúsculas). Si aparece varias veces, 'ocurrencia' elige cuál
    (1 = la primera). 'comentario', 'links' (URLs) y 'archivos' (rutas de la PC) son opcionales."""
    params: dict[str, Any] = {"frase": frase, "ocurrencia": ocurrencia}
    if comentario is not None:
        params["comentario"] = comentario
    if links is not None:
        params["links"] = links
    if archivos is not None:
        params["archivos"] = archivos
    return _pedir("crear_nota", params)


@mcp.tool()
def editar_nota(
    indice: int,
    comentario: str | None = None,
    links: list[str] | None = None,
    archivos: list[str] | None = None,
) -> Any:
    """Cambia una nota existente (para notas de producción, sigue antes la guía de guia_notas). El comentario se REEMPLAZA completo: envía el comentario entero. 'indice' es el que muestra listar_notas. Solo se cambia lo
    que se envía; 'links' y 'archivos' REEMPLAZAN a los que tenía la nota."""
    params: dict[str, Any] = {"indice": indice}
    if comentario is not None:
        params["comentario"] = comentario
    if links is not None:
        params["links"] = links
    if archivos is not None:
        params["archivos"] = archivos
    return _pedir("editar_nota", params)


@mcp.tool()
def borrar_nota(indice: int) -> Any:
    """Borra una nota ('indice' es el que muestra listar_notas). Los índices de las notas
    siguientes bajan en uno, así que hay que volver a llamar a listar_notas antes de seguir."""
    return _pedir("borrar_nota", {"indice": indice})


@mcp.tool()
def get_formato(bloque: int | None = None, incluir_sin_formato: bool = False) -> Any:
    """El formato del texto: los tramos con negrita, color de letra, resaltado, fuente o tamaño
    distintos del normal (inicio y fin en caracteres, texto, fuente, tam, negrita, color y
    resaltado con su nombre). Con 'bloque' solo devuelve los de ese bloque. Con
    'incluir_sin_formato' también devuelve los tramos normales."""
    params: dict[str, Any] = {"incluir_sin_formato": incluir_sin_formato}
    if bloque is not None:
        params["bloque"] = bloque
    return _pedir("get_formato", params)


@mcp.tool()
def get_imagen_nota(indice: int, imagen: int = 0, max_lado: int = 1024) -> Image:
    """Devuelve una imagen pegada en una nota para poder verla. 'indice' es el de la nota
    (listar_notas dice cuántas imágenes tiene) e 'imagen' cuál de ellas (0 = la primera).
    Si es más grande que 'max_lado' píxeles se reduce."""
    datos = _pedir("get_imagen_nota", {"indice": indice, "imagen": imagen, "max_lado": max_lado})
    return Image(data=base64.b64decode(datos["png_base64"]), format="png")


@mcp.tool()
def reemplazar_texto(
    buscar: str, reemplazo: str, ocurrencia: int = 1, todas: bool = False, incluir_encabezados: bool = False
) -> Any:
    """Reemplaza una frase del guion por otra, SOLO si el usuario pidió aplicar el cambio (para pulir texto sigue guia_pulido). Las líneas "Bloque N" están protegidas: no se tocan aunque la frase coincida (el resultado dice cuántas se omitieron en 'omitidos_en_encabezados'). Solo con incluir_encabezados=True se pueden cambiar. (no importan las mayúsculas al buscar). Cambia
    la 'ocurrencia' indicada (1 = la primera) o todas con todas=True. Las notas siguen pegadas
    a su frase, y el formato del primer carácter se aplica al texto nuevo. Antes de cambiar
    se guarda un respaldo: se puede volver atrás con deshacer_cambio."""
    return _pedir(
        "reemplazar_texto",
        {
            "buscar": buscar,
            "reemplazo": reemplazo,
            "ocurrencia": ocurrencia,
            "todas": todas,
            "incluir_encabezados": incluir_encabezados,
        },
    )


@mcp.tool()
def insertar_texto(
    texto: str,
    despues_de: str | None = None,
    antes_de: str | None = None,
    ocurrencia: int = 1,
) -> Any:
    """Inserta texto en el guion: justo después de la frase 'despues_de', justo antes de
    'antes_de', o al final del guion si no se indica ninguna. 'ocurrencia' elige cuál aparición
    de esa frase (1 = la primera). Incluye en 'texto' los espacios o saltos de línea ("\\n")
    que necesites. Se guarda un respaldo antes (deshacer_cambio)."""
    params: dict[str, Any] = {"texto": texto, "ocurrencia": ocurrencia}
    if despues_de is not None:
        params["despues_de"] = despues_de
    if antes_de is not None:
        params["antes_de"] = antes_de
    return _pedir("insertar_texto", params)


@mcp.tool()
def insertar_bloque(texto: str | None = None, despues_de_bloque: int | None = None) -> Any:
    """Inserta un bloque nuevo ("Bloque N", con el siguiente número libre), al final del guion
    o justo después del bloque 'despues_de_bloque'. 'texto' es el contenido del bloque
    (opcional). Si lo insertas en medio, todos los bloques se renumeran 1, 2, 3... en orden
    (el resultado dice cuántos cambiaron de número y cuál es el nuevo). Se guarda un
    respaldo antes (deshacer_cambio)."""
    params: dict[str, Any] = {}
    if texto is not None:
        params["texto"] = texto
    if despues_de_bloque is not None:
        params["despues_de_bloque"] = despues_de_bloque
    return _pedir("insertar_bloque", params)


@mcp.tool()
def poner_titulo(titulo: str) -> Any:
    """Pone o cambia el título del guion. Con texto vacío lo quita. Se guarda un respaldo antes."""
    return _pedir("poner_titulo", {"titulo": titulo})


@mcp.tool()
def deshacer_cambio() -> Any:
    """Deshace el último cambio hecho por la IA (texto, bloques, título o notas). Se pueden
    deshacer hasta 10 cambios seguidos. get_guion_info dice cuántos quedan."""
    return _pedir("deshacer_cambio")


@mcp.tool()
def guardar(ruta: str | None = None, sobrescribir: bool = False) -> Any:
    """Guarda el guion. Sin 'ruta' lo guarda en su archivo actual; con 'ruta' (termina en
    .guion) lo guarda ahí (guardar como). Si esa ruta ya existe y es otro archivo, hace falta
    sobrescribir=True."""
    params: dict[str, Any] = {"sobrescribir": sobrescribir}
    if ruta is not None:
        params["ruta"] = ruta
    return _pedir("guardar", params)


@mcp.tool()
def abrir(ruta: str, descartar_cambios: bool = False) -> Any:
    """Abre un guion (archivo .guion) en GuionCraft. Si el guion actual tiene cambios sin
    guardar, falla a menos que uses descartar_cambios=True (en ese caso queda un respaldo)."""
    return _pedir("abrir", {"ruta": ruta, "descartar_cambios": descartar_cambios})


GUIA_RESUMEN = """\
(No encontré GUIA_NOTAS_PRODUCCION.md; este es un resumen de respaldo.)

Notas de producción en GuionCraft:
1. Lee el guion (get_guion_texto) y las notas (listar_notas) antes de crear nada. No borres ni
   reemplaces notas existentes salvo que el usuario lo pida.
2. Una nota por bloque, anclada a una frase LITERAL del guion (parámetro 'frase').
3. Formato: [frase] / indicación de edición (qué aparece, cuándo, ritmo) / "Material para el
   video" con opciones numeradas / "Corrección de dato" / "Mejora narrativa" / "Remate opcional".
   Omite las secciones que no apliquen.
4. Verifica datos y enlaces. No inventes URLs, títulos ni minutos de video. Si no lo verificaste,
   da el título exacto y dónde buscarlo. Pon las URLs en 'links' y etiquetas humanas en el texto.
5. Distingue foto real, ilustración, recreación y gráfico propio. Los videos de terceros son
   referencia: revisar licencia y permisos antes de usarlos.
6. No conviertas una falla de varias causas en culpa de una persona. Humor opcional, nunca sobre
   una tragedia real.
7. No cambies el texto del guion ni guardes sin que el usuario lo pida.
"""


@mcp.tool()
def guia_notas() -> str:
    """La guía para crear notas de producción (material para el video, imágenes, clips, links y
    correcciones de datos). Léela SIEMPRE antes de crear o editar notas de producción y síguela:
    define el formato de cada nota, cómo verificar enlaces y las reglas de rigor editorial."""
    candidatas: list[Path] = []
    if os.environ.get("GUIONCRAFT_GUIA"):
        candidatas.append(Path(os.environ["GUIONCRAFT_GUIA"]))
    try:
        # mcp/src/guioncraft_mcp/server.py -> la carpeta del proyecto está tres niveles más arriba.
        candidatas.append(Path(__file__).resolve().parents[3] / "GUIA_NOTAS_PRODUCCION.md")
    except IndexError:
        pass
    for candidata in candidatas:
        try:
            return candidata.read_text(encoding="utf-8")
        except OSError:
            continue
    return GUIA_RESUMEN


GUIA_PULIDO_RESUMEN = """\
(No encontré GUIA_PULIDO_GUION.md; este es un resumen de respaldo.)

Pulir guiones de locución:
1. Trabaja sobre el bloque o fragmento que pida el usuario (get_bloque). No revises el guion
   entero por iniciativa propia.
2. Haz una lectura mental de corrido: oraciones maratón, saltos, repeticiones que hacen eco,
   choques al pronunciar, frases acartonadas, ritmo y remates.
3. Conserva la voz, la jerga, las groserías y el humor del creador. No cambies cifras, fechas ni
   hechos: márcalos como "Dato para verificar".
4. No impongas una cuota de cambios: si una frase ya fluye, déjala. Ofrece 2 o 3 alternativas
   solo para frases trabadas.
5. Entrega el bloque completo integrado en el chat, listo para grabar.
6. No modifiques el guion en GuionCraft salvo que el usuario pida aplicar los cambios.
7. Tono 100% conversacional, cero documental: como contárselo a un amigo, en pasado o presente
   simple. Fuera condicionales dramáticos ("sacaría"), voces pasivas y conectores de noticiero
   ("Por su parte,", "Sin embargo,", "Cabe destacar").
8. Respeta su vocabulario: no cambies palabras técnicas o habituales por sinónimos ni metas jerga
   regional inventada. Cambia una palabra solo si suena robótica o demasiado formal.
9. Ritmo: mantén las frases largas encadenadas con "porque", "así que" y "pero" al contar la
   historia o explicar cómo funciona algo. Corta con punto seguido solo en tres casos: bloques con
   muchos datos o cifras, antes de enumerar categorías o listas, y justo antes del remate o chiste.
10. Cero clichés ni relleno ("lo logrado", "la magia", "armaron", "marcó un antes y un después"),
   ni cargos traducidos o anglicismos forzados ("publisher": usa "editora"). Ve directo al dato.
11. Revisa también pronombres ambiguos ("les", "sus", "eso"), pausas artificiales al leer de
   corrido y que la premisa quede clara en la misma oración antes del punto clave. Prefiere
   remates afilados o irónicos, sin repetir palabras clave en la misma oración.
12. Ediciones quirúrgicas: no reescribas párrafos enteros si solo falla un conector o el ritmo de
   una frase. Si el usuario rechaza una propuesta, separa el giro que no le gustó de la imagen o el
   remate que sí quiere conservar.
"""


@mcp.tool()
def guia_pulido() -> str:
    """La guía para pulir guiones de locución (que suenen naturales al narrarlos sin perder la voz
    del autor). Léela SIEMPRE antes de pulir, revisar o reformular un bloque o fragmento para
    narrarlo, y síguela: método de revisión, respeto por la voz y formato de respuesta."""
    candidatas: list[Path] = []
    if os.environ.get("GUIONCRAFT_GUIA_PULIDO"):
        candidatas.append(Path(os.environ["GUIONCRAFT_GUIA_PULIDO"]))
    try:
        # mcp/src/guioncraft_mcp/server.py -> la carpeta del proyecto está tres niveles más arriba.
        candidatas.append(Path(__file__).resolve().parents[3] / "GUIA_PULIDO_GUION.md")
    except IndexError:
        pass
    for candidata in candidatas:
        try:
            return candidata.read_text(encoding="utf-8")
        except OSError:
            continue
    return GUIA_PULIDO_RESUMEN


GUIA_DATOS_RESUMEN = """\
(No encontré GUIA_VERIFICACION_DATOS.md; este es un resumen de respaldo.)

Verificar datos:
1. Cifras, fechas, nombres, citas y causas se buscan en una fuente antes de afirmarlas. Nada de
   memoria, y no inventes datos de apoyo.
2. Estados: Verificado (fuente primaria o dos independientes), Fuentes en conflicto, No verificado.
   Di cuál es cada uno.
3. Prefiere fuentes primarias (informes oficiales, agencias, papers). Una fuente de divulgación
   no gana contra el informe oficial. No uses un enlace que no abriste y leíste.
4. Si las fuentes se contradicen, muestra ambas y propón una redacción cierta con las dos.
5. No reduzcas una falla de varias causas a una persona. Desconfía de "nunca", "el único" y
   "gracias a esto existe X".
6. No cambies el texto del guion por tu cuenta. Reporta: afirmación, problema, estado, fuente y
   redacción sugerida.
7. Si te equivocaste, dilo tú y corrige.
"""


@mcp.tool()
def guia_datos() -> str:
    """La guía para verificar datos (cifras, fechas, causas, citas, datos técnicos) en el guion.
    Léela SIEMPRE antes de afirmar, escribir o corregir datos, o de hacer notas con 'corrección de
    dato': define qué fuentes preferir, los estados Verificado / Fuentes en conflicto / No
    verificado y cómo reportar lo que no se pudo confirmar."""
    candidatas: list[Path] = []
    if os.environ.get("GUIONCRAFT_GUIA_DATOS"):
        candidatas.append(Path(os.environ["GUIONCRAFT_GUIA_DATOS"]))
    try:
        # mcp/src/guioncraft_mcp/server.py -> la carpeta del proyecto está tres niveles más arriba.
        candidatas.append(Path(__file__).resolve().parents[3] / "GUIA_VERIFICACION_DATOS.md")
    except IndexError:
        pass
    for candidata in candidatas:
        try:
            return candidata.read_text(encoding="utf-8")
        except OSError:
            continue
    return GUIA_DATOS_RESUMEN


GUIA_ESTILO_RESUMEN = """\
(No encontré GUIA_ESTILO_BLOQUES.md; este es un resumen de respaldo.)

Escribir bloques nuevos con la voz del autor:
1. Antes de escribir, lee los bloques vecinos (get_bloque / get_guion_texto) y calibra la voz con
   lo que el autor realmente escribió. Si faltan datos, no los inventes: [COMPLETAR DATO: ...].
   Si el guion está vacío o no lo escribió el autor, no calibres con él: pide un guion de referencia.
2. Español latino cercano, con humor seco. Copia la persona del autor ("tú", impersonal o primera
   persona; si casi no le habla al público de "tú", no lo hagas). No censures su jerga, pero no
   metas groserías si sus bloques no las usan.
3. Escribe para la boca: frases largas encadenadas ("porque", "así que", "pero") al contar o
   explicar; punto seguido solo en bloques con muchas cifras, antes de enumerar y antes del remate. Con pausas
   y saltos de línea, tildes bien puestas.
4. Estructura: entrada que nace del bloque anterior, desarrollo con analogía, giro si existe y
   cierre corto solo si el bloque lo pide (chiste seco, ironía, puente o una pregunta que se hace
   el personaje), en su propio párrafo.
5. Sin acotaciones de edición dentro del texto narrado. Datos con guia_datos.
6. Muestra el borrador en el chat y no lo insertes en el guion sin que el usuario lo apruebe.
7. Reglas para locución: cifras en dígitos ("2 mil 400 millones", "13 a 33"), con contexto claro
   (de qué es cada número) y el antes y el después en estructura paralela. Humor seco para bajar
   la densidad de los datos.
8. Rechazos: "se metía", "sin drama", "o sea que", "para colmo", "lástima que", "cerrar el
   círculo", "no era casualidad", "rodeo", "Spoiler:", "la respuesta corta es", "y ahí es donde
   todo cambia", "Y con la plata el enredo es peor", "quedó justo en el medio", "lo logrado", "la
   magia", "armaron", "marcó un antes y un después"; preguntas retóricas a la audiencia,
   personificaciones, metáforas forzadas y cierres que suenen a plantilla.
9. Transiciones directas y conversadas ("Y si hablamos de plata...", "Por el lado de..."), sin
   anunciar un lío o un giro. Son ejemplos del tipo de entrada, no frases para repetir.
10. Nada de cargos traducidos ni anglicismos forzados ("publisher": usa "editora"). Ancla la
   premisa antes del punto clave. Nombres largos de juegos u obras: forma corta al hablar.
"""


@mcp.tool()
def guia_estilo() -> str:
    """La guía para escribir bloques nuevos (introducciones, transiciones, remates o secciones
    completas) con la voz, el humor y el ritmo de locución del autor. Léela SIEMPRE antes de
    redactar o crear desde cero un bloque nuevo, y síguela: lectura de los bloques vecinos,
    voz del autor, estructura recomendada y formato de respuesta."""
    candidatas: list[Path] = []
    if os.environ.get("GUIONCRAFT_GUIA_ESTILO"):
        candidatas.append(Path(os.environ["GUIONCRAFT_GUIA_ESTILO"]))
    try:
        # mcp/src/guioncraft_mcp/server.py -> la carpeta del proyecto está tres niveles más arriba.
        candidatas.append(Path(__file__).resolve().parents[3] / "GUIA_ESTILO_BLOQUES.md")
    except IndexError:
        pass
    for candidata in candidatas:
        try:
            return candidata.read_text(encoding="utf-8")
        except OSError:
            continue
    return GUIA_ESTILO_RESUMEN


GUIA_INVESTIGACION_RESUMEN = """\
(No encontré GUIA_INVESTIGACION.md; este es un resumen de respaldo.)

Investigar un tema antes de escribir el guion:
1. Esta guía solo investiga: no escribas el guion. Entrega un dossier y, si el usuario quiere el
   texto, pasa a guia_estilo.
2. Si no hay búsqueda web, dilo al empezar y no investigues de memoria.
3. Divide el tema en sub-temas y busca cada uno por separado. Empieza por fuentes primarias
   (informes oficiales, agencias, papers) y deja la divulgación para el final.
4. Cada dato lleva estado (Verificado, Fuentes en conflicto, No verificado) y fuente, según
   guia_datos. Distingue cifra oficial de estimación. No uses un enlace que no abriste.
5. Desconfía de los absolutos ("X arruinó Y", "gracias a esto existe X") y de las causas únicas.
6. Dossier: resumen en 5 líneas, cronología, datos clave, ganchos, mitos y contradicciones,
   material visual posible y lo que no pudiste confirmar.
"""


@mcp.tool()
def guia_investigacion() -> str:
    """La guía para investigar un tema nuevo antes de escribir el guion y entregar un dossier con
    fuentes. Léela SIEMPRE antes de investigar un tema, armar la base de un video o reunir datos
    previos a escribir bloques, y síguela: plan de búsqueda, reglas de rigor, qué buscar además
    de los hechos y formato del dossier. Solo investiga: no escribe el guion."""
    candidatas: list[Path] = []
    if os.environ.get("GUIONCRAFT_GUIA_INVESTIGACION"):
        candidatas.append(Path(os.environ["GUIONCRAFT_GUIA_INVESTIGACION"]))
    try:
        # mcp/src/guioncraft_mcp/server.py -> la carpeta del proyecto está tres niveles más arriba.
        candidatas.append(Path(__file__).resolve().parents[3] / "GUIA_INVESTIGACION.md")
    except IndexError:
        pass
    for candidata in candidatas:
        try:
            return candidata.read_text(encoding="utf-8")
        except OSError:
            continue
    return GUIA_INVESTIGACION_RESUMEN


def main() -> None:
    mcp.run(transport="stdio")


if __name__ == "__main__":
    main()
