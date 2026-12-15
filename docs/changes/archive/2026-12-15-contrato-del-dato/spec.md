# Spec: Contrato del `dato`: sin unidad o sin fuente no entra

Estado: entregada
Épica: P1 de la [auditoría de adopción](../../../audits/2026-12-15-adopcion/auditoria.md), cambio C3
(hallazgos ING-03, ING-04, ING-07).

## Problema
El límite duro del producto dice que todo número es `Dato{valor, unidad, fuente}`, pero hoy:
- Un `dato` de `redes.plan/1` entra sin unidad y sin fuente: `"caudal": {"valor": 12.5}` se importa
  sin error ni aviso, el inspector muestra «12.5» con la fuente vacía y el GeoJSON lo exporta igual
  (ING-03). El contrato del plan los declara opcionales.
- El GeoJSON exporta los atributos numéricos como texto y sin unidad: `diametro` sale `"12000"` (mm)
  en un tanque y `"3"` (m) en un filtro, y quien lo lee no puede saber cuál es cuál (ING-04).
- Una `etapa` que el IFC no puede leer (un decimal con fracción, un booleano) deja el objeto fuera
  de todo grupo de etapa sin decirlo (ING-07).

## Solución
1. **El plan rechaza el `dato` incompleto.** Importar o reimportar un plan con un `dato` sin unidad
   o sin fuente (ausente, vacía o solo espacios) falla entero con `E_FMT_CAMPO`, salida 7, sin tocar
   el proyecto: todo o nada, como cualquier campo fuera del contrato. El mensaje nombra cada objeto y
   cada clave (`nodo PZ-001: datos.caudal: falta «fuente»`) y los lista todos, no solo el primero.
   No se rellena nada: ni con la fuente del plan ni con una unidad supuesta.
2. **El GeoJSON exporta los atributos numéricos con su unidad.** Un atributo numérico (entero o
   decimal) cuya familia declara unidad sale como objeto `{valor, unidad}`, con el valor como número
   y la unidad del esquema de la familia (su símbolo: `mm`, `m`, `L/s`…). Uno sin unidad declarada
   sale como número, no como texto. Los atributos de texto y booleanos no cambian.
3. **La etapa ilegible se avisa.** Al exportar IFC (también con `--dry-run`), cada objeto con un
   atributo `etapa` presente que no se puede leer como etapa (no es texto ni un entero, o es un
   decimal con fracción) aparece en el resumen con su código y el valor leído, y el sobre lleva el
   aviso nuevo `W_IFC_ETAPA_ILEGIBLE`. El objeto se exporta igual, fuera de los grupos de etapa: no
   se redondea ni se adivina la etapa. Una etapa vacía sigue siendo «sin etapa», no ilegible.
4. **La skill de ingesta lo dice.** `skills/redes-ingesta` (solo referencias, sin scripts, D5):
   la referencia del plan declara `unidad` y `fuente` obligatorias en cada `dato` y lo añade a sus
   trampas del contrato con el mensaje de error; la regla dura «Conserva la procedencia» dice que un
   `dato` sin unidad o sin fuente rechaza el plan entero; la sección de etapa constructiva dice que
   la etapa es texto o entero y que otra cosa sale avisada en el IFC. La referencia del GeoJSON SIG
   no cambia: trata del GeoJSON ajeno que entra, no del que Redes exporta. El GeoJSON exportado se
   documenta en la guía (docs/04, Entregar).

## Historias de usuario
1. Como ingeniero revisor, quiero que todo número que veo en el inspector y en las salidas tenga
   unidad y fuente, para no firmar un número cuyo origen no conozco.
2. Como agente que traduce una entrega, quiero que la CLI me rechace el plan y me diga qué objeto y
   qué clave están incompletos, para corregir la traducción en vez de entregar datos huérfanos.
3. Como usuario de un SIG que recibe el GeoJSON, quiero leer la unidad de cada atributo numérico,
   para no confundir milímetros con metros.
4. Como revisor que exporta el IFC por etapas, quiero saber qué objetos quedaron sin etapa porque su
   etapa no se pudo leer, para pedir la corrección al proyectista.

## Criterios de aceptación
- CA-01 DADO un plan con un nodo cuyo `datos.caudal` no trae `fuente` CUANDO se corre
  `redes importar plan` ENTONCES el sobre es `ok:false` con `E_FMT_CAMPO`, salida 7, el mensaje nombra
  el nodo y `datos.caudal` y dice que falta la fuente, y el `.redes` en disco no cambia (misma
  revisión y mismo contenido) (ING-03).
