# Lecho de secado de lodos (`comun.lecho_secado`, en la PTAP)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.lecho_secado` | `arena_grava` | `tools/blender/build_plant_drying_bed.receta.json` | borrador, pendiente del consejo (F20-06); se completa con las fuentes de aguas residuales en F20-07 |
| `comun.lecho_secado` | demás subtipos | sin receta | ídem |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula
> volúmenes de lodo ni áreas (D4). Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026;
> referencias [R#] en §9 (las de [agua.floculador](agua.floculador.md)).
>
> **Fuentes:** solo el RAS Título C (Colombia), que trata el manejo de lodos de la PTAP pero **no da la
> geometría del lecho** (capas, drenes, muros). **Faltan Perú, Ecuador, México**, el manual OPS/CEPIS
> y las normas de aguas residuales (F20-07), donde el lecho de secado es más común. Sin fuente de
> producto.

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
| Grava y arena (`grava`, `arena`) | las nombra el subtipo `arena_grava` que declara el diseño | — | dato del diseño |
| Drenes (`drenes`) | sin material en las fuentes leídas | — | — |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Concentración de sólidos del lodo seco en camas de secado | el RAS dice 15–30 % (lodos de coagulación) y 50–70 % (lodos de cal) | [R1 tabla C.4.1, pp. 103–104] |
| Capas, espesores, drenes, número de celdas | sin fuente leída en esta ronda | — |

**El diseñador lo declara; la app no lo usa:** producción y concentración de lodos, área de secado,
ciclos de uso [R1 C.4, pp. 101–105].

## 5. Cómo se construye

Sin fuente leída en esta ronda (F20-07).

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
| `gravel_material`, `sand_material` | forma | dato del diseño (los nombra el subtipo) | grava, arena | sí: es el subtipo declarado | subtipo `arena_grava` |
| `drain_material` | `sin_dato` (F20-06; antes PVC) | forma de catálogo | `—` | sin fuente | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,20 m | sin fuente | — |
| `segments` | forma | resolución de la malla | 16 | — | — |

**Despiece** (D24): `losa_fondo`, `muros`, `grava`, `arena` (volumen); `drenes` (piezas, material
`—`).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La pendiente declarada del fondo no se dibuja (losa plana) | — | dibujarla cuando haya fuente (F20-07) |
| P2 | Geometría del lecho sin fuente | — | completar con las normas de aguas residuales en F20-07 |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.4 (pp. 101–105) y ficha C.ML.2 (pp. 314–315) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9 y las de aguas residuales
(F20-07).
