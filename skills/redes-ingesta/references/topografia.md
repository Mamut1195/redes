# Topografía de levantamiento → `redes.topografia/1`

Derivado de `crates/redes-core/src/survey.rs` (`SurveyFile`, `ElevationGrid`, `import_survey`) y
`terrain.rs` (`SurveyPoint`, `PointClass`, `VerticalDatum`, `Terrain::triangulate`), y para las
nubes LAS y las mallas solas de `las.rs` y `grid_tin.rs` (F21-06d). Si el código cambia, manda el
código: vuelve a leerlo. Decisiones: D18 y D21 (`docs/22-decisiones.md`).

Tú lees el levantamiento (estación total, GNSS, Civil 3D, un MDT), **clasificas cada punto por
su descripción**, armas las líneas de quiebre, el contorno y los huecos, y escribes el archivo.
La app no traduce ni clasifica: valida, triangula (Delaunay restringido) y guarda la descripción
original y la clase de cada punto. **No inventes, no corrijas y no reclasifiques en silencio:
lo dudoso se pregunta.**

## 1. Contrato

```json
{
  "schema": "redes.topografia/1",
  "nombre": "levantamiento-quebrada",
  "crs": "EPSG:32717",
  "datum_vertical": "no_declarado",
  "fuente": "Leica TS06 (lev_2026-11-20.txt)",
  "puntos": [
    {"numero": "1",  "e": 760005.0, "n": 9796005.0, "z": 2503.70, "descripcion": "TN",  "clase": "terreno"},
    {"numero": "81", "e": 760050.0, "n": 9796002.0, "z": 2497.04, "descripcion": "QDA", "clase": "quiebre"},
    {"numero": "122","e": 760000.0, "n": 9796000.0, "z": 2504.00, "descripcion": "LIM", "clase": "contorno"},
    {"numero": "130","e": 760015.0, "n": 9796070.0, "z": 2504.40, "descripcion": "EDI CASA", "clase": "excluido"}
  ],
  "quiebres": [ {"descripcion": "QDA", "puntos": ["81", "82", "83", "84", "85"]} ],
  "contorno": ["122", "123", "124", "125", "126", "127", "128", "129"],
  "huecos":   [ {"descripcion": "EDI CASA", "puntos": ["130", "131", "132", "133"]} ],
  "malla": {
    "e_centro_noroeste": 759000.0, "n_centro_noroeste": 9797000.0, "celda_m": 30.0,
    "filas": 40, "columnas": 50, "sin_dato": -32767, "valores": [2510.2, 2511.0],
    "fuente": "Copernicus GLO-30 (Copernicus_DSM_COG_10_S02_00_W079_00_DEM.tif)"
  }
}
```

| Campo | Tipo | Regla |
|---|---|---|
| `schema` | texto | **obligatorio**, exactamente `redes.topografia/1`; otra versión → `E_FMT_VERSION`, otro esquema o ausente → `E_FMT_UNSUPPORTED` |
| `nombre` | texto | **obligatorio** (puede ser `""`: toma el nombre del archivo) |
| `crs` | texto | **obligatorio** (o `--crs`): código EPSG de la tabla, cadena PROJ o WKT (`crs.md`). Redes reproyecta los puntos al CRS del proyecto (§5) |
| `transformacion` | texto | solo desde PSAD56: la transformación publicada que eligió el usuario (`EPSG:3990`…, `crs.md` §3) |
| `epoca` | número | opcional: época de las coordenadas en año decimal (`2016.43`) si el levantamiento la dice; otra época que otra entrega del proyecto → `W_EPOCA_DISTINTA` (`crs.md` §1). No la supongas |
| `datum_vertical` | texto | **obligatorio**: `egm2008`, `egm96`, `elipsoidal`, `nivelacion_igm` o `no_declarado` (§5). Nunca lo supongas |
| `fuente` | texto | instrumento o programa y archivo de origen |
| `puntos[]` | lista | todos los puntos del levantamiento, **también los excluidos** |
| `puntos[].numero` | texto | el número del origen, tal cual y **como texto** (`"1001"`, `"P12A"`). Único. Si el origen no numera (vértices de una polilínea), créalo trazable: `"PL-QDA-3"` |
| `puntos[].e`, `n`, `z` | número | metros del CRS y del datum. JSON no admite `NaN`: un punto sin cota no entra (lístalo). Un valor «sin dato» del origen (−9999…) nunca va como `z` de un punto que entra al TIN: `E_TOPO_COTA` si pasa de 100 000 m en valor absoluto |
| `puntos[].descripcion` | texto | la descripción/código **original**, sin traducir ni recortar (`"BV1 INI"`) |
| `puntos[].clase` | texto | `terreno`, `quiebre`, `contorno` o `excluido` (§4) |
| `quiebres[]` | lista | líneas de quiebre: `descripcion` (la del origen) y `puntos` (números en orden, ≥ 2) |
| `contorno` | lista | números del borde exterior en orden (horario o antihorario); el cierre es implícito (repetir el primero al final también vale) |
| `huecos[]` | lista | polígonos de exclusión (edificaciones, lagunas): `descripcion` y `puntos` (≥ 3) |
| `malla` | objeto | opcional: MDT en rejilla regular ya proyectado (§3.4) |

Un campo que no está en la tabla → `E_FMT_CAMPO`. Una clase o un datum fuera de la lista →
`E_FMT_PARSE`.

