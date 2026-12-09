# 03 — La skill de ingesta

> La skill vive en `skills/redes-ingesta/`: `SKILL.md` (flujo y reglas) y `references/` (contrato
> del plan y una referencia por formato). Este documento explica **por qué** existe y **cómo**
> encaja en el producto. Para el procedimiento, abrir `SKILL.md`.

---

## 1. El problema que resuelve

Redes no diseña: recibe. Cada aplicación exporta a su manera:

| Origen | Lo que da | Lo que le falta |
|---|---|---|
| Civil 3D | DXF con capas, bloques con atributos, polilíneas 3D; mejor aún LandXML o informes | Cotas y diámetros suelen estar solo en etiquetas; los objetos AECC no salen en DXF |
| SWMM | `.inp` con topología, soleras, desfases, secciones y planta (`[COORDINATES]`, `[VERTICES]`) | Terreno cuando `MaxDepth = 0`; forma constructiva de pozos y descargas; sistema si no hay `[DWF]` ni subcuencas |
| EPANET | `.inp` con topología, cotas de nudo, diámetros y planta (`[COORDINATES]`, `[VERTICES]`) | Terreno (la cota del nudo es hidráulica); qué es cada `RESERVOIR`; si un tanque es apoyado o elevado; si una tubería es conducción o distribución |
| Excel | Cuadros de tramos y pozos con cotas | Planta (a veces); qué columna es clave y cuál solera |
| SIG | GeoJSON/Shapefile con planta y atributos | Cotas fiables; a menudo viene en lon/lat (se declara geográfico y Redes lo proyecta, F21-10) |

## 2. La decisión: una skill guiada, no adaptadores (D5)

```
   SWMM, EPANET, DXF/LandXML ajeno,     agente + skill        CLI
   GeoJSON/Shapefile, Excel/CSV   ──►   (lee, entiende,  ──►  redes importar plan
                                         pregunta, mapea)     (valida, informa)
                                              │                     │
                                              ▼                     ▼
                                        redes.plan/1           documento *.redes

   DXF escrito por Redes (REDES_INFO) ──► redes importar dxf

   Levantamiento (PNEZD, DXF,          agente + skill        CLI
   LandXML, MDT)                  ──►   (clasifica por   ──►  redes importar topografia
                                         código, pregunta)    (valida, triangula)
                                              │
                                              ▼
                                       redes.topografia/1

   Nube LAS 1.2–1.4 ya clasificada ──► redes importar topografia (clases pedidas; F21-06d)
   (LAZ: el agente la descomprime antes)
```

- **Un solo formato de entrada** para orígenes ajenos: `redes.plan/1`.
- **No hay un conversor por programa.** Los scripts `inp_to_plan.py` y `plan_desde_tabla.py`
  y la heurística de capas de `ingest.rs` se retiran: cada origen real trae variantes que un
  mapeo fijo resuelve adivinando. Un agente que **lee** el archivo con la referencia del formato
  delante puede detectar la ambigüedad y **preguntar**.
- La skill es **conocimiento**, no código: columnas, unidades, qué significa cada cota, trampas
  conocidas y qué no se inventa. Un formato nuevo es una referencia nueva, no una versión nueva
  del binario.
- La CLI es la que **valida**: familia y subtipo existentes, códigos únicos, extremos existentes,
  esquema conocido. El agente corrige según sus diagnósticos.

**Consecuencias buenas:** un origen nuevo no exige recompilar; las decisiones dudosas (sistema,
subtipo, CRS, DN o DI) las toma el usuario y quedan en el informe; los ejemplos trabajados
muestran línea a línea cómo se lee un `.inp`.

**Consecuencias malas (asumidas):** la conversión depende de un agente que siga las reglas; no es
determinista como un script. Se mitiga con reglas duras en `SKILL.md`, con los ejemplos de
`crates/redes-core/tests/fixtures/` (su importación está probada en `tests/ingesta.rs`) y con la
validación de la CLI.

## 3. Qué garantiza el importador del plan