- CA-02 DADO un plan con un tramo cuyo `dato` no trae `unidad`, o la trae vacía o solo con espacios,
  CUANDO se importa ENTONCES se rechaza igual que en CA-01, nombrando el tramo, la clave y que falta
  la unidad (ING-03).
- CA-03 DADO un plan con varios `datos` incompletos en objetos distintos CUANDO se importa ENTONCES
  el mensaje lista todos (objeto y clave de cada uno) y no entra ninguno de los objetos del plan,
  tampoco los que estaban completos (todo o nada) (ING-03).
- CA-04 DADO un proyecto con revisión y un plan nuevo con un `dato` incompleto CUANDO se corre
  `redes reimportar` ENTONCES se rechaza con `E_FMT_CAMPO` y el proyecto conserva su diseño, su
  revisión y su journal intactos (ING-03).
- CA-05 DADO un plan con un `dato` incompleto CUANDO se corre `redes importar plan --dry-run`
  ENTONCES el sobre da el mismo error que sin `--dry-run` (ING-03).
- CA-06 DADO un plan cuyos `datos` traen todos valor, unidad y fuente CUANDO se importa ENTONCES
  entra como hoy, y cada `dato` conserva exactamente su unidad y su fuente (ING-03).
- CA-07 DADO un tanque con `diametro` 12000 en una familia que lo declara en mm y un filtro con
  `diametro` 3 en una familia que lo declara en m CUANDO se exporta GeoJSON ENTONCES el tanque trae
  `diametro: {valor: 12000, unidad: "mm"}` y el filtro `diametro: {valor: 3, unidad: "m"}`, con
  `valor` numérico (ING-04).
- CA-08 DADO un objeto con un atributo numérico sin unidad en el esquema de su familia, uno de texto
  y uno booleano CUANDO se exporta GeoJSON ENTONCES el numérico sale como número, y el de texto y el
  booleano salen como hasta hoy (ING-04).
- CA-09 DADO un proyecto con un objeto de `etapa` 3,5, otro de `etapa` booleana, otro de `etapa`
  «2» y otro sin etapa CUANDO se corre `redes exportar ifc --dry-run` ENTONCES el sobre trae el aviso
  `W_IFC_ETAPA_ILEGIBLE` y el resumen lista los dos primeros con su código y el valor leído; el de
  «2» está en su grupo y el que no trae etapa cuenta en «sin etapa» sin aviso (ING-07).
- CA-10 DADO el proyecto de CA-09 CUANDO se exporta IFC con Blender ENTONCES los objetos de etapa
  ilegible se exportan, fuera de todo grupo de etapa, y el sobre trae el mismo aviso que en CA-09
  (ING-07).
- CA-11 DADO `redes esquema` CUANDO se lee ENTONCES la descripción de `E_FMT_CAMPO` incluye el
  `dato` sin unidad o sin fuente, y el catálogo de avisos publica `W_IFC_ETAPA_ILEGIBLE` con su
  descripción (ING-03, ING-07).
- CA-12 DADO la skill `redes-ingesta` CUANDO se lee su referencia del plan ENTONCES dice que `unidad`
  y `fuente` son obligatorias en cada `dato`, con el error que da faltar una; ningún ejemplo de la
  skill trae un `dato` incompleto (ING-03).

## Decisiones
- **D146 (propuesta, se registra en docs/22 con el commit del código)**, decidida por Jonnathan el
  15/12: un `dato` de `redes.plan/1` sin unidad o sin fuente se rechaza con `E_FMT_CAMPO` (todo o
  nada) y no se rellena; el GeoJSON exporta cada atributo numérico como `{valor, unidad}` con la
  unidad del esquema de su familia; una `etapa` ilegible se avisa con `W_IFC_ETAPA_ILEGIBLE` y el
  objeto sale sin grupo. Consecuencia: cambia el contrato `redes.plan/1` (sin cambio de versión: el
  plan que ya cumplía sigue entrando) y el golden GeoJSON.
- Faltar = la clave ausente, vacía o solo espacios. No se valida contra una lista de unidades: eso
  sigue siendo de las claves que ya lo tienen (implantación, D96).
- Orden de las comprobaciones: los campos fuera del contrato se rechazan antes que los `datos`
  incompletos, para que el mensaje de un campo mal escrito (`unidades` por `unidad`) siga sugiriendo
  el nombre válido.