### Qué valida la app (y qué código da)

| Código | Cuándo |
|---|---|
| `E_TOPO_PUNTO` | punto sin número o número repetido |
| `E_TOPO_COINCIDENTES` | dos puntos que entran al TIN en la misma planta (±1 mm) con cotas distintas (> 1 mm). Misma cota: entra una vez y se avisa |
| `E_TOPO_REFERENCIA` | una cadena cita un número que no existe, o una línea de quiebre cita un punto que no es `quiebre` ni `contorno` |
| `E_TOPO_GEOMETRIA` | línea de quiebre con < 2 puntos o con un punto repetido seguido; polígono con < 3 puntos distintos o que se corta a sí mismo; hueco fuera del contorno; dos líneas de quiebre (o una y el contorno) que se cruzan fuera de un punto común |
| `E_TOPO_MALLA` | `filas × columnas ≠` número de valores, `celda_m` no positiva, malla demasiado grande |
| `E_TOPO_VACIA` | menos de 3 puntos entran al TIN, o no queda ningún triángulo |
| `E_TOPO_COTA` | una cota de más de 100 000 m en valor absoluto en un punto que entra al TIN o en un nodo de la malla que no es `sin_dato` (también en una nube LAS): un «sin dato» sin declarar o cotas en otra unidad. Un valor a menos de una millonésima relativa del `sin_dato` (−9999,0001 frente a −9999) cuenta como `sin_dato` |
| `E_CRS` | CRS ausente o fuera de la tabla, coordenadas que no casan con él (grados con un CRS proyectado), PSAD56 sin `transformacion`, o una `malla` en otro CRS que el del proyecto |
| `E_CRS_FUERA_DE_AREA` | coordenadas fuera del área de uso de la zona UTM declarada (con 6° de margen, D37; `crs.md` §2): números de otra zona, del otro hemisferio u otro sistema |
| `E_DATUM` | `datum_vertical` declarado distinto del de la red (plan) del proyecto |
| `E_LAS_FORMATO`, `E_LAS_LAZ`, `E_LAS_SIN_CLASES` | nube LAS fuera del estándar o cortada, comprimida, o sin puntos de las clases pedidas (§3.5) |
| `E_ARG_INVALID` | `--clases`, `--paso`, `--paso-mas-bajo`, `--sin-solape` o `--datum-vertical` con un `redes.topografia/1` (son solo para LAS), `--paso` no positivo o `--paso-mas-bajo` sin `--paso` |

Avisos (no fallan): sin contorno (el TIN cubre el casco convexo y en las concavidades no hay
medida), puntos `quiebre` fuera de toda línea, puntos `contorno` fuera de todo polígono,
datum no declarado frente a uno declarado, y `W_DATUM_SUPERFICIES` cuando la superficie declara otro datum vertical que otra superficie del proyecto, o una de las dos no lo declara (D29: entra, pero sus cotas no casan con las de la otra). Los de calidad (duplicados, triángulos largos,
espigas…) van aparte, como `W_TOPO_*` (§8.1).

### Qué hace la app con el archivo

- Entran al TIN los puntos `terreno`, `quiebre` y `contorno` (y los nodos de la malla, §3.4).
  Los `excluido` se guardan con su número y descripción pero **no tocan la superficie**.
- Las líneas de quiebre son **aristas obligadas**: ningún triángulo las cruza.
- Contorno y huecos recortan el TIN. Si todos sus vértices entran al TIN, sus lados son aristas
  obligadas y el recorte es exacto. Si alguno es `excluido` (las esquinas de una casa), el polígono
  recorta por solape: se quita todo triángulo que lo pise, así que el hueco queda un poco más
  grande que el polígono y **nunca** se interpola dentro.
- Fuera del contorno y dentro de un hueco no hay cota (`—`): no se extrapola.

## 2. Flujo

1. Identifica el formato (§3) y lee el archivo entero.
2. Averigua **CRS y datum vertical** (§5). Si no constan, pregúntalos.
3. Lee las columnas o entidades y arma `puntos` con la descripción original.
4. Clasifica cada descripción con la tabla de códigos (§4) **ajustada con el usuario**: muéstrale
   los códigos distintos que encontraste, cuántos puntos tiene cada uno y la clase que propones.
5. Arma `quiebres`, `contorno` y `huecos` (§4.2).
6. Escribe el archivo y valida en un proyecto de prueba:
   `redes -p out\prueba.redes --dry-run importar topografia --archivo topografia.json`; corrige con
   los diagnósticos y repite; luego sin `--dry-run` en el proyecto real. Lee el bloque
   `calidad` y los avisos `W_TOPO_*` (§8.1) y llévalos al usuario.
7. Mira el resultado: `redes -p <proyecto> vista --salida out\vista.svg` o la app
   (`--snap out\topo.png --scene iso`). Una quebrada rellena o triángulos sobre un patio dicen que
   falta un quiebre o un contorno.
8. Informa (§8).

## 3. Lectura por formato

### 3.1 CSV/TXT de estación total o GNSS (PNEZD, PENZD, NEZ, ENZ…)

Una fila por punto; separador `,` `;` tabulador o espacios; a veces cabecera.

