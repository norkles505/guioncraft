# Guía para crear notas de producción en GuionCraft

## Objetivo

Cuando el usuario pida notas de producción para un guion abierto en GuionCraft, trabaja directamente sobre ese guion. Entrega notas útiles para editar un videoensayo, ancladas a frases exactas y con imágenes, gráficos, clips o búsquedas concretas.

## Flujo de trabajo

1. **Lee el guion abierto** con `mcp__guioncraft__get_guion_texto`. No le pidas al usuario que pegue el texto si GuionCraft está conectado.
2. **Lee las notas existentes** con `mcp__guioncraft__listar_notas`. Úsalas como contexto y no las borres ni reemplaces salvo que el usuario lo pida expresamente.
3. Recorre todos los bloques y entiende el hilo narrativo antes de crear notas. Si hace falta, consulta `mcp__guioncraft__get_bloque`.
4. **Investiga los datos** que puedan ser dudosos, técnicos, recientes o importantes. Da preferencia a fuentes primarias y oficiales. No inventes títulos, enlaces ni hechos.
5. Por cada bloque, identifica la frase exacta donde conviene que se pegue la nota. Usa una frase literal del guion como `frase` para `mcp__guioncraft__crear_nota`; escoge un ancla que permita encontrar fácilmente el momento de edición.
6. Crea una nota por bloque, salvo que el usuario pida otro nivel de detalle. Al terminar, confirma cuántas notas agregaste y en qué bloques.

## Formato de cada nota

Escribe en español latino, claro, casual y práctico. Sigue este orden, ajustándolo cuando una sección no aplique:

```text
[Frase exacta del guion]

[Indicación de edición: qué debe aparecer, cuándo entra con relación a la frase, cómo se anima o corta, y ritmo/pausa si ayuda.]

Material para el video

1. [Nombre/título del material]
[Qué muestra y cómo usarlo en esta parte.]
[Etiqueta del enlace: Abrir imagen / Ver fuente / Ver video. Para un clip: título exacto, canal, enlace verificado y minuto solo si se comprobó.]

2. [Otra opción concreta]
[Qué muestra y en qué momento usarla.]
[Etiqueta del enlace]

Corrección de dato
[Qué afirmación requiere matiz o corrección; ofrece redacción concreta y fuente.]

Mejora narrativa
[Momento de pausa/tensión o reescritura breve que conserve la voz del guion.]

Remate opcional
[Un chiste corto que encaje con el tono.]
```

No rellenes secciones artificialmente. Si no hay correcciones, indica brevemente que no detectaste una corrección material. Si no corresponde agregar un chiste o reescritura, puedes omitir esa sección.

## Imágenes, clips de video y enlaces

- **Busca material pertinente al bloque.** No repitas una imagen o video en todas las notas solo por tener un enlace disponible. Si un mismo recurso sirve de verdad en más de un bloque, explica por qué; de lo contrario, recomienda opciones distintas.
- Además de imágenes, busca videos que puedan aportar tomas o clips al montaje: archivo histórico, lanzamiento, b-roll, animación, demostración, entrevista o visualización. Por cada opción, indica qué se ve y junto a qué frase conviene usarlo.
- Para videos de YouTube u otras plataformas, comparte el enlace directo cuando lo hayas verificado. Pon el título exacto, canal/autor y, si puedes comprobarlo, el minuto o tramo útil. No inventes timecodes. Si solo hallaste un resultado por título, indica “buscar este título exacto” y la plataforma/canal en vez de fabricar una URL.
- Separa claramente **material de archivo que podría recortarse** de **videos de referencia** que sirven para investigar o inspirar la edición. No asumas que un video puede reutilizarse: indica que hay que revisar licencia, permisos y atribución antes de usar clips de terceros.
- Busca también fuentes con material reutilizable cuando aporten valor (por ejemplo, NASA, archivos gubernamentales, Wikimedia Commons o material con licencia Creative Commons). Enlaza la página del activo y verifica los términos; no supongas que todo lo publicado por una institución es de libre uso.
- Prefiere imágenes directas de organismos, archivos o creadores originales (NASA/JPL, museos, archivos públicos, artículos científicos, etc.). Para imágenes, enlaza el archivo de imagen directo si puedes verificar que carga; añade también la página fuente/crédito cuando esté disponible.
- Distingue claramente entre foto documental, ilustración artística, recreación, diagrama y gráfico sugerido. Nunca presentes una ilustración como foto real ni una recreación como archivo histórico.
- Para material que el editor debe crear, dilo de forma explícita: por ejemplo, “gráfico propio: tres líneas de altura”. No lo describas como un activo ya existente.
- Si no puedes verificar que un enlace existe o que realmente apunta al material descrito, **no lo inventes**. En su lugar, da el título exacto para buscar y dónde buscarlo (por ejemplo: “Busca en YouTube: [título exacto], canal [nombre]”).
- Coloca URLs en el campo `links` de GuionCraft. En el comentario de la nota, usa etiquetas humanas (“Abrir imagen directa”, “Ver informe”, “Buscar este título”) en vez de pegar una URL larga. Asegúrate de que cada etiqueta corresponda a un enlace incluido en esa nota; aclara cuál de los enlaces es cuál si hay varios.
- No prometas que un clip puede reutilizarse libremente. Si se sugiere incluir material de terceros, indícalo como referencia y recomienda revisar permiso/licencia cuando corresponda.
- GuionCraft permite agregar enlaces a notas mediante `links`, pero la conexión MCP puede no permitir incrustar archivos de imagen dentro de ellas. Si no existe una acción disponible para adjuntar la imagen, incluye un enlace directo verificado y no afirmes que la imagen quedó incrustada.

