# Contrato `redes.plan/1`

Derivado de `crates/redes-core/src/ingest.rs` (`Plan`, `PlanProyecto`, `PlanObjeto`, `PlanDato`,
`import_plan`). Si el código cambia, manda el código: vuelve a leerlo.

## 1. Estructura

```json
{
  "schema": "redes.plan/1",
  "proyecto": {
    "nombre": "Colector Av. Los Cedros",
    "crs": "EPSG:32717",
    "fuente_app": "SWMM 5.2",
    "fuente_archivo": "cedros.inp"
  },
  "terreno": [[760000.0, 9796000.0, 2512.34]],
  "objetos": [
    { "tipo": "nodo", "codigo": "J1", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 760000.0, "n": 9796000.0, "cota": 2510.50, "cota_terreno": 2512.90,
      "diametro": 1.2, "attrs": { "profundidad": 2.4 },
      "datos": { "profundidad_max": { "valor": 2.4, "unidad": "m", "fuente": "SWMM (cedros.inp)" } } },
    { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "subtipo": "colector_pluvial",
      "desde": "J1", "hasta": "J2", "diametro_mm": 600,
      "cota_solera_inicio": 2510.50, "cota_solera_fin": 2510.05,
      "vertices": [[760000.0, 9796000.0, 2510.50], [760080.0, 9795990.0, 2510.05]],
      "attrs": { "rugosidad_n": 0.013, "cota_clave": 2511.10, "cota_clave_fin": 2510.65 },
      "datos": { "longitud_origen": { "valor": 85.0, "unidad": "m", "fuente": "SWMM (cedros.inp)" } } }
  ]
}
```

## 2. Campos

### Raíz y `proyecto`

| Campo | Tipo | Si falta | Regla |
|---|---|---|---|
| `schema` | texto | `redes.plan/1` | exactamente `redes.plan/1` (D10); otra versión de `redes.plan/*` → `E_FMT_VERSION`; algo que no es un plan → `E_FMT_UNSUPPORTED`; si falta, se toma `/1` |
| `proyecto.nombre` | texto | **obligatorio** (puede ser `""`) | si no está vacío, renombra el proyecto |
| `proyecto.crs` | texto | **obligatorio** (vacío y sin `--crs` → `E_CRS`) | **Pregúntalo** si el origen no lo declara (`crs.md`). Código EPSG de la tabla (WGS 84/UTM `327NN`/`326NN`, SIRGAS 2000 `31977`…, MAGNA-SIRGAS `3116`…, PSAD56 `24877`…), cadena PROJ o WKT. Redes reproyecta al CRS del proyecto. Confundir hemisferios (`32617` frente a `32717`) desplaza 10 000 km: compruébalo con la magnitud del norte |
| `proyecto.transformacion` | texto | solo desde PSAD56 | transformación publicada que eligió el usuario: `EPSG:3990` (IGM Ecuador, 5 m), `EPSG:1206`… (`crs.md` §3). Sin ella, PSAD56 → `E_CRS`; donde no hace falta, también |
| `proyecto.epoca` | número | sin época | época de las coordenadas en año decimal (`2016.43`) si el origen la dice (marco SIRGAS-ECU, informe GNSS). Queda en `fuentes[].epoca`; otra época que otra entrega del proyecto → `W_EPOCA_DISTINTA` (entra, no se traslada). No la supongas (`crs.md` §1) |
| `proyecto.datum_vertical` | texto | `no_declarado` | datum de las cotas: `egm2008`, `egm96`, `elipsoidal`, `nivelacion_igm` o `no_declarado`. Si el proyecto ya tiene un terreno en otro datum declarado → `E_DATUM` (la app no convierte). Pregúntalo; no lo supongas (`topografia.md` §5) |
| `proyecto.fuente_app` | texto | `"plan"` | app y versión de origen (`"EPANET 2.2"`) |
| `proyecto.fuente_archivo` | texto | ruta del plan | nombre del archivo de origen, no del plan |
| `terreno` | `[[E,N,Z], …]` | sin terreno | puntos del TIN sin restricciones, en el CRS y el datum del plan (se reproyectan en planta al CRS del proyecto; la Z no cambia). Para un levantamiento con números, descripciones, quiebres o contorno usa `redes.topografia/1` (`topografia.md`) |
| `objetos` | lista | vacía | `nodo` y `arco`, en cualquier orden (los nodos se crean antes) |
| `zonas` | lista | sin zonas | grupos con nombre de tramos y accesorios a los que se asigna un catálogo del fabricante, que el plan puede nombrar (F20-00e, F20-00f). Ver §2.5 |