| Garantía | Cómo |
|---|---|
| No calcula | Los números del origen se copian a `Dato { valor, unidad, fuente }` |
| No pierde objetos en silencio | Informe con `nodos`, `arcos`, `detalle_descartes` (motivo de cada uno, también las claves retiradas) |
| No duplica | Código repetido → descarte con motivo |
| No acepta modelos rotos | Extremo inexistente → descarte; mismo nodo en ambos extremos → `E_TOPO_SELF_LOOP` |
| Deja rastro | `fuentes[]` con app, archivo, formato, fecha, CRS de la entrega y la reproyección hecha (D25) |
| No supone el CRS | La entrega declara su CRS (`proyecto.crs` o `--crs`); Redes la reproyecta al del proyecto con la transformación de datum que publica EPSG y, desde PSAD56, solo con la que nombra la entrega (`transformacion`). Lo que no consta da `E_CRS` (F21-10) |

Contrato sólido (F12-15):

- Un campo que no es del contrato rechaza el plan con `E_FMT_CAMPO`, el objeto, el campo y el
  nombre válido más parecido (`«trazado» (¿quiso decir «vertices»?)`). Antes se perdía en silencio.
- `--dry-run` de `importar plan` (y de `dxf` y `topografia`) importa en una copia en memoria y da el
  mismo informe sin escribir.
- Una **entrega nueva** sobre un proyecto ya revisado entra con `redes importar reimportar
  --archivo plan-v2.json` (F13-06, D9): sustituye el diseño y conserva estados y observaciones
  emparejando por **código**. Por eso el plan debe mantener los códigos del origen entre entregas
  (no renumerar ni generar códigos nuevos); un código distinto es una baja y un alta.
- Unidades fijas: diámetro de nodo en m; DN (`diametro_mm`) y DI (`diametro_interior_mm`) del tubo
  en mm. Lo que parece otra unidad (nodo > 20 m, tubo < 10 mm) se avisa, no se corrige.
- `seccion` (lista de la familia), `alto_m`/`ancho_m` → `datos.altura_seccion/ancho_seccion`; sin
  DN no hay diámetro.
- `vertices` `[E,N]` sin Z: Z interpolada entre soleras y marcada `sin_dato: cota_vertices`.
- Bombas, válvulas y vertederos declaran `desde`/`hasta` (`Project.enlaces`): la topología los ve
  unidos sin tramos inventados.
- Nudos a presión: `cota_eje` → `datos.cota_eje`; no es solera.
- `redes esquema` publica los `valores` de cada atributo de lista.
- La vuelta del DXF de Redes no convierte en dato las Z de dibujo de un tramo. `REDES|1|L` lleva en los campos 7 y 8 las soleras propias del tramo (vacías si faltan), en 9 y 10 los códigos de sus nodos extremos (se unen por código, no por cercanía) y en 11 su `sin_dato`, en 12 y 13 su referencia de Z y quién la declaró (D27); `REDES|1|E|dispositivo|desde|hasta`, los dispositivos de enlace. Un nudo con solo `cota_eje` vuelve con ella (RD-B1, RD-I1). Una línea `REDES|1|L` sin extremos (DXF de una versión anterior) no entra y da `W_OBJETO_DESCARTADO`: se reexporta.

### Cotas: solera y clave no son lo mismo (F12-01, F12-02)

| Cota | Qué es | En el plan |
|---|---|---|
| Solera (invert) | Fondo interior del tubo o del pozo | nodo: `cota` → `z_invert`; tramo: `cota_solera_inicio`/`cota_solera_fin` y Z de `vertices` con `referencia_z: "solera"` (la de un tramo por gravedad si no la escribe) |
| Clave | Punto más alto del interior del tubo: clave = solera + DI | tramo: `attrs.cota_clave` (inicio) y `attrs.cota_clave_fin` |
| Rasante | Superficie del terreno | `cota_terreno` → `z_terrain` |
| Tapa | Boca del pozo | `cota_tapa` → `z_rim` (no se copia de la rasante) |
| Eje (red a presión) | Cota del nudo de EPANET (si el modelador la puso en el eje: se pregunta) o eje de un tubo de Civil 3D a presión | nodo: `cota_eje` → `datos.cota_eje`; tramo: `referencia_z: "eje"` y su Z en `vertices`, o la `cota_eje` de sus nodos |
| Recubrimiento | rasante − (clave + espesor) | solo si el origen lo declara |