- El código de error es uno de la tabla, `E_FMT_CAMPO`; no hay código nuevo. El aviso de etapa sí es
  nuevo y va al catálogo de avisos que publica `redes esquema`.
- La unidad que exporta el GeoJSON sale del esquema de la familia (`redes.familias/1`), no se
  convierte: el valor es el guardado.
- Sin norma incrustada (D40) y sin cálculo: el cambio solo valida y rotula.

## Calidad
- ARQ: toca la ingesta del plan, la exportación GeoJSON y la escena IFC dentro del núcleo, el
  catálogo de avisos de la CLI y la tabla de errores. Reglas: `fachada-unica` (la CLI solo ve el
  error por `api`), `canal-unico-de-cambios` (el rechazo ocurre dentro del `Comando` de importación:
  un `Comando` fallido deja el proyecto intacto). Sin reglas nuevas ni rotas.
- SEG: el `dato` es entrada externa y se valida en el borde, al leer el plan, antes de tocar el
  proyecto. El mensaje nombra objeto y clave, sin volcar el plan.
- DAT: no cambia el formato `.redes` ni hay migración (sin legacy: nada en producción). El rechazo es
  todo o nada; lo cubren CA-03 y CA-04 con pruebas nuevas (la propiedad `comando-fallido-intacto` no
  se toca: ampliarla es C11, PRU-03).
- REN: una pasada más sobre los `datos` del plan; con el plan de 50 000 tramos del banco la ingesta
  no empeora de forma medible (cifra antes y después en docs/21).
- ING: es el cambio: ningún número entra ni sale sin unidad. La unidad del GeoJSON es la que declara
  la familia; no se convierte.
- PRU: un test por CA-NN que lo nombra; el golden GeoJSON cambia solo en los atributos numéricos;
  la mutación de las ramas nuevas (falta unidad, falta fuente, etapa ilegible) no sobrevive.
- UX: el mensaje de error dice qué objeto, qué clave y qué falta, y la pista remite a la referencia
  del plan de la skill.
- FIA: no aplica más allá del todo o nada ya dicho.

## Pruebas
Por la CLI (`crates/redes-cli/tests/`): importar y reimportar planes con `datos` incompletos
(CA-01…CA-06), exportar GeoJSON de un tanque y un filtro (CA-07, CA-08), `exportar ifc --dry-run`
con etapas ilegibles (CA-09) y `esquema` (CA-11). CA-10 corre con Blender en `-Completo` y se marca
como tal (sin Blender no pasa en verde en silencio). CA-12 se comprueba con una prueba que recorre
los ejemplos JSON de `skills/redes-ingesta` y los valida contra el contrato.

## Demo
Prueba de feature que se graba (feature `contrato-dato`, guion de terminal): importar un plan con un
`caudal` sin fuente y ver `E_FMT_CAMPO` con el objeto y la clave; ver que el proyecto no cambió;
corregir el plan e importarlo; exportar GeoJSON y mostrar `diametro` con su unidad; `exportar ifc
--dry-run` y mostrar el aviso de etapa ilegible · recorre: CA-01, CA-06, CA-07, CA-09.

## Tests existentes que cambian
- `crates/redes-core/tests/snapshots/golden_exportaciones__geojson.snap` — los atributos numéricos
  de La Esperanza pasan de texto a `{valor, unidad}` o a número (CA-07, CA-08).
- `crates/redes-cli/tests/snapshots/golden_esquema__esquema.snap` — descripción ampliada de
  `E_FMT_CAMPO` y aviso nuevo `W_IFC_ETAPA_ILEGIBLE` (CA-11).

## Fuera de alcance
- El DXF propio de ida y vuelta: lo escribe Redes desde `datos` ya validados; un DXF editado a mano y
  la fidelidad de tipos de sus atributos son C7 (DAT-04, PRU-02).
- Validar la unidad contra una lista o convertirla.
- Los atributos en el inspector, el CSV de cantidades y el DXF (no cambian).
- Que un atributo y un `dato` con la misma clave se pisen en el GeoJSON.
- Volumen y peso por unidad (ING-02) y sumas parciales (ING-05): son C2.

## Aclarado
- Un `dato` adimensional (coeficiente, conteo) declara `"unidad": "-"`, como ya usan los parámetros
  de la biblioteca (`rosca`); la skill lo dice en la referencia del plan (Jonnathan, 15/12, aceptó la
  recomendación).
