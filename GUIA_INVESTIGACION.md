# Guía de investigación para guiones de GuionCraft

## Para qué sirve

Úsala cuando el usuario pida investigar un tema nuevo, armar la base de un video o reunir datos antes de escribir bloques. El resultado es un **dossier ordenado y verificado** que luego usará `guia_estilo` para escribir el guion.

Esta guía solo investiga. **No escribe el guion**, ni siquiera un borrador de gancho o de remate. Si el usuario quiere el texto, termina el dossier y pasa a `guia_estilo`.

Para el estado de cada dato (Verificado / Fuentes en conflicto / No verificado) y el tratamiento de fuentes, sigue `guia_datos`. Esta guía organiza la búsqueda y la entrega; `guia_datos` define cómo se comprueba cada dato.

## Si no hay búsqueda web

Si en la sesión no hay herramienta de búsqueda, dilo al empezar y no investigues de memoria. Ofrece trabajar solo con las fuentes que el usuario pegue, y marca todo lo demás como *No verificado*.

## Antes de buscar

1. **Aclara el tema y el ángulo** en una o dos líneas: qué historia se cuenta, desde dónde y con qué duración aproximada. Si el usuario ya dio una premisa, úsala como brújula, pero si la premisa es un absoluto ("X arruinó Y", "gracias a X existe Y"), anota en el dossier qué parte aguanta y cuál no según las fuentes.
2. **Revisa lo que ya existe.** Si GuionCraft está conectado, mira `listar_notas` y `get_guion_texto()` para no repetir lo ya investigado ni contradecir lo ya escrito.
3. **Divide el tema en sub-temas** (personas, fechas, causas, cifras, consecuencias, estado actual) y busca cada uno por separado. No intentes resolver todo en una sola búsqueda.

## Plan de búsqueda

1. **Fuentes primarias primero:** informes oficiales, agencias, documentación oficial, papers, comunicados, entrevistas directas con los involucrados.
2. **Medios técnicos o especializados confiables** que citen la fuente primaria, para entender el contexto y llenar vacíos.
3. **Divulgación al final** (videos, blogs, artículos de resumen): solo para inspirarse, ver qué ángulos ya se contaron y detectar mitos. Nunca como fuente única de un dato importante.
4. **Una búsqueda por sub-tema.** Si un resultado no responde, reformula la búsqueda en lugar de rellenar con memoria.
5. **Abre y lee la fuente.** Un enlace que solo se vio en los resultados de búsqueda no cuenta como verificado.

## Reglas de rigor

- **Nada de memoria** para cifras, fechas, causas o citas. Si va a presentarse como hecho, se busca y se anota la fuente.
- **Marca cada dato** como `Verificado`, `Fuentes en conflicto` o `No verificado`, con los criterios de `guia_datos`.
- **Distingue cifra oficial de estimación.** Si la cifra viene de una firma de análisis y no de la empresa o la agencia, dilo ("según SuperData", "según estimaciones").
- **Si hay varias causas, no las reduzcas a una**, ni culpes a una sola persona o empresa.
- **Anota la fecha de consulta** cuando el dato pueda cambiar (precios, cuotas de mercado, versiones, quién ocupa un cargo, estado de un producto).
- **Calcula los intervalos con las fechas**, no de memoria ("dos meses después" se comprueba restando).
- **Cuidado con los absolutos** ("nunca", "el primero", "gracias a esto existe X"): suelen ser exageraciones. Anota la versión más ajustada.
- **Si te equivocas, dilo tú** y corrige en el dossier.

## Qué buscar además de los hechos

- **Cronología:** qué pasó, en qué orden y con qué fechas exactas.
- **Datos que sorprenden o dan gancho:** coincidencias, contrastes, ironías, cifras que se explican solas. Anótalos como material, sin redactarlos como frases del guion.
- **Mitos y errores que repite la divulgación:** qué versiones circulan que no coinciden con las fuentes primarias.
- **Puntos donde las fuentes se contradicen:** muestra las dos versiones y quién las dice.
- **Material visual posible:** imágenes, capturas, gráficos, clips, documentos o pantallas que podrían acompañar el tema, con su fuente y si parece libre de uso o no.
- **Estado actual:** qué cambió desde que ocurrió y qué sigue en movimiento.