| Orden | Columnas | Quién lo usa |
|---|---|---|
| PNEZD | número, **norte**, este, cota, descripción | Civil 3D por defecto, Leica, Topcon, la mayoría de libretas |
| PENZD | número, **este**, norte, cota, descripción | Trimble, algunos colectores, Excel |
| NEZ / NEZD | norte, este, cota (descripción) | exportes sin número |
| ENZ / XYZ | este, norte, cota | nubes, MDT exportados |

**El orden de columnas no se adivina por costumbre.** Compruébalo con los valores:

- En UTM, **E** va de ~166 000 a ~834 000 (6 cifras). **N** sur va de ~1 000 000 a 10 000 000
  (7 cifras; Ecuador continental ~9 500 000–9 990 000). Si una columna tiene 7 cifras y la otra 6,
  la de 7 es N **en el hemisferio sur**.
- En el **norte**, cerca del ecuador, N también tiene 6 cifras (Colombia, Venezuela,
  Centroamérica: N 200 000–1 500 000): E y N **no se distinguen por magnitud**. Pregunta.
- El **número de punto** suele ser entero y correlativo (1, 2, 3…); la **cota** suele estar en
  cientos o miles con 2–3 decimales y varía poco entre puntos vecinos.
- Si hay cabecera (`PUNTO,NORTE,ESTE,COTA,DESC`), úsala, pero contrástala con los valores.
- Ninguna regla resuelve el caso → **pregunta** mostrando 3 filas y tu propuesta.

Trampas:

- Una descripción con espacios (`EDI CASA 3`) en un archivo separado por espacios: la
  descripción es **todo lo que queda** tras la cota.
- Descripciones con atributos o comentarios (`BV1 INI`, `PZ T=2.35`): conserva el texto entero en
  `descripcion`; para clasificar usa el código inicial.
- Decimales con coma (`2503,70`) en archivos con `;`: conviértelos a punto.
- Puntos de control repetidos (BM, estaciones) con la misma planta y otra cota: son excluidos; si
  un punto de terreno repite planta con otra cota, la CLI da `E_TOPO_COINCIDENTES`: **pregunta**
  cuál vale, no elijas.
- Puntos con cota 0 o −9999: falta la cota. No entran; lístalos.

### 3.2 DXF (topografía dibujada)

- **POINT** con Z: un punto por entidad; la descripción suele estar en la **capa** o en un TEXT
  cercano. Numera `DXF-<capa>-<n>` si no hay número.
- **INSERT** de bloque de punto (Civil 3D «COGO» explotado, bloques `PUNTO`, `PT`): la Z es la del
  punto de inserción (código 30) o un atributo `COTA`/`ELEV`/`Z`; número y descripción en
  atributos (`NUMERO`, `PUNTO`, `DESC`, `CODIGO`). Si la Z de inserción es 0 y hay atributo de
  cota, manda el atributo; si no hay ninguno, el punto no tiene cota.
- **POLYLINE 3D** (`AcDb3dPolyline`) o **LWPOLYLINE con elevación**: candidatas a línea de quiebre;
  la capa dice qué son (`BORDE_VIA`, `QUEBRADA`, `TALUD_PIE`). Cada vértice es un punto `quiebre`
  numerado `PL-<capa>-<polilínea>-<vértice>` con `descripcion` = capa.
- **Curvas de nivel** (capas `C-TOPO-MAJR`/`C-TOPO-MINR`, `CURVAS`, `CN_MAESTRA`…; LWPOLYLINE con
  elevación en el código 38 o POLYLINE 3D con la misma Z en todos los vértices): sigue
  **`curvas.md`** (F21-08). Cada curva es una línea de quiebre a su cota, densificada; se pregunta
  el intervalo, las curvas sin cota, las que se cruzan y las cotas sueltas. No son puntos medidos:
  díselo al usuario en el informe.
- Polilínea cerrada en capa `LIMITE`, `LINDERO`, `AREA`: candidata a `contorno`; en capa
  `EDIFICACION`, `CASA`, `LAGUNA`: candidata a `huecos`.
- TEXT/MTEXT con cotas sueltas: no son puntos fiables; pregunta.

### 3.3 LandXML de Civil 3D

Ejemplo: `crates/redes-core/tests/fixtures/topografia_civil3d.landxml.xml` y su traducción
`topografia_civil3d.topografia.json` (probada en `tests/topografia.rs`).

- `<CoordinateSystem epsgCode="32717" verticalDatum="EGM2008">`: CRS y datum. Si faltan, pregunta.
- `<Units><Metric linearUnit="meter">`; con `Imperial`/`foot` o `USSurveyFoot`, convierte a metros
  (pie = 0,3048 m; pie topográfico EE. UU. = 1200/3937 m) y dilo.
- `<CgPoints><CgPoint name="12" code="BV1" desc="…">N E Z</CgPoint>`: **el orden es norte, este,
  cota**. `name` → `numero`; `code` (o `desc`) → `descripcion`.
- `<Surface><SourceData><Breaklines><Breakline desc="EJE"><PntList3D>N E Z N E Z…`: línea de
  quiebre. Si sus vértices coinciden con CgPoints, cita sus números; si no, crea puntos `quiebre`
  numerados `BRK-<desc>-<n>`.
- `<Boundaries><Boundary bndType="outer">` → `contorno`; `bndType="hide"` o `"void"` → `huecos`
  (`PntList2D` es `N E`; sus vértices sin Z no pueden entrar al TIN: cítalos como puntos
  `excluido` con la Z del TIN de Civil 3D si existe, o pregunta).