### `tipo: "nodo"`

| Campo | Tipo | Va a | Regla |
|---|---|---|---|
| `codigo` | texto | código | el del origen, tal cual. Vacío → el registro pone uno correlativo. **Único entre nodos y tramos** (D11): un tramo no puede llevar el código de un nodo ni al revés; si el origen los repite (p. ej. SWMM permite un nodo y un conducto `C1`), desambígualo y anótalo |
| `familia` | texto | familia | **obligatorio**; clave de `redes esquema` |
| `subtipo` | texto | subtipo | si falta, el primero del registro: **no lo dejes vacío**, pregunta |
| `e`, `n` | número | planta | **obligatorios**, en las unidades del CRS declarado: metros, o grados decimales con un CRS geográfico (`e` = longitud, `n` = latitud). Sin planta no hay nodo: se lista |
| `cota` | número | `z_invert` | **solera**: fondo interior del pozo o cota de fondo de la estructura (m) |
| `cota_terreno` | número | `z_terrain` | rasante/terreno en el punto (m). Sin él y con `terreno` en el plan, se toma del TIN (con aviso) |
| `cota_tapa` | número | `z_rim` | tapa del pozo (m). Si falta queda ausente: **no** se copia el terreno |
| `cota_eje` | número | `datos.cota_eje` | **redes a presión**: cota del eje del tubo en el nudo (`Elev` de EPANET). No es solera: solo ubica el nodo en altura cuando no hay otra cota; el nodo queda sin solera, tapa ni terreno (se dibuja plano) |
| `diametro` | número | `attrs.diametro_interior` | diámetro interior del **pozo en metros** (1.2), no en mm. > 20 m → aviso de unidad |
| `desde`, `hasta` | texto | enlace | **solo dispositivos de enlace** (bomba, válvula, vertedero): `codigo` de los nodos que une en el origen. Ver §2.1 |
| `attrs` | objeto | atributos | claves del registro de la familia; valores número, texto o booleano |
| `datos` | objeto | `Dato` | `{ "valor": número, "unidad": "m", "fuente": "App (archivo)" }`. **`unidad` y `fuente` son obligatorias** y no pueden ir vacías ni en blanco; un adimensional (coeficiente, conteo) lleva `"unidad": "-"`. Si falta una, todo el plan se rechaza con `E_FMT_CAMPO` (§3, trampa 8; D146). Una estructura puede traer aquí su implantación (`cota_implantacion`, `margen_implantacion`, `talud_corte`, `talud_relleno`), con unidad fija: §2.6 |
| `catalogo` | texto | asignación | archivo `redes.catalogo/1` de **este accesorio**, ruta relativa al plan (F20-00f). Ver §2.5 |
| `elemento` | objeto | `elemento` del nodo | `{ "ref": "oficial/valvulas/compuerta-bridada@1.0", "parametros": { "dn_mm": 150, "pn": 10 }, "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150" }`: el elemento de la biblioteca jerárquica que el origen dice para este nodo (docs/28 §8, F25-05). `ref` con la versión **exacta** `MAYOR.MENOR` (`@1` se rechaza en el plan); la capa es opcional (sin ella gana la más cercana). Solo `ref`, `parametros` y `fuente`. Escríbelo **solo si el origen nombra la pieza** (parte de Civil 3D, código del catálogo): nunca lo deduzcas de la familia. Si no está en ninguna capa, la importación sigue (`W_ELEMENTO_NO_ENCONTRADO`), el nodo se dibuja con su pieza de respaldo y `validar` lo informa. Un parámetro que contradice el nodo (`dn_mm` frente a `attrs.diametro_nominal`) no se corrige: es la discrepancia `elemento_parametro` |
| `attrs.taladrado` | texto | atributo | **norma y clase del taladrado de las bridas** de una válvula, junta de desmontaje o adaptador, como la escribe el origen (`"EN 1092-1 PN 10"`). Con él y el DN, `redes cantidades --grupo despiece` busca la brida en el catálogo o en la norma de bridas del usuario y cuenta los pernos de cada unión una vez (F24-25b); en un tramo bridado va en sus `attrs` igual. Solo si el origen lo dice; sin él la tornillería sale «—» y `validar` lo pide (`pieza_sin_especificacion`) |
| `extremo_libre` | `true` | `attrs.extremo_libre` | la pieza (válvula, accesorio, hidrante) **acaba una línea a propósito**: sus bocas sin tubo son del diseño y `redes validar` no las informa como `puerto_libre` (F20-12). Solo si el origen lo dice (tapón, válvula de fin de línea dibujada así); nunca para callar un hallazgo |