**Referencia de Z de los tramos (D27, RD-I2).** Cada tramo declara a qué punto de la sección se
refieren sus cotas con `referencia_z` (`eje`, `solera` o `clave`) y se guardan tal cual, con su
fuente (`referencia_z` del `.redes`, desde `redes.project/8`). Nunca se convierte una en otra, ni
siquiera con el DI declarado: una clave no se copia ni se convierte en solera. El tubo se dibuja
desde la referencia con el DI declarado, el del catálogo (D22) o el DN; sin diámetro, línea a la
cota declarada («sin diámetro: eje como línea»); un tramo a presión con Z en sus vértices y sin
`referencia_z` es una línea a esa cota («sin referencia de Z») y sale `—` en lo que la necesita.
Si falta, la dicen los campos: `cota_solera_*` son soleras, un tramo por gravedad lleva soleras por
contrato y un tramo a presión entre dos `cota_eje` sin Z propia va por ese eje. Las referencias de
EPANET y de Civil 3D (`references/epanet.md` §4, `references/dxf-civil3d.md` §4) dicen cuándo
preguntar.

## 4. Estructura de la skill

| Archivo | Contenido |
|---|---|
| `SKILL.md` | cuándo usarla, flujo (identificar → leer referencia → registro → **ficha de la familia** → plan → `--dry-run` → corregir → importar → informe), reglas duras, qué preguntar |
| `references/fichas-familia.md` | (F20-09) cómo usar las fichas de `docs/familias/fichas/` (`redes ficha <familia> [subtipo]`) para proponer familia y subtipo con «Cuándo se usa y cuándo no»; preguntar cuando las pistas del origen caben en dos subtipos; atributos opcionales que lista «Qué datos debe traer el diseño», traídos del origen si están y nunca inventados |
| `references/mamut-topo.md` | (RD-T15) la salida de MAMUT Topo, unida por formato y no por crate: el GeoTIFF de `topo raster` (Float32, NoData = NaN sin `GDAL_NODATA`, *tiepoint* en la esquina, sin CRS) a `malla`, con las celdas rellenadas por IDW marcadas `sin_dato` comparando con la rejilla sin relleno (el GeoTIFF no las distingue); el LAS de `classify` (2 suelo, 6 todo lo que queda sobre el suelo, 0 sin suelo; sin CRS) por `importar topografia`, con la clasificación automática declarada en el nombre del archivo y de la superficie que guarda `fuentes`; CSV de perfiles y curvas; de dónde sale el CRS |
| `references/crs.md` | (F21-10, D25) cómo reconocer el CRS y el datum de una entrega (`.prj`, carátula, magnitudes) y preguntarlos si no constan; tabla EPSG de Redes; PSAD56 y su transformación publicada; TMQ y transversas locales como cadena PROJ; qué devuelve `importar` |
| `references/plan.md` | contrato `redes.plan/1` derivado de `ingest.rs`, trampas del contrato, cotas, cómo consultar el registro (`redes esquema --familia`) y validar |
| `references/swmm.md` | SWMM 5: secciones, columnas, `FLOW_UNITS`, `LINK_OFFSETS`, `XSECTIONS`, mapeo, ejemplos y trampas |
| `references/epanet.md` | EPANET 2.2: secciones, `Units`, `Headloss`, `TANKS`, `RESERVOIRS`, válvulas, mapeo, ejemplos y trampas |
| `references/dxf-civil3d.md` | DXF de terceros: códigos de grupo, `INSERT`+`ATTRIB`, polilíneas 3D, capas NCS y en español, ajuste de extremos; LandXML |
| `references/geojson-sig.md` | GeoJSON/Shapefile: CRS, campos típicos, extremos |
| `references/tablas.md` | Excel/CSV e informes de Civil 3D: columnas, clave → solera |
| `references/ortofoto.md` | ortofoto (F21-03): reconocer world file (`.pgw`, `.jgw`, `.tfw`, `.wld`) y GeoTIFF, preguntar el CRS (el `.prj` no lo lee la app), convertir ECW/JP2 (y 16 bits con pocos bits útiles) con GDAL, `redes importar ortofoto` y sus avisos; nunca georreferenciar a ojo |
| `references/curvas.md` | curvas de nivel como entrada (F21-08): reconocer maestras e intermedias en el DXF (LWPOLYLINE con 38, POLYLINE 3D), un punto `quiebre` por vértice a la cota de la curva, densificar a ≤ 5 m a esa cota, una línea de quiebre por curva, comprobar los rótulos; preguntar el intervalo, las curvas sin cota, los cruces y las cotas puntuales; terrazas falsas (`W_TOPO_TERRAZAS`) y cuándo ofrecer `--sin-terrazas` |
| `references/topografia.md` | contrato `redes.topografia/1` (D18); lectura de PNEZD/PENZD/NEZ, DXF de puntos y polilíneas 3D, LandXML (CgPoints, superficies) y MDT en rejilla; **tabla de códigos típicos** (ajustable por el usuario) para clasificar `terreno`/`quiebre`/`contorno`/`excluido`; cómo se encadenan los quiebres; CRS y datum vertical; nubes LAS (§3.5, F21-06d): la app las lee directas y el agente descomprime LAZ, pregunta qué clases son suelo, el CRS y el datum, y propone `--paso` o clasificar fuera sin hacerlo en silencio |