- `<Definition surfType="TIN"><Pnts><P id>…` y `<Faces>`: es la superficie **ya triangulada** de
  Civil 3D. Redes triangula de nuevo desde puntos y quiebres; usa los `Pnts` solo si no hay
  CgPoints, como puntos `terreno` numerados `TIN-<id>`, y avisa de que se pierde la triangulación
  original.

### 3.4 MDT en rejilla (Copernicus GLO-30, GeoTIFF, ESRI ASCII)

La app no lee GeoTIFF ni `.asc`: tú conviertes la rejilla a `malla`.

- Proyecta antes a UTM (Copernicus viene en grados WGS 84 con alturas **EGM2008**):
  `gdalwarp -t_srs EPSG:32717 -tr 30 30 -r bilinear dem.tif dem_utm.tif` y recorta a la zona.
- `e_centro_noroeste`, `n_centro_noroeste`: **centro** de la celda de la fila 0, columna 0 (la del
  noroeste). En ESRI ASCII: `xllcorner + celda/2` y `yllcorner + (nrows − 0,5) × celda`. En
  GeoTIFF leído con GDAL o rasterio: origen de la geotransformada + celda/2 (con el signo de la
  celda); GDAL ya da la esquina aunque el archivo sea *PixelIsPoint*.
- **GeoTIFF leído a mano** (sin GDAL: Pillow o `tifffile` leen las etiquetas): mira la clave
  `GTRasterTypeGeoKey` (1025) del `GeoKeyDirectory` (34735). Con `1` (*PixelIsArea*) el
  `ModelTiepoint` (33922) es la **esquina** noroeste: suma media celda. Con `2` (*PixelIsPoint*,
  frecuente en MDT de hojas oficiales) el *tiepoint* **ya es el centro** del nodo noroeste: no
  sumes nada (sumarla corre el terreno media celda respecto de la ortofoto). Celda en
  `ModelPixelScale` (33550); NoData en la etiqueta `GDAL_NODATA` (42113) si existe; muestras
  `float32` (`SampleFormat` 3).
- **CRS del GeoTIFF**: `ProjectedCSTypeGeoKey` (3072) da el EPSG; `32767` es «definido por el
  usuario»: entonces mira `GeographicTypeGeoKey` (2048: 4674 = SIRGAS 2000, 4326 = WGS 84) y el
  `.prj` (zona, meridiano central, falso norte) y declara el EPSG que les corresponde (SIRGAS 2000 /
  UTM 17S = `EPSG:31977`; si la entrega dice SIRGAS-ECU, antes pregunta: `crs.md`). El `.prj` de
  ESRI no trae datum vertical: sin otra fuente es `no_declarado`. Las hojas de una misma entrega
  pueden declarar CRS distintos (unas EPSG, otras «definido por el usuario»): léelo **hoja por
  hoja**, no lo copies de la primera.
- **Hojas vecinas** (un MDT entregado por hojas): únelas en una sola `malla` solo si caen en la
  **misma rejilla** (el origen de cada hoja difiere un múltiplo exacto de la celda) y sus solapes
  dan la misma cota; entonces cada nodo va tal cual, sin remuestrear, y lo que ninguna hoja cubre
  es `sin_dato`. Si las hojas declaran CRS distintos de la misma familia (unas SIRGAS 2000, otras
  WGS 84, con la misma zona UTM), la única transformación que Redes aplicaría es la nula
  (EPSG:15894, exactitud 1 m): dilo en `fuente` con los nombres de las hojas. Rejillas que no
  casan o PSAD56 mezclado: no las unas, pregunta.
- `valores`: fila a fila desde el norte; dentro de la fila, de oeste a este. `filas × columnas`
  valores exactos.
- `sin_dato`: el NoData del origen (Copernicus `-32767`; `.asc` `NODATA_value`).
- `datum_vertical`: `egm2008` para Copernicus; si mezclas con un levantamiento GNSS en elipsoidal,
  **no van en el mismo archivo**: pregunta (la app no convierte).
- Regla de mezcla de la app: un nodo de la malla **no entra** si hay un punto del levantamiento o
  una línea de quiebre a menos de una celda, ni si cae fuera del contorno o en un hueco. El
  levantamiento manda donde existe; la malla rellena alrededor.

Ejemplo trabajado: `demo/topografia/guamote-glo30.topografia.json` (el terreno de
`redes proyecto cadena`, docs/familias/F17-09-ejemplo-real.md). Lo que hizo falta:

- **Sin GDAL**: con Python, `rasterio` (o `rasterio.warp.reproject`) hace lo mismo que `gdalwarp`.
  Lee solo la ventana que necesitas de la tesela COG pública por HTTP
  (`/vsicurl/https://copernicus-dem-30m.s3.amazonaws.com/Copernicus_DSM_COG_10_S02_00_W079_00_DEM/Copernicus_DSM_COG_10_S02_00_W079_00_DEM.tif`;
  el nombre es la esquina suroeste de la tesela de 1°: `S02…W079` cubre 2°S–1°S y 79°W–78°W) y
  reproyéctala a una rejilla UTM de 30 m alineada a metros redondos (`from_origin(E0, N1, 30, 30)`):
  entonces `e_centro_noroeste = E0 + 15` y `n_centro_noroeste = N1 − 15`.