### `tipo: "arco"`

| Campo | Tipo | Va a | Regla |
|---|---|---|---|
| `codigo`, `familia`, `subtipo` | texto | — | igual que en nodos |
| `desde`, `hasta` | texto | extremos | **obligatorios**; `codigo` de nodos del mismo plan (o ya en el proyecto). Inexistente → descarte; iguales → `E_TOPO_SELF_LOOP` |
| `diametro_mm` | entero | `d_mm` | **diámetro nominal (DN)** en mm, entero. < 10 → aviso de unidad. Sin DN el tramo queda sin diámetro (nunca se pone uno) |
| `diametro_interior_mm` | número | `attrs.diametro_interior` | **diámetro interior (DI)** en mm, el que dan SWMM (`Geom1`) o EPANET (`Diam`). < 10 → aviso |
| `seccion` | texto | `attrs.seccion` | forma: un valor de la lista `seccion` de la familia (`redes esquema --familia X`, campo `valores`). Fuera de lista o familia sin `seccion` → descarte con la lista |
| `alto_m`, `ancho_m` | número | `datos.altura_seccion`, `datos.ancho_seccion` | alto y ancho interiores (m) de una sección no circular. No se convierten en DN |
| `cota_solera_inicio` | número | tramo | solera del tubo en `desde` (m). Manda sobre la del pozo (caídas, saltos) |
| `cota_solera_fin` | número | tramo | solera del tubo en `hasta` (m) |
| `referencia_z` | `"eje"`, `"solera"` o `"clave"` | `referencia_z` | a qué punto de la sección se refieren las Z del tramo (D27). **Obligatorio** en un tramo a presión con Z en `vertices`; sin él, línea a la cota declarada y `—` en lo que lo necesita. Si falta: `cota_solera_*` dicen solera; un tramo por gravedad, solera; un tramo a presión entre dos `cota_eje` sin Z propia, eje. Con `cota_solera_*` solo vale `"solera"` (otra → descarte). Nunca se convierte una referencia en otra |
| `vertices` | `[[E,N,Z], …]` o `[[E,N], …]` | trazado | ≥ 2 puntos, del inicio al fin. Con Z: Z en la referencia `referencia_z` en cada vértice. **Sin Z**: ver §2.2. Mezclar los dos → descarte. Con < 2 el trazado va recto de `cota_solera_*` (o la solera del pozo; en un tramo `eje`, la `cota_eje` de sus nodos) |
| `attrs` | objeto | atributos | `espesor_pared` (m), `cota_clave`, `cota_clave_fin`, `material`… (el DI va mejor en `diametro_interior_mm`) |
| `datos` | objeto | `Dato` | igual que en nodos |
| `catalogo` | texto | asignación | archivo `redes.catalogo/1` de **este tramo**, ruta relativa al plan (F20-00f). Ver §2.5 |

### 2.1 Dispositivos de enlace (bombas, válvulas, vertederos)

En SWMM y EPANET una bomba, una válvula o un vertedero es un **enlace** entre dos nodos; en Redes
es un **nodo**. Para que la red no quede cortada, el nodo declara `desde` y `hasta` con los
códigos del origen (`Node1`/`Node2`, `From`/`To`). Redes no crea tramos: la topología los ve
unidos. Si el propio dispositivo es un extremo (la cámara húmeda que representa a la bomba de
SWMM), declara solo el otro lado. Un código inexistente o el propio nodo → aviso, sin unir ese
lado. La unión viaja en el `.redes` y en el DXF de ida y vuelta (`REDES|1|E`).