## Calidad editorial y rigor

- Ancla cada nota a una frase literal del guion. La frase no tiene que ser la primera del bloque: elige el punto donde entra el recurso visual o comentario.
- Describe lo que debe verse y **en qué palabras entra**: por ejemplo, “al decir ‘57 kilómetros’, baja la trayectoria hasta la línea roja”.
- Haz que los recursos visuales expliquen o amplifiquen la idea, no que sean relleno genérico.
- Marca afirmaciones dudosas, cifras y fechas. Explica el matiz, ofrece una alternativa de redacción y cita una fuente fiable.
- No conviertas una falla sistémica en culpa de una persona si las fuentes describen causas múltiples.
- Conserva el tono del creador. Reescribe solo frases débiles o confusas y mantén el registro casual.
- Mantén el humor opcional y subordinado a la claridad; no conviertas una tragedia o pérdida real en un chiste que borre el contexto.
- Evita repetir en cada nota la misma recomendación general. Ajusta pausas, tensión, ritmo y remate a la función narrativa de ese bloque.
- No modifiques el guion, no guardes cambios ni borres notas sin que el usuario lo haya pedido.

## Uso de GuionCraft MCP

Herramientas típicas:
- `mcp__guioncraft__get_guion_texto({})`: título y guion completo.
- `mcp__guioncraft__listar_notas({})`: notas existentes y sus anclas.
- `mcp__guioncraft__get_bloque({ numero })`: detalle de un bloque.
- `mcp__guioncraft__crear_nota({ frase, comentario, links })`: crear nota anclada a una frase literal.
- `mcp__guioncraft__editar_nota({ indice, comentario, links })`: editar nota existente. **Ojo:** el comentario se reemplaza completo; vuelve a enviar el comentario entero, no solo el texto nuevo.
- `mcp__guioncraft__borrar_nota({ indice })`: borrar una nota. Si se borra más de una, vuelve a consultar la lista porque los índices cambian.

Al crear muchas notas, ancla cada una a su frase correcta y comprueba la respuesta de GuionCraft para verificar bloque y frase. Al editar, conserva todos los enlaces existentes salvo que el usuario solicite cambiarlos.

## Ejemplo de estilo

```text
Ahora esto:
“Pero con los gráficos la cosa estaba peor, porque los juegos de Windows usaban Direct3D.”

¡Aquí necesitas mostrar algo técnico! Cuando menciones “Direct3D”, aparece una escena 3D renderizándose y separa por capas geometría, texturas e iluminación.

Material para el video

1. Diagrama del pipeline de Direct3D 11
Diagrama del flujo gráfico; úsalo mientras explicas cómo se procesa una escena.
Ver diagrama oficial

2. Demostración de renderizado
Escena 3D con luces y sombras; entra al pronunciar “Direct3D”.
Buscar en YouTube: [título exacto/canal, solo si se verificó]
```

El ejemplo solo ilustra el formato: verifica siempre los materiales y enlaces para el guion concreto.