- **Recorta a la obra**: la red con un margen de unos cientos de metros. 120 × 70 celdas
  (3,6 × 2,1 km) son 8 400 nodos y ~70 kB; cada nodo es un vértice del TIN.
- **Redondea al cm** (`3126.37`): los decimales del `float32` no son medida. Una fila de la malla
  por línea deja el archivo legible y con diferencias pequeñas en git.
- **NoData**: comprueba que el recorte no lo tiene (Copernicus no declara NoData en la tesela;
  si el recorte se sale de la tesela, une las vecinas antes). Declara igualmente `sin_dato`.
- **No inventes quiebres a partir del mismo MDT**: un fondo de quebrada sacado de las celdas más
  bajas no añade medida (son las mismas cotas) y, por la regla de mezcla, quita los nodos de
  la malla a menos de una celda a ambos lados: la quebrada queda **más** suave. Quiebres y
  contorno solo de un levantamiento o de un dibujo que los mida.
- **Malla sola** (sin `puntos`, F21-06d): la app no la pasa por Delaunay, la triangula celda a
  celda con dos triángulos por celda y la diagonal noroeste–sureste (`triangulacion_malla` en el
  sobre y en `fuentes[].triangulacion`). Ningún triángulo cruza un nodo `sin_dato`: las celdas
  que lo tocan quedan sin cota (`—`) y el sobre avisa «N nodo(s) de la malla sin dato». No hay
  aviso de casco convexo: el TIN cubre exactamente las mitades de celda (a un lado de la diagonal)
  cuyas tres cotas existen. Con `puntos` la malla vuelve a la regla de mezcla y al Delaunay, y entonces sí cruza
  los nodos sin dato.
- **Tamaño**: hasta 16 M nodos (4 000 × 4 000). Una malla de 4 M nodos (≈ 40 MB de JSON) entra,
  se dibuja y se guarda como un levantamiento de 4 M puntos (docs/21 §4.27). Más grande es una
  malla sin recortar: recorta a la obra.
- **Atribución**: el MDT viaja con su aviso de licencia. Pon el «produced using Copernicus
  WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under
  COPERNICUS by the European Union and ESA; all rights reserved» en `malla.fuente` y en el
  `LEEME` que acompañe al archivo, con la frase de exención de responsabilidad de la licencia.

### 3.5 Nubes LAS y LAZ (LiDAR, fotogrametría) — F21-06d

La app **lee LAS directamente**: `redes -p <proyecto> importar topografia --archivo nube.las`.
No escribas un `redes.topografia/1` con millones de puntos de una nube: es más lento y pierde lo
que el sobre dice de la nube. Lo que hace la app (y lo que no):

- Lee LAS **1.2, 1.3 y 1.4** del estándar ASPRS, formatos de punto **0 a 10**, con escala y
  desplazamiento de la cabecera. Otra versión o formato → `E_LAS_FORMATO`: conviértela fuera
  (`pdal translate in.las out.las --writers.las.minor_version=4`).
- Entran solo los puntos de las clases que pidas con `--clases` (**2, suelo**, por omisión) y
  nunca los marcados *withheld* (el estándar los da por borrados). Cada punto entra como
  `terreno` con su número de registro en el archivo (1, 2, …) y la descripción `LAS clase 2
  (suelo)`. **La app no clasifica**: una nube sin suelo (todo clase 1) da `E_LAS_SIN_CLASES` con
  las clases que trae.
- **CRS**: de la nube (WKT, o las claves GeoTIFF en 1.2/1.3) o `--crs` si no lo declara. Si la
  nube dice uno y `--crs` otro → `E_CRS`. Se reproyecta al del proyecto como cualquier entrega
  (`crs.md`). **Datum vertical**: de la nube (WKT compuesto con `VERT_CS` o la clave 4096:
  EPSG 3855 = egm2008, 5773 = egm96) o `--datum-vertical`; si no consta, entra `no_declarado` y
  avisa. Nunca lo supongas: pregúntalo.
- **Aligerado solo si se pide**: `--paso <m>` conserva el punto **más cercano al centro** de cada
  celda de ese lado (empate: el primero del archivo); con `--paso-mas-bajo`, el **más bajo** (la
  regla de `lasthin` para suelo: úsala solo si el usuario la pide, porque si la clase 2 trae ruido
  bajo arrastra la superficie hacia abajo). Queda en `topografia.las.aligerado` y en
  `fuentes[].aligerado`. Sin `--paso`, entran todos los puntos de suelo.
- **Solape** (*overlap*, LAS 1.4 formatos 6 a 10): los puntos con esa bandera son de una pasada que
  se cruza con otra; se conservan y el sobre los cuenta (`topografia.las.solape`). Si el informe
  del vuelo dice que el solape duplica el suelo, propón `--sin-solape` (lo dice
  `solape_excluidos` y `fuentes[].aligerado`); la decisión es del usuario.
- Una nube no trae líneas de quiebre ni contorno: el TIN cubre el casco convexo y el informe de
  calidad marca los triángulos largos (bajo edificios y agua no hay suelo).

Tu trabajo con una nube:

1. **LAZ**: la app no descomprime (`E_LAS_LAZ`). `pdal translate nube.laz nube.las` o
   `laszip -i nube.laz -o nube.las` (LAStools), o en Python `laspy` con `lazrs`
   (`laspy.read("nube.laz").write("nube.las")`). Comprueba que el número de puntos no cambia.