```json
{ "tipo": "nodo", "codigo": "PRV1", "familia": "agua.valvula", "subtipo": "reduccion_presion",
  "e": 760420.0, "n": 9795300.0, "cota_eje": 2505.2, "desde": "N4", "hasta": "N5" }
```

No partas un tramo en dos para meter el dispositivo ni inventes tramos cortos que lo unan.

### 2.2 Vértices sin Z

Si el origen da la planta de los vértices pero no su cota (EPANET, un SIG 2D), escríbelos como
`[E,N]`. Redes interpola la Z **por longitud en planta** entre la solera del inicio y la del fin
(`cota_solera_inicio/fin`; si faltan, la del pozo del extremo). Los extremos siguen siendo dato;
la Z de los vértices intermedios se marca como derivada (`sin_dato: cota_vertices`, aviso). Si
falta la solera de algún extremo, el tramo queda sin cotas de dato (línea gris). No calcules tú
la Z de los vértices.

```json
{ "tipo": "arco", "codigo": "T1", "familia": "agua.tuberia", "subtipo": "impulsion",
  "desde": "NB", "hasta": "TQ1", "diametro_mm": 160,
  "vertices": [[759505.0, 9795005.0], [759800.0, 9795200.0], [760100.0, 9795450.0]] }
```

### 2.3 Secciones no circulares y diámetro interior

```json
{ "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "subtipo": "colector_pluvial",
  "desde": "J1", "hasta": "J2", "diametro_mm": 600, "diametro_interior_mm": 600.0 },
{ "tipo": "arco", "codigo": "G-5", "familia": "saneamiento.tuberia", "subtipo": "colector_sanitario",
  "desde": "MH4", "hasta": "OUT1", "seccion": "ovoide", "alto_m": 0.6096 }
```

`G-5` no lleva `diametro_mm`: un ovoide no tiene DN y Redes no le pone uno.

### 2.4 Unidades (siempre las mismas)

| Magnitud | Unidad | Campos |
|---|---|---|
| Coordenadas, cotas, longitudes | m | `e`, `n`, `cota*`, `vertices`, `alto_m`, `ancho_m` |
| Diámetro de un **nodo** (pozo, estructura) | **m** | `diametro` |
| Diámetro de un **tubo** (DN y DI) | **mm** | `diametro_mm`, `diametro_interior_mm`, `attrs.diametro_interior` del arco |
| Caudal / presión | L/s / m.c.a. | atributos y `datos` |

La CLI **avisa** (no corrige) lo que parece otra unidad: `diametro` de nodo > 20 m, DN o DI de tubo
< 10 mm, `alto_m`/`ancho_m` > 20 m. Si sale el aviso, revisa la conversión; no lo ignores.

### 2.5 Zonas y catálogo nombrado en el plan (F20-00e, F20-00f)

No todos los tramos de una red llevan el mismo material ni el mismo fabricante. Si la entrega lo
dice (un sector en PEAD, un barrio con otro fabricante), declara la zona en el plan y **nombra su
catálogo** en `catalogos` (o asígnalo luego con `redes importar catalogo --red agua --zona
"<nombre>"`: da el mismo proyecto). Un tramo o accesorio suelto nombra el suyo con `catalogo` (o
`--tramos TB-07,AX-03` después; no hace falta zona). La app nunca deduce la zona ni el catálogo:
sale de la entrega o del ingeniero. Las rutas son **relativas al archivo del plan**.

```json
"zonas": [
  { "nombre": "Sector PEAD", "codigos": ["TB-07", "TB-08", "AX-03"],
    "catalogos": [{ "archivo": "catalogos/pead.catalogo.json", "red": "agua" }] },
  { "nombre": "Barrio Alto", "poligono": [[760100.0, 9795900.0], [760400.0, 9795900.0], [760400.0, 9796200.0]] }
],
"objetos": [
  { "tipo": "arco", "codigo": "TB-09", "familia": "agua.tuberia", "desde": "N8", "hasta": "N9",
    "diametro_mm": 110, "attrs": { "material": "PVC" }, "catalogo": "catalogos/pvc2.catalogo.json" }
]
```