## Qué NO hacer

- **No redactes el guion**, ni bloques, ganchos, remates o chistes. El dossier es material, no texto narrado.
- **No inventes cifras de apoyo** (un valor intermedio, un porcentaje, un minuto de video) para completar una sección.
- **No presentes como verificado** un enlace que no abriste y leíste.
- **No cierres una contradicción por tu cuenta.** Muestra ambas versiones y deja que el creador decida.
- **No uses como fuente única** foros, wikis sin referencias, agregadores, publicaciones sin autor ni resultados de IA.
- **No escribas en las notas del guion ni cambies su texto** sin permiso. Entrega el dossier en el chat y guárdalo con `crear_nota` solo si el usuario lo pide.
- **No rellenes huecos con "probablemente"** para esconder que no se buscó. Dilo: *No verificado*.

## Errores típicos que esta guía busca evitar

- **Matiz que cambia el sentido:** decir que una nave "ya iba demasiado baja" una hora antes de llegar, cuando la estimación (unos 110 km) seguía por encima del mínimo que aguantaba (unos 80 km).
- **Una causa donde hay varias:** reducir un fallo a una sola causa (las unidades), cuando la junta de investigación señaló varios factores contribuyentes.
- **Absoluto que no aguanta:** decir "gracias a esto existe X" o "X arruinó Y" cuando las fuentes muestran antecedentes (la armadura de caballo de Oblivion en 2006 antes de Fortnite, o el Battle Pass de Dota 2 en 2013).
- **Estimación presentada como cifra oficial:** dar los 2.400 millones de Fortnite en 2018 como dato de Epic, cuando es de SuperData.
- **Cifra de memoria:** dar una altura, una distancia o una fecha sin haberla encontrado en la fuente.
- **Copiar la versión de divulgación:** repetir lo que cuenta un video sin contrastarlo con el informe oficial.
- **Estado desactualizado:** repetir "sale en junio" o "sigue en desarrollo" sin revisar si ya cambió.

## Formato de entrega: el dossier

Entrega el dossier en el chat con estas secciones y en este orden:

```text
# Dossier: [tema]
Consultado el: [fecha]

## Resumen en 5 líneas
[Cinco líneas con la historia completa, solo hechos verificados. Sin tono de guion.]

## Cronología
- [fecha exacta] — [qué pasó] ([estado]) — [fuente con enlace]

## Datos clave
| Dato | Estado | Fuente |
|---|---|---|
| [cifra, fecha, nombre o causa] | Verificado / Fuentes en conflicto / No verificado | [título y enlace abierto] |

## Ganchos y curiosidades
- [dato que sorprende o contrasta] — [por qué sirve] — [estado y fuente]

## Mitos y contradicciones
- **Mito o contradicción:** [qué se repite o dónde chocan las fuentes]
  **Qué dicen las fuentes:** [versión A y quién la dice] / [versión B y quién la dice]
  **Más fiable:** [cuál y por qué]

## Material visual posible
- [imagen, clip, captura o documento] — [dónde está] — [si parece de uso libre o no]

## Lo que no pude confirmar
- [dato] — [qué intenté y por qué no se pudo cerrar]
```

Reglas de la entrega:

- Cada fila de **Datos clave** lleva su estado y su fuente. Si el enlace no se abrió, dilo.
- Separa **hecho**, **interpretación** y **humor**. Lo que sea exageración o chiste del tema se marca como tal.
- Si una sección queda vacía, deja la sección con "Nada que reportar" en lugar de quitarla.
- Cierra con una pregunta breve: si el dossier alcanza, qué sub-tema falta profundizar o si pasamos a escribir bloques con `guia_estilo`.

## Antes de entregar

- ¿Busqué cada sub-tema por separado y empecé por fuentes primarias?
- ¿Cada dato de la tabla tiene estado y fuente, y los enlaces los abrí y leí?
- ¿Mostré las contradicciones en vez de resolverlas por mi cuenta?
- ¿Anoté la fecha de consulta en lo que puede cambiar?
- ¿Hay algún texto que parezca guion? Si lo hay, lo quito.
- ¿Dije claramente qué no pude confirmar?