2. Pregunta **qué clases son suelo** si la entrega no lo dice (2 es el estándar; algunos
   productores dejan el suelo como 8 «punto clave» en LAS 1.2 o usan 11 para la vía). Muestra al
   usuario el `por_clase` de un `--dry-run` antes de importar.
3. Pregunta el **CRS** y el **datum vertical** si la nube no los declara (`crs_origen` y
   `datum_vertical_origen` del sobre dicen de dónde salieron). Unidades en pies: conviértela fuera.
4. **Nube sin clasificar**: no la clasifiques tú en silencio. Propón al usuario clasificar con PDAL
   (`filters.smrf` o `filters.csf`) o LAStools (`lasground`), con sus parámetros, y que él apruebe
   el resultado; o que el productor la entregue clasificada.
5. **Muy densa** (varios puntos por m²): más de 50 M puntos de suelo no entran (`E_TOPO_GRANDE`).
   Recorta a la obra o propón `--paso` (0,5–2 m) y di cuánto queda; la decisión es del usuario.
6. **Dos vuelos** o teselas: únelos fuera (`pdal merge`) antes de importar. `--agregar` con otra
   nube choca por números de registro (`E_TOPO_PUNTO`).
7. Una rejilla GeoTIFF o `.asc` sigue por §3.4 (la app no la lee: tú la conviertes a `malla`).

## 4. Clasificación por código

### 4.1 Tabla de códigos típicos (valores por defecto que el usuario ajusta)

La tabla la aprobó el usuario como **referencia**, no como regla del programa (D18). Cada
levantamiento tiene sus códigos: muéstrale los que encontraste y confirma.

| Códigos típicos | Qué es | `clase` | Además |
|---|---|---|---|
| `TN`, `T`, `PT`, `TERR` | terreno natural | `terreno` | |
| `BV`, `BC`, `BV1`/`BV2`, `BORDE` | borde de vía / de calzada | `quiebre` | línea por código |
| `EJE`, `CL` | eje de vía | `quiebre` | línea por código |
| `CUN` | cuneta (fondo o borde) | `quiebre` | línea por código |
| `PIE`, `CAB` (o `COR`) | pie y cabeza (corona) de talud | `quiebre` | una línea cada uno |
| `QDA`, `CAU`, `RIO` | fondo de quebrada, cauce, río (thalweg) | `quiebre` | línea por código |
| `ORI`, `BOR` | orilla, borde de cauce | `quiebre` | una línea por margen |
| `MUR` | pie de muro | `quiebre` | línea por código |
| `VER`, `ACE` | vereda, acera (borde) | `quiebre` | línea por código |
| `CERCO`, `CER` | cerco (al pie) | `terreno` | se conserva como referencia |
| `ARB`, `POS`, `POSTE` | árbol, poste | `excluido` | |
| `PZ`, `BZ`, `VAL` | pozo, buzón, válvula **existentes** | `excluido` | la tapa no es terreno; no es la red a revisar |
| `BM`, `EST`, `PI` | banco de nivel, estación, punto de inflexión | `excluido` | control, no superficie |
| `EDI`, `CASA` | esquina de edificación | `excluido` | + contorno de hueco |
| `LIM` | límite del levantamiento | `contorno` | vértice del contorno |

Un código que no está en la tabla, o uno de la tabla usado de forma rara (un `PT` a 3 m por
encima de sus vecinos, un `PZ` donde no hay red), **se pregunta**. No lo mandes a `terreno` por
descarte.

### 4.2 De puntos a líneas de quiebre

- **Puntos consecutivos con el mismo código forman una línea**, en el orden en que se tomaron
  (orden del archivo o del número). Un código distinto en medio la corta… salvo que el usuario diga
  que su libreta intercala (p. ej. un `TN` suelto en mitad de un borde).
- **Sufijo numérico = otra línea**: `BV1` y `BV2` son los dos bordes; `ORI1`/`ORI2` las dos
  márgenes; `PIE3` el tercer pie de talud.
- **`INI`/`FIN`** (`BV INI`, `BV FIN`, o `BV` + `I`/`F`): abre y cierra una línea; dos `INI`
  seguidos sin `FIN` = libreta rota, pregunta.
- **Número de cadena** en la descripción (`BV 3`, `QDA-2`): agrupa por cadena; dentro de cada una,
  por orden de toma.
- **`C`/`CERRAR`** al final: la línea se cierra (repite el primer número al final de `puntos`).
- Una línea de un solo punto no existe: el punto queda `quiebre` sin línea (la CLI avisa) o
  pregunta si es `terreno`.
- Dos líneas no pueden **cruzarse** fuera de un punto común (la superficie tendría dos cotas ahí):
  `E_TOPO_GEOMETRIA`. Si el levantamiento las cruza (un borde de vía sobre una quebrada en una
  alcantarilla), pregunta qué tramo manda; no muevas puntos.

### 4.3 Contorno y huecos

- `contorno`: los puntos `LIM` en orden de recorrido. Sin `LIM`, pregunta si hay un límite (un
  lindero en el DXF, el `outer` del LandXML); **no** inventes uno con el casco convexo ni con un
  «buffer». Sin contorno la app cubre el casco convexo y lo avisa.