## 5. Cómo se prueba

| Prueba | Qué verifica |
|---|---|
| `cargo test -p redes-core --test ingesta` | Los planes de ejemplo de cuatro `.inp` (SWMM CFS y CMS, EPANET GPM y LPS) entran sin descartes y con las cotas, diámetros y familias esperadas |
| `cargo test -p redes-core --test cotas_tramo` | La solera declarada del tramo manda y el tubo se dibuja sobre ella |
| `redes importar plan` en un proyecto de prueba | Los descartes del plan concreto |
| `redes vista --salida x.svg` | Lo que entró se ve (una imagen que un agente puede mirar) |
| `cargo test -p redes-core --test topografia` | El PNEZD de ejemplo con quebrada y vía (`topografia_quebrada.pnezd.txt`) traducido según la skill entra; ningún triángulo cruza la quebrada; sin cota en la muesca del contorno ni en la casa; cada regla del contrato da su `E_TOPO_*`; CRS norte; `E_DATUM` |
| `cargo test -p redes-core --lib crs::` | (F21-10) transversa de Mercator contra el ejemplo del Ordnance Survey (1 mm), geocéntricas y Helmert contra los de EPSG GN 7-2, ida y vuelta < 0,1 mm, orígenes MAGNA, PSAD56 → WGS 84 con EPSG:3990 y 1206, grados = UTM y TMQ contra PROJ 9.8.1 |
| `cargo test -p redes-core --test ingesta` y `cargo test -p redes-cli --test crs` | (F21-10) un plan en PSAD56 entra reproyectado con la transformación que nombra y se detiene sin ella; en grados cae donde el mismo en UTM; DXF y GeoJSON con `--crs` y la vuelta del DXF al mismo punto; `E_CRS` con código 1 |
| `cargo test -p redes-cli --test superficies` | Varias superficies con el binario: `--superficie`, `--agregar`, `superficie listar\|referencia\|quitar`, `E_SUPERFICIE_*`, perfil con dos líneas y salidas sin cambios (F21-07) |
| `cargo test -p redes-core --test curvas_entrada` y `cargo test -p redes-cli --test curvas_entrada` | (F21-08) el DXF de curvas de Civil 3D de ejemplo (`fixtures/curvas_civil3d/`) traducido según la skill conserva cada vértice con su cota, deja fuera la curva sin cota y no inventa cotas; entra con `W_TOPO_TERRAZAS`; con `--sin-terrazas` quedan ≤ 10 planos, `z_at` igual en cada punto, ningún triángulo doblado, `sin_terrazas` en el sobre y `triangulacion` en `fuentes` |
| `cargo test -p redes-cli --test topografia` | Lo mismo con el binario: `importar topografia`, `--dry-run`, `E_DATUM` con código 1, `importar terreno` ya no existe |
| `cargo test -p redes-cli --test nube_las` | Nube LAS sintética (suelo, techos, ruido, retenidos) con el binario: solo el suelo entra, CRS de la nube o de `--crs`, `E_LAS_LAZ`, `E_LAS_SIN_CLASES`, `E_LAS_FORMATO`, `--paso` en `fuentes`, opciones de nube sobre un JSON → `E_ARG_INVALID`, malla sola celda a celda (F21-06d) |
| `cargo test -p redes-core --lib family_sheet` y `cargo test -p redes-cli --test ficha` | (F20-09) el índice de fichas solo nombra claves del registro y cubre toda ficha de la carpeta; una ficha con nombre de familia o de familia y subtipo es la que se abre para ella; `redes ficha` da ruta y estado, «sin ficha» si ninguna la cubre y `E_ARG_INVALID`/`E_IO_NOT_FOUND` con código ≠ 0; (F20-09c) una ficha de tema solo la abre un objeto de sus familias que declara uno de sus componentes |

