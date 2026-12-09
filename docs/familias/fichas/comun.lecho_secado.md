# Lecho de secado de lodos (`comun.lecho_secado`, en la PTAP y la PTAR)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.lecho_secado` | `arena_grava` | `tools/blender/build_plant_drying_bed.receta.json` | completa desde F20-07 (geometría con RAS 2000 Título E E.4.10.7 y OS.090 5.9.6); borrador, aprobado por el consejo como borrador (01/12) |
| `comun.lecho_secado` | demás subtipos | sin receta | ídem |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula
> volúmenes de lodo ni áreas (D4). Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026;
> referencias [R#] en §9 (las de [agua.floculador](agua.floculador.md)).
>
> **Fuentes:** el RAS Título C (Colombia), que trata el manejo de lodos de la PTAP pero no da la
> geometría del lecho; desde F20-07, la geometría sale de las normas de aguas residuales: RAS 2000
> Título E (Colombia, derogado), RNE OS.090 (Perú) y la guía OPS/CEPIS de Lima, que repite la OS.090.
> **Faltan** Ecuador, México y cualquier fuente de producto. Consejo del 01/12 sobre F20-07 (pendiente
> de ratificar): el RAS 2000 Título E va junto a los documentos vigentes (Resolución 0330 de 2017 y
> Título E de 2021, no leídos), su geometría es **referencia histórica** y el Título E de 2021 no se
> cita nunca para geometría.

## 1. Qué es

Celdas abiertas con capas de arena y grava sobre drenes, donde el lodo de sedimentadores y filtros
pierde agua por drenaje y evaporación antes de su disposición. El RAS lo llama «camas de secado» y lo
cuenta entre las técnicas de secado de lodos, junto al espesado, la filtración al vacío o a presión y
la centrifugación [R1 C.ML.2, pp. 314–315].

## 2. Cuándo se usa y cuándo no

- **Clima:** el RAS dice que «El uso de las camas de secado está limitada por el clima» [R1 C.ML.2,
  p. 315].
- **Cantidad de lodo:** los sedimentadores producen el 60–70 % de los sólidos y los filtros el
  30–40 %; el flujo de lodos de una planta no debe pasar, en promedio, del 5 % del caudal tratado
  [R1 C.4.2, p. 101; C.4.4, p. 105].
- **Cómo lo distingue el agente de ingesta:** «lecho de secado», «era de secado», «cama de secado».
  Si es de una PTAR, la familia es la misma (F20-07).

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa y muros (`losa_fondo`, `muros`) | sin material en las fuentes leídas | — | — |
| Grava y arena (`grava`, `arena`) | el RAS 2000 dice lecho de arena sobre grava; la OS.090 da una capa de grava y otra de arena (con su granulometría). El nombre del subtipo `arena_grava` **no** es la fuente (consejo del 01/12) | capa de ladrillos (OS.090) | [R2 E.4.10.7.3, p. E.114]; [R3 5.9.6.5, pp. 64–65] |
| Drenes (`drenes`) | sin material en las fuentes leídas | — | — |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Concentración de sólidos del lodo seco en camas de secado | el RAS dice 15–30 % (lodos de coagulación) y 50–70 % (lodos de cal) | [R1 tabla C.4.1, pp. 103–104] |
| Muros | el RAS dice borde libre de 0,5–0,9 m sobre la arena | [R2 E.4.10.7.2, p. E.113] |
| Grava | el RAS dice 200–460 mm de espesor y grano de 3–25 mm; la OS.090, capa de 0,20 m de 1,6–51 mm | [R2 E.4.10.7.3, p. E.114]; [R3 5.9.6.5, pp. 64–65] |
| Arena | el RAS dice 300–460 mm, tamaño efectivo 0,3–0,75 mm y coeficiente de uniformidad 3,5–4,0; la OS.090, tamaño efectivo 0,3–1,3 mm y coeficiente 2–5 | [R2 E.4.10.7.3, p. E.114]; [R3 5.9.6.5, pp. 64–65] |
| Drenes | el RAS dice ≥ 100 mm con pendiente ≥ 1 %, separados 2,5–6 m, con ≥ 150 mm de grava encima; la OS.090, drenes de 100 mm | [R2 E.4.10.7.3, p. E.114]; [R3 5.9.6.5, p. 65] |
| Capa de ladrillos (OS.090) | drenaje de 0,3 m con ladrillos de 15 cm y juntas de 2–3 cm rellenas de arena | [R3 5.9.6.5, p. 65] |
| Profundidad útil y ancho | la OS.090 dice profundidad útil total de 50–60 cm y ancho de 3–6 m (más de 10 m en instalaciones grandes) | [R3 5.9.6.5, p. 64] |
| Lodo aplicado | la OS.090 dice 20–40 cm | [R3 5.9.6.3, p. 64] |
| `pavimentado` | la OS.090 dice pendiente del 1,5 %, 5–15 m de ancho y 20–45 m de largo | [R3 5.9.6.5, p. 65] |

**El diseñador lo declara; la app no lo usa:** producción y concentración de lodos, área de secado,
ciclos de uso [R1 C.4, pp. 101–105].

## 5. Cómo se construye

De mampostería, concreto o tierra; cada lecho lleva una tubería de descarga con válvula y una loseta
de impacto donde cae el lodo [R3 5.9.6.5, pp. 64–65]; fondo sellado con membrana si hay riesgo para
el acuífero [R2 E.4.10.7.3, p. E.114].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho, altura de muros, celdas | `largo`, `ancho`, `altura_muro`, `numero_celdas` | sí | sin pieza |
| Espesores de arena y grava | `espesor_arena`, `espesor_grava` | sí | sin pieza |
| DN del dren | `diametro_dren` | sí | sin pieza |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |

## 7. Medidas de la receta: clase y origen

**`build_plant_drying_bed`**:

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `wall_height_m`, `cell_count`, `sand_depth_m`, `gravel_depth_m`, `drain_dn_mm`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `gravel_material`, `sand_material` | forma con `fuente` (RAS 2000 E.4.10.7.3 y OS.090 5.9.6.5; consejo del 01/12 sobre F20-06) | forma de catálogo | grava, arena | sí: las dos fuentes nombran las dos capas | [R2 E.4.10.7.3, p. E.114]; [R3 5.9.6.5, pp. 64–65] |
| `sand_depth_m`, `gravel_depth_m` en la cadena demo (LS-001) | atributo | dato del diseño | arena 0,30 m, grava 0,25 m | arena: sí (RAS 300–460 mm); grava: sí con el RAS (200–460 mm), no con la OS.090 (0,20 m). La ficha no elige | [R2 E.4.10.7.3]; [R3 5.9.6.5] |
| `drain_material` | `sin_dato` (F20-06; antes PVC) | forma de catálogo | `—` | sin fuente | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,20 m | sin fuente | — |
| `segments` | `dibujo` | resolución de la malla | 16 | — | — |

**Despiece** (D24): `losa_fondo`, `muros`, `grava`, `arena` (volumen); `drenes` (piezas, material
`—`).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La pendiente de los drenes (≥ 1 %) no se dibuja (losa y drenes planos) | [R2 E.4.10.7.3] | pendiente de los drenes como atributo opcional |
| P2 | Faltan la tubería de descarga con válvula y la loseta de impacto | [R3 5.9.6.5] | componentes opcionales con DN del diseño |
| P3 | La capa de ladrillos de la OS.090 no se dibuja | [R3 5.9.6.5] | capa opcional si el diseño la declara |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.4 (pp. 101–105) y ficha C.ML.2 (pp. 314–315) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |

| R2 | RAS 2000, Título E «Tratamiento de aguas residuales» | Ministerio de Desarrollo Económico, Colombia (hoy MinVivienda) | 2000 (derogado por la Resolución 0330 de 2017 y el Título E de 2021) | E.4.10.7 (pp. E.113–E.114) | https://minvivienda.gov.co/sites/default/files/documentos/010710_ras_titulo_e_.pdf |
| R3 | Norma OS.090 «Plantas de tratamiento de aguas residuales» (RNE) | Ministerio de Vivienda, Perú; copia de la Gerencia Regional de Salud de Arequipa | sin fecha en la copia (**sin verificar**) | 5.9.6 (pp. 64–65) | https://www.saludarequipa.gob.pe/desa/archivos/Normas_Legales/saneamiento/OS.090.pdf |

La guía OPS/CEPIS/05.163 (cap. III §4.5–4.6, pp. 19–20) repite los valores de la OS.090.

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9; MAPAS y CPE INEN 5.