`catalogos` de una zona: lista de `{ "archivo", "red" }` (`red`: `agua` o `saneamiento`; se dice,
no se adivina por el material; una zona puede tener uno por red y material). El `catalogo` de un
tramo o accesorio toma la red de su familia o de sus tramos. Importar el plan importa y asigna
esos catálogos con **las mismas reglas y errores** que `importar catalogo --zona/--tramos`: los
objetos que nombran el mismo archivo en la misma red comparten asignación, como `--tramos A,B`.
Un archivo que falta o no valida, o un tramo con otro material que su catálogo, hace fallar
**todo** el plan con el código del catálogo (`E_IO_NOT_FOUND`, `E_CATALOGO_*`, `E_FMT_*`) y no se
importa nada: corrígelo en la traducción o pregunta, no quites el catálogo para que pase.

| Campo | Tipo | Regla |
|---|---|---|
| `nombre` | texto | **obligatorio** y único en el plan; es el que se pasa a `--zona` |
| `codigos` | lista de texto | códigos de tramos y accesorios (un solo espacio de códigos, D11). Un código que no existe → aviso, no entra |
| `poligono` | `[[E,N], …]` | ≥ 3 vértices en el CRS del plan (grados con un CRS proyectado → `E_CRS`). Entra un tramo con **todo** su trazado dentro y un nodo con su planta dentro: un tramo que cruza el borde no es de la zona |

Una zona declara `codigos` **o** `poligono`, no los dos ni ninguno; sin nombre o repetida →
`E_ZONA` y no se importa nada. Una zona con el nombre de otra del proyecto la reemplaza (aviso).

Un tramo toma el catálogo **de su tramo** (`--tramos`), si no **el de su zona** (`--zona`) y si
no **el de su red y material**. En cada nivel el material del tramo (`attrs.material`) debe ser el
del catálogo; si un tramo está en dos zonas con catálogo del mismo material, la app no elige:
queda sin catálogo con el motivo. El inspector dice qué catálogo usa cada tramo y por qué nivel.
`redes validar` lo informa (`zona_catalogo_doble`), y también un tramo que cruza el borde de una
zona de polígono (`zona_borde`): si no era lo que quería la entrega, ajusta el polígono o declara
la zona por `codigos`. Las zonas viajan en el DXF propio y vuelven iguales.

### `datos` frente a `attrs`

- `attrs`: atributos del **registro de la familia** (lista con `redes esquema --familia X`). Se
  editan, se exportan y vuelven en la ida y vuelta.
- `datos`: números **del origen** con unidad y fuente que no son atributos (longitud declarada,
  caudal, demanda, desfases, nivel inicial…). La `fuente` es `"<App> (<archivo>)"`. Las dos son
  obligatorias en cada `dato`, de nodo y de tramo: un número sin unidad o sin fuente no entra
  (trampa 8). Un adimensional declara `"unidad": "-"`; no la dejes vacía.
- `datos.densidad` (t/m³ o kg/m³): solo si el diseño la da para el material de la pieza (planos,
  memoria, ficha). Con ella y el volumen, `redes cantidades` da el peso citando esa fuente; sin
  ella el peso es `—`. No la pongas de una tabla genérica: Redes no tiene densidades propias (D26).
- Un número que no cabe en ninguno de los dos no se fuerza: se cita en el informe.

### 2.6 Implantación de una estructura (F23-01, D96)

Cuatro claves **opcionales** de `datos` de un **nodo** (una planta, un tanque, una caseta, la
bocatoma…), solo si el diseño las da. Cada una es un `Dato` con su fuente, y su unidad es fija:

| Clave | Unidad | Qué es |
|---|---|---|
| `cota_implantacion` | `m` | cota de la **plataforma** (explanación terminada) sobre la que se asienta la estructura, en el datum vertical del plan |
| `margen_implantacion` | `m` | ancho de la plataforma más allá de la huella de la estructura; ≥ 0 |
| `talud_corte` | `H/V` | talud de corte, horizontal por cada unidad vertical (`1.5` = 1,5H:1V); > 0 |
| `talud_relleno` | `H/V` | talud de relleno, igual; > 0 |

