---
name: redes-ingesta
description: Convierte una red de agua o alcantarillado diseñada en otra aplicación (EPA SWMM o EPANET .inp, DXF de Civil 3D/AutoCAD, LandXML, GeoJSON/Shapefile de un SIG, Excel/CSV de diseño o informes de Civil 3D) en un plan `redes.plan/1`, y un levantamiento topográfico (CSV/TXT PNEZD de estación total, DXF, LandXML, MDT en rejilla) en una topografía `redes.topografia/1`, para la CLI `redes` y el visor 3D. Úsala cuando haya que meter un modelo existente en Redes o averiguar por qué un archivo no entra. El agente lee el origen, lo mapea con las referencias de formato, escribe el plan y lo valida con la CLI. No calcula hidráulica, hidrología ni movimiento de tierras.
---

# Ingesta guiada en Redes

Tú (el agente) haces la conversión. No hay adaptadores por programa: lees el archivo de origen,
entiendes su formato con la referencia correspondiente, escribes un `redes.plan/1` (la red) o un
`redes.topografia/1` (el terreno) y la CLI lo valida (decisiones D5 y D18,
`docs/22-decisiones.md`).

## Cuándo usarla

- Hay que ver en 3D una red que vive en SWMM, EPANET, Civil 3D, un SIG o una hoja de cálculo.
- Un archivo de otra aplicación no entra, o entra incompleto, y hay que saber por qué.
- Hay que reimportar una versión corregida del origen.
- Hay un **levantamiento topográfico** (puntos de estación total o GNSS, superficie de Civil 3D,
  MDT) que tiene que ser el terreno del proyecto: sigue `references/topografia.md`, que tiene su
  propio flujo, la tabla de códigos y `redes importar topografia`.
- Hay una **ortofoto** (PNG/JPEG con su world file, GeoTIFF) para ver sobre el terreno: sigue
  `references/ortofoto.md` (reconocer la georreferencia, preguntar el CRS, convertir con GDAL;
  `redes importar ortofoto`). Solo se dibuja: no cambia alturas ni cantidades.

No la uses para calcular caudales, presiones, volúmenes ni cumplimiento normativo, ni para
corregir el diseño: eso es de la aplicación de origen.

**Sin skill:** solo un DXF escrito por Redes (capa `REDES_INFO`) entra con `redes importar dxf`.
El terreno no tiene atajo: `importar terreno` (que leía las tres primeras columnas como E, N, Z y
metía un PNEZD mal sin avisar) ya no existe; todo levantamiento entra como `redes.topografia/1`.

## Flujo

1. **Identifica el formato** por la extensión y las primeras líneas (`[TITLE]`/`[JUNCTIONS]` con
   `[CONDUITS]` → SWMM; con `[PIPES]` → EPANET; `0\nSECTION` → DXF; `"FeatureCollection"` →
   GeoJSON; `<LandXML` → LandXML).
2. **Lee la referencia** de ese formato (tabla de abajo) y `references/plan.md` (el contrato).
   Lee el archivo de origen entero, sección por sección; si es grande, pártelo con un script de
   usar y tirar que **solo lea**. El mapeo lo decides tú con la referencia.
3. **Consulta el registro** de familias: `redes esquema --familia <clave> --pretty`. Usa solo
   familias, subtipos y atributos que existan. Si el origen declara etapas de obra, van en el
   atributo común `etapa`, tal cual y nunca deducidas (`references/plan.md` §5, F19-03): texto o
   entero; otra cosa (un `3.5`, un booleano) sale avisada en el IFC (`W_IFC_ETAPA_ILEGIBLE`).
4. **Elige familia y subtipo con la ficha** (`references/fichas-familia.md`): `redes ficha <familia>`
   da la ruta de su ficha; lee «Cuándo se usa y cuándo no» y «Cómo lo distingue el agente de
   ingesta». Si las pistas del origen no deciden entre dos subtipos, **pregunta**; no elijas por
   la ficha. Lee también «Qué datos debe traer el diseño» para saber qué atributos opcionales
   buscar en el origen: tráelos si están, nunca los inventes.
5. **Pregunta lo ambiguo antes de escribir** (ver «Preguntar»). Agrupa las preguntas en un solo
   mensaje con tu propuesta para cada una.
6. **Escribe el plan** (`plan.json`) y, a la vez, la lista de ausentes y descartes.
7. **Valida** en un proyecto de prueba nuevo (`redes proyecto nuevo --nombre prueba --crs <CRS del plan>
   --salida out\prueba.redes`; `--crs` es obligatorio, `references/crs.md`): primero `redes -p out\prueba.redes --dry-run importar plan --archivo
   plan.json` y luego sin `--dry-run`. El `--dry-run` valida e importa en una copia en memoria
   y da el mismo informe que la importación real, sin escribir (`plan.md` §6).
