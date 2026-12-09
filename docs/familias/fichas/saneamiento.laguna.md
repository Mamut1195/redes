# Laguna de estabilización (`saneamiento.laguna` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.laguna` | `facultativa` | `tools/blender/build_pond.receta.json` | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-07) |
| `saneamiento.laguna` | `anaerobia` | ídem (en la receta desde F20-07) | ídem |
| `saneamiento.laguna` | `maduracion` | ídem | ídem |
| `saneamiento.laguna` | `aerobia`, `lodos` | ídem | sin fuente propia leída (solo §2) |
| `saneamiento.laguna` | `aireada` | sin receta | ídem (solo la profundidad, §4) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula
> áreas, cargas ni periodos de retención, ni el movimiento de tierras de los diques (D4). Método:
> [LEEME](LEEME.md). Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Colombia (RAS 2000 Título E, derogado), Perú (RNE OS.090; guía OPS/CEPIS
> de Lima) y México (CONAGUA MAPAS libro 47, de operación). **Faltan** Ecuador (CPE INEN 5), el MAPAS
> de diseño de lagunas (no localizado) y **cualquier fabricante** de geomembranas.
>
> **RAS 2000 Título E (consejo, 01/12, ratificado por el usuario el 09/12):** se cita rotulado «derogado», junto
> a los documentos vigentes, la Resolución 0330 de 2017 y el Título E de 2021 (no leídos para esta
> ficha). Sus cifras de geometría son **referencia histórica**, no norma colombiana vigente; el Título
> E de 2021 no se cita nunca para geometría.

## 1. Qué es

Estanque de tierra con diques en talud, estructuras de entrada y de salida, donde el agua residual se
trata por bacterias y algas; se construyen en serie: anaerobia, facultativa y de maduración [R2
5.5.2, pp. 36–42]; [R3 cap. IV, pp. 23–30].

## 2. Cuándo se usa y cuándo no

- **Primarias en paralelo:** la guía OPS/CEPIS pide como mínimo 2 lagunas primarias en paralelo [R3
  cap. IV §1, p. 23].
- **Forma:** la OS.090 dice que las anaerobias y aireadas son cuadradas o algo rectangulares, y las
  facultativas alargadas, con L/A ≥ 2 [R2 5.5.2.6 b, p. 40].
- **Cómo lo distingue el agente de ingesta:** el plano o la memoria dicen «laguna anaerobia»,
  «facultativa», «de maduración» o «de pulimento». Si no lo dice, pregunta; la profundidad sola no
  basta (los rangos se solapan).

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Diques (`bordos`) | tierra compactada; esquinas redondeadas y berma ≥ 2,5 m | — | [R2 5.5.2.6 b, pp. 40–41] |
| Impermeabilización (`revestimiento`) | la decide el diseño; MAPAS trata la geomembrana en los taludes como caso habitual | arcilla, geomembrana | [R2 5.5.2.6 e, pp. 41–42]; [R5 §3.1] |
| Entrada y salida (`obras_entrada_salida`) | tubo con descarga visible sobre el dique, a 20–30 cm sobre el agua; Parshall o Palmer-Bowlus a la entrada y vertedero rectangular a la salida; mampostería en lagunas de hasta 1 ha | — | [R1 E.4.8.5.7, pp. E.92–93] |
| Pantalla de natas | antes de la salida de las primarias | — | [R2 5.5.2.6 b, p. 41] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Profundidad, anaerobia | el RAS y la OS.090 dicen 2,5–5 m | [R1 E.4.8.5.4, p. E.91]; [R2 5.5.2.2] |
| Profundidad, facultativa | el RAS dice 1,0–2,5 m más ≈ 0,3 m para lodos; la OS.090, más de 1,5 m más la altura de lodos de 5–10 años; la guía OPS/CEPIS, 1,5–2,5 m; MAPAS (operación), 1,5–2 m. La ficha no elige | [R1 E.4.8.7.3, pp. E.95–96]; [R2 5.5.2.4 f, p. 38]; [R3 cap. IV §4, p. 29]; [R5 §1.1.2] |
| Profundidad, maduración | el RAS y MAPAS dicen 0,9–1,5 m | [R1 E.4.8.8.3, p. E.96]; [R5 §1.1.3] |
| Profundidad, aireada | el RAS dice 3–5 m o 1–1,5 m según el tipo | [R1 tabla E.4.34, p. E.94] |
| Taludes | la OS.090 dice interiores de 1:1,5 a 1:2 y exteriores de 1:2 a 1:3 (V:H); la guía OPS/CEPIS, Zp de 1,5 a 3 | [R2 5.5.2.6 e, pp. 41–42]; [R3 cap. IV §4, pp. 29–30] |
| Borde libre | la OS.090 dice 0,5 m, o más si hay oleaje; la guía OPS/CEPIS, ≥ 0,5 m | [R2 5.5.2.6 c, p. 41]; [R3 cap. IV §4, p. 30] |
| Proporción | la OS.090 dice L/A ≥ 2 (facultativas); la guía OPS/CEPIS, L = 2 a 3 W | [R2 5.5.2.6 b, p. 40]; [R3 cap. IV §4, p. 30] |
| Berma | la OS.090 dice ≥ 2,5 m | [R2 5.5.2.6 b, p. 41] |