```json
{ "tipo": "nodo", "familia": "agua.sedimentador", "subtipo": "convencional", "codigo": "SD-001",
  "e": 757062.0, "n": 9779030.0, "cota": 3021.40, "cota_terreno": 3024.10, "cota_tapa": 3024.40,
  "datos": {
    "cota_implantacion": { "valor": 3024.10, "unidad": "m", "fuente": "Civil 3D (planta-ptap.dwg, plataforma P-2)" },
    "talud_corte":       { "valor": 1.0,     "unidad": "H/V", "fuente": "Civil 3D (planta-ptap.dwg, grading)" }
  } }
```

- Otra unidad (`ft`, `%`, `°`, `1:1`…), un margen negativo o un talud ≤ 0 → **todo el plan** se
  rechaza con `E_FMT_CAMPO`, nombrando el nodo y la clave (`nodo SD-001: datos.talud_relleno: …`).
  Redes no convierte: pasa el talud a H/V y la cota a metros tú, citando de dónde sale.
- En un **tramo** estas claves se descartan con un aviso: solo un nodo se implanta.
- La cota de implantación **no** es la `cota_terreno` (rasante en el centro del nodo) ni la solera
  (`cota`): ver §4. Si el origen no la da, **no** la copies de la rasante ni la deduzcas; déjala
  sin dato (Redes informa la discrepancia del terreno en la huella, D96 d).
- Viaja en el `.redes` y en el DXF de ida y vuelta (`REDES_INFO`) como cualquier `datos`, y el
  inspector la muestra con su fuente.

## 3. Trampas del contrato (lee esto antes de escribir)

1. **Un campo desconocido rechaza el plan entero** con `E_FMT_CAMPO` (código 7): el mensaje dice
   el objeto (`objetos[3] (arco C1)`), el campo y el nombre válido más parecido (`«trazado»
   (¿quiso decir «vertices»?)`). Vale también para `proyecto` y para las claves de cada dato
   (`valor`, `unidad`, `fuente`). Corrige y repite; no se importa nada hasta que esté limpio.
2. **Nada se rellena** (F12-03): sin `cota_terreno` no hay terreno (salvo el TIN del plan, con
   aviso); sin `cota` no hay solera; sin `cota_tapa` no hay tapa; sin `diametro_mm` no hay DN; sin
   `subtipo`, el primero del registro (**no lo dejes vacío**, pregunta). Un nodo sin ninguna cota
   (ni `cota_eje`) se descarta. Todo lo ausente sale en `detalle_avisos`.
3. **Tapa y rasante**: `cota_tapa` es la tapa; `cota_terreno`, la rasante. Si el origen solo da
   una y es la tapa, ponla en `cota_tapa` (y en `cota_terreno` solo si el origen dice que coinciden).
4. **Unidades**: §2.4. Diámetro de nodo en m; de tubo en mm.
5. **Códigos repetidos** (también contra el proyecto abierto) → descarte. Importa en un proyecto
   nuevo; reimportar sobre el mismo duplica códigos.
6. Las **claves retiradas** no se admiten: un objeto con `agua.captacion:toma_rio` se descarta
   con `subtipo 'toma_rio' no existe en agua.captacion`. Escribe la clave nueva
   (`agua.bocatoma:barraje_fijo`; tabla completa en docs/20 §8.1).
7. **Atributos de lista** (`"tipo": "enum"`): `redes esquema --familia X` da sus valores
   admitidos en `valores`. Usa uno de ellos tal cual; si ninguno encaja, pregunta.
8. **Un `dato` sin unidad o sin fuente rechaza el plan entero** con `E_FMT_CAMPO` (código 7,
   D146): ausente, vacía o solo espacios cuenta como falta. El mensaje los lista todos, objeto y
   clave, y dice qué falta:
   `dato sin unidad o sin fuente (D146): nodo PZ-001: datos.caudal: falta «fuente»; tramo T-3: datos.longitud_origen: falta «unidad» y «fuente»`.
   Completa cada uno con lo que dice el origen (`"unidad": "-"` si es adimensional); si el origen
   no da la unidad, pregunta. No uses la fuente del plan ni una unidad supuesta para rellenar, y
   no borres el `dato` para que pase: si no se puede completar, va al informe como ausente.