8. **Corrige según los diagnósticos** (`detalle_descartes`, `detalle_avisos`,
   `E_FMT_CAMPO` con el campo válido sugerido, `E_FMT_PARSE`) y repite
   hasta que lo único descartado sea lo que tú decidiste descartar.
9. **Importa** en el proyecto real del usuario (proyecto nuevo o sin esos códigos: los repetidos se
   descartan). Si es **otra entrega** de un proyecto que ya se está revisando, no uses `importar
   plan`: usa `redes -p <proyecto> --dry-run importar reimportar --archivo plan.json`, muestra al
   usuario el informe (`resumen`, `reiniciados`, `bajas`) y luego sin `--dry-run`. Conserva estados
   y observaciones por código, así que **mantén los códigos del origen** entre entregas. Si falla con
   `E_STATE_BAJAS_CON_REVISION`, pregunta al usuario antes de repetir con `--aceptar-bajas`.
   Si la entrega trae varias piezas (plan, topografía, catálogo, ortofoto), puedes importarlas
   juntas con un lote `redes.comandos/1` y `redes -p <proyecto> aplicar --comandos lote.json`
   (primero con `--dry-run`): todo o nada, rutas relativas a la carpeta del lote, los `op` y sus
   campos en `redes esquema` (`data.comandos_lote`; docs/04 §5.3.2). El lote solo importa y revisa
   lo que el usuario pidió: no apruebes nada por tu cuenta.
10. **Revisa:** `redes -p <proyecto> objeto lista` (cuenta nodos y arcos frente al origen) y
   `redes -p <proyecto> vista --salida out\vista.svg` (míralo: saltos de cota, nodos sueltos,
   tramos que cruzan la ciudad = CRS o unidades mal).
11. **Entrega el informe** al usuario (ver «Informe»).

## Referencias

| Origen | Lee |
|---|---|
| Contrato, cotas (solera, clave, rasante, tapa, recubrimiento), validación | `references/plan.md` |
| **Sistemas de coordenadas**: reconocer el CRS y el datum, tabla EPSG, PSAD56 y su transformación, TMQ, cuándo preguntar | `references/crs.md` |
| **Fichas de familia**: elegir familia y subtipo, cuándo preguntar, atributos opcionales del diseño (`redes ficha`) | `references/fichas-familia.md` |
| **Topografía**: PNEZD/PENZD/NEZ, DXF de puntos y polilíneas 3D, LandXML (CgPoints, superficies), MDT; tabla de códigos; contrato `redes.topografia/1` | `references/topografia.md` |
| **Curvas de nivel** como entrada (DXF de Civil 3D: maestras e intermedias con cota): de curva a puntos y quiebres, densificar, qué preguntar, terrazas falsas y `--sin-terrazas` | `references/curvas.md` |
| **Ortofoto**: world file (.pgw/.jgw/.tfw/.wld), GeoTIFF, CRS, conversión con GDAL, `redes importar ortofoto` | `references/ortofoto.md` |
| **Salida de MAMUT Topo** (`topo raster`, `classify`, `export-las`, `contours`, `profile`): GeoTIFF sin CRS con NoData = NaN, celdas rellenadas por IDW que tú marcas `sin_dato`, LAS con clasificación automática que declaras en `fuentes` | `references/mamut-topo.md` |
| EPA SWMM 5 `.inp` | `references/swmm.md` |
| EPANET 2.2 `.inp` | `references/epanet.md` |
| DXF de Civil 3D / AutoCAD, LandXML | `references/dxf-civil3d.md` |
| GeoJSON, Shapefile, GeoPackage | `references/geojson-sig.md` |
| Excel / CSV de diseño, informes de Civil 3D | `references/tablas.md` |

Ejemplos trabajados (origen y plan, línea a línea en `swmm.md` §6 y `epanet.md` §6):
`crates/redes-core/tests/fixtures/{swmm_si_cms,swmm_us_cfs,epanet_si_lps,epanet_us_gpm}.inp` y
sus `.plan.json`.

## Reglas duras

1. **Nunca inventes un dato.** Lo que el origen no trae queda **ausente** en el plan (no pongas
   la clave) y se lista en el informe. Nada de «valores razonables»: ni terreno = solera + 1,5,
   ni DN 200, ni volumen de tanque, ni coordenadas (0,0), ni Z = 0.
2. **Conserva la procedencia.** `proyecto.fuente_app` y `fuente_archivo` siempre; cada número en
   `datos` lleva `"fuente": "<App> (<archivo>)"` y su `unidad` (`"-"` si es adimensional). Un
   `dato` sin unidad o sin fuente rechaza **el plan entero** con `E_FMT_CAMPO` (`plan.md` §3,
   trampa 8; D146): no lo rellenes para que pase. No mezcles en un plan datos de dos orígenes
   sin decirlo en la `fuente`.