- `huecos`: las esquinas `EDI`/`CASA` de **cada** edificación, en orden. Si las esquinas de varias
  casas van seguidas con el mismo código, sepáralas por número de cadena o pregunta. Un hueco
  debe quedar dentro del contorno.

### 4.4 Varias superficies (F21-07)

Si la entrega trae más de una superficie (terreno existente y proyectado, una fase de obra, un
levantamiento complementario), **pregunte cómo se llama cada una** y cuál es la de referencia (la
que leen las cotas, `validar` y la rasante del perfil). Escriba un `redes.topografia/1` por
superficie e impórtelos con nombre:

`redes -p obra.redes importar topografia --archivo existente.json --superficie existente`

La primera importada es la de referencia; `redes superficie referencia <nombre>` la cambia. Un
levantamiento que **completa** una superficie ya importada (otra zona, más puntos) entra con
`--agregar`: se une a los puntos que ya tenía y se retriangula. Los números de punto deben ser
distintos de los que ya tiene (si no, `E_TOPO_PUNTO`: renumere con un prefijo y dígalo en el
informe); no vale con mallas ni si las dos partes traen contorno (`E_SUPERFICIE_AGREGAR`: escriba
el contorno de la unión en una sola). Nunca invente una superficie proyectada a partir de la
existente ni calcule diferencias o volúmenes entre ellas (D4).

La **superficie de proyecto** (terreno terminado, explanaciones de Civil 3D) es otra superficie con
nombre, no la cota de implantación de una estructura: esa va en el plan, por nodo, en
`datos.cota_implantacion` (plan.md §2.6, D96). No saque la cota de implantación muestreando la
superficie de proyecto ni la del terreno existente en el centro de la estructura, ni convierta
una plataforma del plan en puntos de topografía.

## 5. CRS y datum vertical (F17-12, F21-10)

- **CRS**: el del levantamiento tal cual, declarado como dice `crs.md` (WGS 84/UTM, SIRGAS,
  MAGNA-SIRGAS, PSAD56 con su `transformacion`, o una transversa local en cadena PROJ). Redes
  reproyecta los puntos al CRS del proyecto y lo anota en `fuentes`; las cotas no cambian. Una
  `malla` debe venir ya en el CRS del proyecto (una rejilla reproyectada deja de ser regular).
  Si el CRS o el datum horizontal no constan, **pregunta**: no los supongas.
- **Datum vertical**: de qué superficie se miden las cotas.
  - `egm2008`: ortométrico con el geoide EGM2008 (Copernicus, la mayoría de GNSS con geoide
    moderno).
  - `egm96`: ortométrico con EGM96 (SRTM, equipos antiguos).
  - `elipsoidal`: altura sobre el elipsoide WGS 84 (GNSS sin geoide): en Ecuador difiere ~20–30 m
    de la ortométrica.
  - `nivelacion_igm`: cotas de la red nacional de nivelación del IGM de Ecuador (mareógrafo de
    La Libertad), las de los levantamientos ecuatorianos referidos a un BM del IGM (D29). Un MDT
    global (Copernicus, SRTM) **no** es `nivelacion_igm`: es `egm2008` o `egm96`. El MDT por
    hoja que acompaña a las ortofotos de Ecuador se queda en `no_declarado` mientras su ficha no
    diga a qué datum se refiere: no lo des por `nivelacion_igm` (D29).
  - `no_declarado`: el origen no lo dice (estación total con cota arbitraria o un BM sin
    referencia). Es válido y la app lo muestra como «no declarado»; **no** lo cambies por otro
    «probable».
- El plan también puede declararlo (`proyecto.datum_vertical`, `plan.md`). Si plan y topografía
  declaran datums distintos → `E_DATUM`: la app no convierte. Pregunta al usuario y convierte en
  origen (no en el JSON a mano) o pide la entrega en el mismo datum.
- Entre **superficies** (`--superficie`) la app no rechaza: una superficie en otro datum que las
  demás entra con `W_DATUM_SUPERFICIES` (RD-T1). Redes no convierte entre datums (D29): no
  presentes como comparables cotas de superficies en datums distintos; pregunta al usuario.

## 6. Preguntar (agrupa todo en un mensaje, con tu propuesta)

- Orden de columnas si E y N no se distinguen (§3.1) o la cabecera no cuadra con los valores.
- CRS y datum vertical si no constan.
- La tabla de códigos: cada código encontrado, su número de puntos y la clase propuesta; los
  códigos desconocidos.
- Cómo encadena la libreta (consecutivos, sufijos, `INI`/`FIN`, cadenas).
- Qué es el contorno y qué edificaciones son huecos.
- Coincidentes con distinta cota, puntos sin cota, líneas que se cruzan.
- Si la malla y el levantamiento están en el mismo datum.
- Con curvas de nivel: lo de `curvas.md` §5 (intervalo, curvas sin cota, maestras e
  intermedias, cotas sueltas, `--sin-terrazas`).

## 7. Ejemplo trabajado

`crates/redes-core/tests/fixtures/topografia_quebrada.pnezd.txt` (137 puntos, PNEZD: número,
norte, este, cota, descripción) → `topografia_quebrada.topografia.json`. Se comprueba en
`crates/redes-core/tests/topografia.rs` y con el binario en `crates/redes-cli/tests/topografia.rs`.