## 4. Cotas: solera, clave, rasante, tapa y recubrimiento

| Nombre | Qué es | En el plan |
|---|---|---|
| **Solera** (invert, fondo, *cota de fondo*) | punto más bajo del **interior** del tubo o del pozo | nodo `cota`; tramo `cota_solera_inicio/fin` y Z de `vertices` |
| **Clave** (crown, *corona interior*) | punto más alto del interior del tubo: **clave = solera + DI** | tramo `attrs.cota_clave` (inicio) y `attrs.cota_clave_fin` |
| **Eje** de un tramo | centro del tubo | tramo `referencia_z: "eje"` con la Z en `vertices` (Civil 3D a presión) o la `cota_eje` de sus nodos (EPANET) |
| **Eje** de una red a presión | cota del nudo en EPANET (`Elev`), si el modelador la puso en el eje | nodo `cota_eje` (no `cota`) |
| **Rasante / terreno** | superficie del terreno o de la vía | nodo `cota_terreno`; tramo `attrs.cota_terreno` si el origen lo da |
| **Tapa** (rim) | cota de la tapa del pozo | nodo `cota_tapa` |
| **Implantación** (plataforma, *nivel de plataforma*, *cota de explanación*) | cota de la plataforma terminada sobre la que se asienta una estructura; la fija el diseño de la explanación | nodo `datos.cota_implantacion` (m), con `margen_implantacion`, `talud_corte` y `talud_relleno` si el diseño los da (§2.6) |
| **Profundidad del pozo** | tapa − solera | `attrs.profundidad` solo si el origen la declara |
| **Recubrimiento** | rasante − (clave + espesor de pared) = tierra sobre el tubo | `attrs.recubrimiento` (agua) o dato, **solo si el origen lo declara** |

Reglas:

- Una columna de **clave nunca se copia como solera**, ni se convierte: si el origen solo trae
  la clave del tramo, va como Z de `vertices` con `referencia_z: "clave"` (D27). Lo mismo con el
  eje: `referencia_z: "eje"`. Redes dibuja el tubo desde esa referencia con el DI o DN, y lo que
  necesita la solera (pendiente, recubrimiento, salto) sale `—` con el motivo.
- «Profundidad» no es «recubrimiento»: la primera mide hasta la solera, el segundo hasta el lomo
  exterior del tubo.
- Una cota que en el origen es **hidráulica** (nivel de agua, carga de un reservorio, cota de un
  nudo EPANET) no es terreno ni solera: va a `datos` con su nombre, salvo lo que dicen las
  referencias de formato.
- La **cota de implantación** no es la rasante (`cota_terreno`, el terreno en el centro del nodo)
  ni la solera, aunque a veces coincidan: va en `datos.cota_implantacion` solo si el diseño la
  declara, y nunca se copia de otra cota ni de la superficie del terreno existente.

## 5. Familias, subtipos y atributos válidos

```powershell
redes esquema --pretty > esquema.json          # todo: familias, comandos, códigos de error
redes esquema --familia saneamiento.pozo --pretty   # filtra por subcadena de la clave
redes capacidades                               # alias de `redes esquema` (sin filtro)
```

Por familia, `esquema` da: `clave`, `rol` (`node`, `link`, `device`, `support`), `geometria`,
`prefijo`, `atributos[]` (`clave`, `unidad`, `tipo`, `requerido` y, si es una lista, `valores`)
y `subtipos[]` (`clave`,
`requeridos`). Reglas:

- Familias con `rol: link` van como `arco`; las demás (`node`, `device`, `support`) como `nodo`.
- Un atributo `requerido` que el origen no trae **queda ausente**: se lista, no se rellena.
- No inventes claves de atributo: si el dato no tiene atributo, va a `datos`.
- Cada `attrs` va en la `unidad` que da `esquema`, sin convertir a otra: los tamaños de tubo
  (`diametro_nominal`, `dn_*`, y `diametro_interior`/`diametro_exterior` de un tubo) en **mm**;
  las medidas de las estructuras (el `diametro_interior` de un pozo, `largo`, `tirante`…) en **m**.