3. **Todo a SI**: m, mm (diámetros de tubo), L/s, m.c.a., kW. Lee la unidad del origen
   (`FLOW_UNITS`, `Units`, `$INSUNITS`, fila de unidades de la hoja); si no la declara, pregunta.
   Las coordenadas no se convierten: se copian tal cual y se declara su CRS; Redes reproyecta
   (`references/crs.md`).
4. **Solera ≠ clave ≠ eje.** Cada tramo declara la referencia de su Z con `referencia_z` (`eje`,
   `solera` o `clave`) y nunca se convierte una en otra, ni con el DI declarado; si no se sabe
   cuál es, se pregunta (`plan.md` §4, D27).
5. **Pregunta en vez de adivinar** (ver abajo). Si el usuario no sabe, elige la opción más
   conservadora y dilo en el informe como supuesto suyo, no tuyo.
6. **No calcules hidráulica** ni nada derivado: volúmenes, pendientes, caudales, presiones,
   recubrimientos. Las conversiones de unidad y de referencia (clave → solera con DI) no son
   cálculo; dilas igualmente. La Z de los vértices no la repartas tú: escríbelos `[E,N]` y Redes
   la interpola y la marca como derivada (`plan.md` §2.2).
7. **No pierdas objetos en silencio.** Cada objeto del origen acaba en el plan o en la lista de
   descartes con su motivo. Cuenta: objetos del origen = plan + descartados.
8. **Solo campos del contrato.** El importador ignora campos desconocidos sin avisar.
9. **La ficha orienta, no rellena.** Ni el subtipo ni un atributo salen de la ficha: el subtipo
   sale de una pista del origen o de la respuesta del usuario, y un atributo opcional que el
   origen no trae se queda fuera del plan aunque la ficha dé su rango.

## Preguntar (no adivinar)

- **CRS y datum horizontal** si el origen no los declara (`references/crs.md` §4 dice cómo
  reconocerlos: `.prj`, carátula, magnitudes). PSAD56 exige además la **transformación**
  publicada que use el proyecto (`EPSG:3990` del IGM Ecuador u otra, §3). TMQ y otras
  transversas locales: pide su definición oficial.
- **Datum vertical** de las cotas (`egm2008`, `egm96`, `elipsoidal`, `nivelacion_igm` o `no_declarado`) si el
  origen no lo dice; nunca lo supongas (`references/topografia.md` §5).
- **Sistema**: pluvial, sanitario o combinado, si el archivo no lo deja claro.
- **Subtipo por defecto** de cada grupo: tipo de tubería en EPANET (conducción, distribución,
  impulsión), de tanque (apoyado, elevado…), de descarga, de válvula sin equivalente.
- **Subtipo dudoso según la ficha**: cuando las pistas del origen caben en dos subtipos de la
  ficha («Cómo lo distingue el agente de ingesta»), con tu propuesta y la pista que la apoya
  (`references/fichas-familia.md` §2).
- **Qué es** un `RESERVOIR`, una `JUNCTION` de SWMM sin profundidad, una capa `CAMARA`, un
  `[EMITTERS]`.
- **Unidades dudosas**: diámetro `8` (¿pulgadas?), pendiente `1,5` (¿%?), `CT` (¿terreno o tapa?).
- **Si el diámetro del origen es DN o interior.**
- **Si se importa lo existente**, lo proyectado o ambos.
- **Cota de implantación** de cada estructura apoyada (planta, tanque, caseta, bocatoma) si el
  origen no la da (`references/plan.md` §2.6): **no** copies la rasante ni la solera ni la tomes del
  terreno; pregunta de dónde sale (plataforma de la explanación, cuadro de estructuras) o déjala sin
  dato. Lo mismo con el margen y los taludes: sin ellos van sin dato, nunca con un valor típico.

## Informe al usuario

Al terminar, en un mensaje corto:

- origen, CRS y unidades leídas; supuestos confirmados por el usuario;
- conteo: objetos del origen, nodos y arcos importados, descartados;
- familia y subtipo de cada grupo con la pista que lo decidió y la ficha consultada; atributos
  opcionales traídos y los que la ficha pide y el origen no trae;
- **descartados** con motivo (del plan y de la CLI);
- **ausentes**: qué dato falta en qué objetos (p. ej. «terreno ausente en J3, MH3, PJ1»). Hasta
  que el importador deje de rellenar huecos, advierte que el visor puede mostrar un valor
  provisional donde dice ausente (`plan.md` §3);
- conversiones hechas (US → SI, clave → solera); vértices sin Z (`[E,N]`);
- la vista SVG generada.