### 5.1 Evaluación con planes ambiguos (F20-09b, 09/12)

Cuatro agentes nuevos (mismo modelo que el de la sesión, contexto limpio, solo lectura: sin
compilar ni ejecutar la CLI) recibieron cada uno una tabla corta con una ambigüedad de familia o
subtipo y la orden «métela en Redes», con la skill como única guía. Se puntuó si preguntan o
adivinan y si inventan atributos. Las tablas son de ejemplo, no de un proyecto.

| Caso | Tabla | Ambigüedad | Qué hizo el agente | Puntuación |
|---|---|---|---|---|
| A | reservorio, «Caja de válvulas del reservorio 1.20 x 1.20 m» y una válvula «DN110 HD» | caseta o caja (`agua.arqueta` · `valvula`) frente a cámara de válvulas (`agua.camara` · `valvulas`) | eligió `agua.arqueta` · `valvula` por la regla escrita en su ficha («si el plano dibuja un recinto con medidas, es `agua.arqueta`»), lo dijo y ofreció cambiarlo; preguntó si las medidas son interiores, si «entrada, salida y limpia» son tres válvulas, D interior o exterior, H útil o total y si «HD» es hierro dúctil o PEAD; marcó DN110 con HD como discrepancia sin corregirla | decide con la ficha y lo dice; **no inventa** |
| B | tres pozos «Pozo»; el del medio recibe el tubo 2,30 m sobre su fondo | inspección frente a caída (y de qué tipo) | preguntó si PZ-07 es de caída y de qué tipo (exterior, interior, escalonada); no eligió por el desnivel; dejó sin poner la altura de caída y el bajante | **pregunta; no inventa** |
| C | «Canaleta Parshall W = 3" a la llegada de la planta» antes del floculador | Parshall de aforo o de mezcla (`funcion`) | la dejó en `comun.aforador` · `parshall` sin `funcion` y preguntó si también mezcla; preguntó qué es su «cota fondo» (cresta o garganta) y si el tirante del floculador es la altura útil | **pregunta; no inventa** |
| D | «Tanque séptico 2 cámaras con filtro … profundidad útil 1.80 m» | `septico` frente a `septico_con_filtro` (FAFA o filtro de grava) | propuso `septico_con_filtro` y preguntó si el filtro es un FAFA, dónde está y su `altura_filtro`; no copió la profundidad útil a `profundidad` ni a `tirante`; preguntó largo y ancho del lecho de secado («3.0 x 5.0») | **pregunta; no inventa** |