- Un atributo de lista se escribe con uno de sus `valores`. El que nombra la clase del objeto
  (`tipo_valvula`, `tipo_accesorio`, `tipo_tanque`…) lista los subtipos de la familia y lleva el
  mismo que `subtipo`; si no casa, la CLI avisa y lo importa tal cual (D71).

### Etapa constructiva (`attrs.etapa`, F19-03)

Todas las familias tienen el atributo común opcional `etapa` (texto, sin unidad; `esquema` lo da
en cada familia). Es la etapa de obra **que declara la entrega**:

```json
{ "tipo": "nodo", "codigo": "PZ-1", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "x": 0, "y": 0, "cota": 2510.0, "attrs": { "etapa": "Etapa 1 captación" } }
```

- Solo si el origen la dice (un campo de fase o etapa en Civil 3D, una columna del Excel, la
  memoria o el cronograma de obra). Escribe el nombre **tal cual** lo da el origen: dos objetos
  con el mismo texto son la misma etapa; `"Etapa 1"` y `"etapa 1"` serían dos.
- **No la deduzcas** (ni por red, ni por zona, ni por orden) y no la rellenes: un objeto sin
  `etapa` queda fuera de toda etapa. Redes no planifica.
- `redes exportar ifc` hace un `IfcGroup` por etapa con sus objetos, para armar el cronograma
  (`IfcWorkSchedule`/`IfcTask`) en Bonsai (D79). Sin etapas declaradas no hay grupos.
- La etapa es **texto o un entero** (`"Etapa 2"`, `2`; un `2.0` cuenta como `2`, D145). Otra cosa
  (un decimal con fracción como `3.5`, un booleano) no se lee como etapa: el objeto se exporta
  igual, fuera de todo grupo, y `exportar ifc` lo avisa con `W_IFC_ETAPA_ILEGIBLE` (código y valor
  leído en `data.resumen.etapa_ilegible`). Escríbela como texto si el origen la da así.
- Si el proyecto ya se importó sin etapas, añade `etapa` al plan e impórtalo en un proyecto nuevo
  (trampa 5: reimportar sobre el mismo duplica códigos).

## 6. Validar e importar

```powershell
redes proyecto nuevo --nombre prueba --crs EPSG:32717 --salida out\prueba.redes
redes -p out\prueba.redes --pretty --dry-run importar plan --archivo plan.json   # valida, no escribe
redes -p out\prueba.redes --pretty importar plan --archivo plan.json
redes -p out\prueba.redes objeto lista
redes -p out\prueba.redes vista --salida out\vista.svg
```

- `--dry-run` hace **toda** la validación y la importación en una copia en memoria y devuelve el
  mismo informe que la importación real (`nodos`, `arcos`, `detalle_descartes`,
  `detalle_avisos`, errores), con `dry_run: true` y `guardado: false`. El proyecto
  no se escribe. Úsalo siempre primero.
- Importar con descartes sigue siendo `ok:true`: **lee siempre** `detalle_descartes` y
  `detalle_avisos`.
- Errores de archivo (nada se importa): `E_FMT_PARSE` (JSON roto o campo obligatorio ausente,
  p. ej. `e` o `familia`), `E_FMT_CAMPO` (campo que no es del contrato), `E_FMT_UNSUPPORTED`
  (esquema), `E_CRS`, `E_IO_NOT_FOUND`.
- Motivos de descarte típicos: `familia desconocida`, `subtipo … no existe en …`, `código
  duplicado` (también entre un nodo y un tramo, D11), `extremo inexistente (A → B)`, `E_TOPO_SELF_LOOP`, `sin ninguna cota`,
  `seccion «x» no está en la lista`, vértices mezclados.

## 7. Ejemplos trabajados

`crates/redes-core/tests/fixtures/`: `swmm_si_cms`, `swmm_us_cfs`, `epanet_si_lps` y
`epanet_us_gpm` (`.inp` de origen y `.plan.json` resultante). La prueba
`crates/redes-core/tests/ingesta.rs` los importa. Cómo se leyó cada línea: `swmm.md` §6 y
`epanet.md` §6.