**El diseñador lo declara; la app no lo usa:** carga orgánica superficial y volumétrica, periodo de
retención, factor de dispersión (RAS tabla E.4.35), coliformes, acumulación de lodos [R1 E.4.8,
pp. E.89–96]; [R2 5.5.2, pp. 36–42].

## 5. Cómo se construye

Diques de tierra compactada con esquinas redondeadas; impermeabilización de fondo y taludes según el
diseño; sin válvulas ni compuertas de vaciado (la OS.090 recomienda sifones temporales) [R2 5.5.2.6
b–e, pp. 40–42]. El movimiento de tierras queda fuera de la app (D4).

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo y ancho en la corona interior, profundidad | `largo`, `ancho`, `profundidad` | sí | sin pieza |
| Talud interior (H:V), ancho de corona, celdas | `talud`, `ancho_corona`, `numero_celdas` | sí | sin pieza |
| Cota del agua (borde libre = corona − agua) | `cota_agua` | sí | sin pieza |
| Talud exterior, berma, impermeabilización, entradas y salidas | **no existen** | — | no se dibujan (tickets P1–P3) |

## 7. Medidas de la receta: clase y origen

**`build_pond`** (`facultativa`, `anaerobia`, `aerobia`, `maduracion`, `lodos`):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `depth_m`, `slope`, `crest_width_m`, `cell_count`, `water_rise_m`, `connections`, `subtype` | atributo, menos solera, conexiones, subtipo | dato del diseño | — | — | — |
| `bed_thickness_m` | `dibujo` (F20-07; antes forma sin fuente) | (dibujo) | 0,30 m: banda de terreno bajo el fondo para que el corte se lea macizo; no es obra y **no alimenta ninguna fila del despiece** (prueba `the_wastewater_units_have_no_invented_material_and_cite_the_inlet_height`) | — | — |
| talud exterior | no hay parámetro: la receta usa `slope` (el interior) | — | igual al talud interior | **discrepancia**: la OS.090 da exteriores de 1:2 a 1:3 e interiores de 1:1,5 a 1:2 (V:H); la receta los dibuja iguales (P1) | [R2 5.5.2.6 e] |
| `water_sheet_m` | `dibujo` | (dibujo) | 0,02 m: lámina de agua | — | — |

**Despiece** (D24): `bordos` y `agua` no se cuentan (movimiento de tierras y agua, D4);
`revestimiento` y `obras_entrada_salida` salen `—` con su motivo (el diseño no los trae).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El talud exterior se dibuja igual al interior (consejo, 01/12: P1) | [R2 5.5.2.6 e] | atributo opcional `talud_exterior`; sin él, el exterior sigue igual al interior y el inspector lo dice |
| P2 | Entrada y salida no se dibujan | [R1 E.4.8.5.7] | dibujar el tubo de llegada sobre el dique y el vertedero de salida cuando el diseño los declare |
| P3 | Pantalla de natas en las primarias | [R2 5.5.2.6 b] | componente opcional |
| P4 | `aireada` sin receta | [R1 tabla E.4.34] | la misma receta con aireadores (`numero_aireadores`) |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS 2000, Título E «Tratamiento de aguas residuales» | Ministerio de Desarrollo Económico, Colombia (hoy MinVivienda) | 2000 (derogado por la Resolución 0330 de 2017 y el Título E de 2021) | E.4.8.5–E.4.8.8 (pp. E.89–E.96) | https://minvivienda.gov.co/sites/default/files/documentos/010710_ras_titulo_e_.pdf |
| R2 | Norma OS.090 «Plantas de tratamiento de aguas residuales» (RNE) | Ministerio de Vivienda, Perú; copia de la Gerencia Regional de Salud de Arequipa | sin fecha en la copia (**sin verificar** 2006 o 2009) | 5.5.2 (pp. 36–42; la página de 5.5.2.2 **sin verificar**) | https://www.saludarequipa.gob.pe/desa/archivos/Normas_Legales/saneamiento/OS.090.pdf |
| R3 | Guía para el diseño de tanques sépticos, tanques Imhoff y lagunas de estabilización (OPS/CEPIS/05.163) | OPS/CEPIS/UNATSABAR, Lima | 2005 | cap. IV (pp. 23–30) | https://sswm.info/sites/default/files/reference_attachments/OPS%202005.%20Gu%C3%ADa%20para%20el%20dise%C3%B1o%20de%20tanques%20s%C3%A9pticos.pdf |
| R5 | MAPAS, libro 47: Operación y mantenimiento de PTAR municipales: lagunas de estabilización | CONAGUA, México | 2015 | §1.1 y §3.1 | https://sswm.info/sites/default/files/reference_attachments/CONAGUA%202015b.%20Manual%20Lagunas%20de%20Estabilizaci%C3%B3n%2047.pdf |

**Fuentes pendientes:** MAPAS de diseño de lagunas; CPE INEN 5; fabricantes de geomembrana.