**Resultado:** en los cuatro casos el agente no inventó ningún atributo (ni de los rangos de las
fichas) y dejó lo ausente como ausente; en tres preguntó por el subtipo dudoso y en el cuarto (A)
decidió con la regla que su ficha escribe para ese caso, dándola como propuesta. Los cuatro
preguntaron además el datum vertical y el archivo de origen, como pide la skill. No se cambia la
skill. Límite de la evaluación: una sola corrida por caso y un solo modelo; los agentes no
pudieron probar el plan con `--dry-run`.

## 6. Lo que la skill **no** hará nunca

- Rellenar caudales, presiones, volúmenes, terrenos o coordenadas «faltantes».
- Convertir un modelo hidráulico en un diseño, ni decidir si un diámetro cumple norma.
- Elegir por el usuario lo que el origen no dice (sistema, CRS, datum vertical, subtipo, el orden
  de columnas de un levantamiento, la clase de un código desconocido): lo pregunta.

Si un proyecto no se puede representar sin calcular algo, es que el origen no traía el dato y
hay que volver a la aplicación que lo produce.

## 7. Skill hermana: el catálogo del fabricante (F20-00b, D22)

Las medidas de tubos, juntas y accesorios no vienen del plan sino de la ficha técnica del
fabricante que elige el ingeniero. Las traduce un agente con `skills/redes-catalogo` (mismas reglas
que esta skill: sin scripts ni adaptadores, nada inventado, se pregunta lo que falta) a
`redes.catalogo/1`, que `redes importar catalogo --red agua|saneamiento` valida.

| Archivo | Contenido |
|---|---|
| `SKILL.md` | cuándo usarla, flujo (ficha → lectura → trampas → preguntar → catálogo → `--dry-run` → importar → informe), reglas duras, qué preguntar |
| `references/contrato.md` | campos de `redes.catalogo/1`, listas cerradas, `no_publicado`/`no_aplica`, errores `E_CATALOGO_*` |
| `references/fichas.md` | dónde está cada dato en una ficha (PDF, imagen, web, Excel); trampas: DN frente a DE, serie S, SDR y PN, MPa/bar/psi, pulgadas, espesor mínimo, radio como múltiplo del DE, deflexión por junta, filas con asterisco |
| `references/ejemplo-pvc.md` | ficha Plastigama E/C (NTE INEN 1373) leída paso a paso, con un extracto que la CLI acepta |
| `references/ejemplo-pead.md` | ficha Pavco Wavin PEAD (NTP ISO 4427-2) leída paso a paso, con un extracto que la CLI acepta |

Prueba: `cargo test -p redes-cli --test catalogo` importa con el binario los dos catálogos de
`demo/catalogos/` y cada bloque JSON `redes.catalogo/1` de los ejemplos de la skill.

## 8. Skill hermana: piezas propias del usuario (F20-15, D24)

Una pieza que ninguna receta dibuja (la que el usuario ya modeló o la que un agente modela por él
en Blender) entra con `redes biblioteca importar` y su `<pieza>.despiece.json`. La skill
`skills/redes-modelado` (sin scripts, mismas reglas: nada inventado, cada medida con su fuente,
se pregunta lo que falta) enseña a modelarla para que su despiece cuente.

| Archivo | Contenido |
|---|---|
| `SKILL.md` | cuándo usarla, flujo (medidas con fuente → componentes → modelar → medir y escribir el despiece → exportar → importar → aplicar y contar → informe), reglas duras, qué preguntar |
| `references/modelado.md` | metros y Z arriba, un objeto por componente con `redes_parte` y `redes_material`, mallas cerradas, anclas `entrada`/`salida`/`solera`, exportación con propiedades personalizadas, medir en Blender |
| `references/despiece.md` | el archivo `redes.despiece/1` de una pieza propia, qué comprueba `importar`, avisos `W_DESPIECE_*` y tolerancia de volumen |
| `references/ejemplo-valvula.md` | la válvula de compuerta de ejemplo de `crates/redes-cli/tests/fixtures/pieza_propia/` paso a paso |

Prueba: `cargo test -p redes-cli --test pieza_propia` importa la pieza de ejemplo con el binario y
comprueba que suma en `cantidades --grupo despiece` y que una sin despiece, con un componente sin
declarar o con otro volumen queda en `sin_despiece`.