| Fila del origen | Lectura |
|---|---|
| `1,9796005.000,760005.000,2503.700,TN` | N = 9 796 005 (7 cifras → norte, hemisferio sur), E = 760 005, Z = 2503,70; `TN` → `terreno` |
| `81,9796002.000,760050.000,2497.040,QDA` … `85` | cinco `QDA` seguidos → una línea `quiebre` «QDA» (fondo de la quebrada) |
| `86`…`94` `ORI1`, `95`…`103` `ORI2` | dos márgenes, una línea cada una |
| `104`…`112` `BV1`, `113`…`121` `BV2` | los dos bordes de la vía |
| `122`…`129` `LIM` | contorno en orden; tiene una muesca al este (sin medida dentro) |
| `130`…`133` `EDI CASA` | `excluido` + un hueco con sus cuatro esquinas |
| `134 ARB`, `135 POSTE`, `136 BM-1`, `137 PZ EXIST` | `excluido` (descripción íntegra) |

CRS: el usuario confirmó `EPSG:32717`; datum: la libreta no lo dice → `no_declarado`.

Con el `importar terreno` antiguo esta misma fila entraba como E = 1, N = 9 796 005, Z = 760 005:
por eso ese comando ya no existe y la topografía solo entra por este contrato.

## 8. Informe al usuario

- origen, orden de columnas, CRS y datum (y quién los confirmó);
- puntos por código y por clase; códigos que se preguntaron y qué se decidió;
- líneas de quiebre (cuántas, de qué códigos), contorno sí/no, huecos;
- puntos que no entraron y por qué (sin cota, coincidentes);
- avisos de la CLI (`detalle` de `importar topografia`);
- con varias superficies: cuál entró en cada una, cuál es la de referencia y qué se agregó;
- la calidad del levantamiento (§8.1), con las ubicaciones;
- la vista generada.

### 8.1 Calidad del levantamiento (`calidad` y `W_TOPO_*`, F21-04)

`importar topografia` (y `reimportar` si el plan trae `terreno`) devuelve en `data.calidad`
los umbrales usados y cada comprobación con su `total` y las 10 primeras `ubicaciones` (E, N,
cota, `valor` y `puntos`: los números del origen), y un aviso `W_TOPO_*` por cada una que
encontró algo, con la misma lista en `details`. **Son avisos: la topografía ya se importó tal
cual (`ok: true`) y Redes no corrige, rellena, suaviza ni reclasifica nada (D4).** Tú tampoco:
muéstraselos al usuario con sus coordenadas y pregúntale.

| Aviso | Qué mira (umbral por omisión) | Qué preguntar |
|---|---|---|
| `W_TOPO_DUPLICADOS` | puntos con la planta y la cota de otro (1 mm): entran una vez | ¿se tomó dos veces el mismo punto o se copió una fila? Si es un error, que se quite en el origen |
| `W_TOPO_CASI_COINCIDENTES` | dos vértices a menos de `--tolerancia-planta` (5 cm) con cotas distintas (> 1 mm); `valor` es la distancia y `dz_m` la diferencia | ¿es una cara vertical (muro, bordillo, cuneta) que debería ir como línea de quiebre, o el mismo punto medido dos veces con otra cota? Cuál vale lo decide el usuario |
| `W_TOPO_TRIANGULOS_LARGOS` | triángulos con un lado de más de `--lado-max` (50 m): **zona con pocos puntos**; `valor` es el lado | ¿la zona no se midió (quebrada, propiedad cerrada) o falta una parte del archivo? Ahí la cota es una interpolación larga: si la red pasa por ahí, conviene medir más |
| `W_TOPO_ESPIGAS` | vértices por encima (`valor` > 0) o por debajo (< 0) de **todos** sus vecinos por más de `--espiga` (2 m) | ¿altura de jalón, cota mal digitada, o algo real (un poste, un pozo que no debía ser `terreno`, una cima)? Si es un objeto, la clase es `excluido` (§4.1) |
| `W_TOPO_QUIEBRE_FUERA` | un tramo de línea de quiebre sin superficie debajo (fuera del contorno o en un hueco): ahí no cuenta | ¿el contorno es el correcto o la línea es de otro levantamiento? |
| `W_TOPO_ZONAS_SIN_PUNTOS` | celdas de `--celda-densidad` (100 m = 1 ha) con el centro sobre la superficie y ningún vértice; `densidad` da además mín., mediana y máx. en puntos/ha | igual que los triángulos largos |
| `W_TOPO_TERRAZAS` | triángulos **planos**: sus tres vértices con la misma cota (a 1 mm); `valor` es el área, los más grandes primero. Con curvas de nivel son **terrazas falsas**: tres puntos de una misma curva en un codo, donde el terreno no es llano (F21-08) | ¿el terreno ahí es llano (plataforma, laguna) o es el codo de una curva? Si es el codo, ofrece `--sin-terrazas` (`curvas.md` §4); en una cima o un fondo sin cota, pregunta si el origen trae la cota puntual |

Los umbrales son una **convención de revisión, no una norma**: si el usuario trabaja con otra
escala (un levantamiento 1:500 en ciudad, un MDT de 30 m en campo), repite con los suyos
(`--lado-max 20`, `--espiga 1`…). Un MDT en rejilla tiene triángulos del tamaño de su celda
por diseño: con `celda_m` 30 los lados llegan a 42 m. En la app, **Terreno → Densidad del
levantamiento** marca las mismas zonas sobre el terreno con el lado máximo que elija el usuario.
