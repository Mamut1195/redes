# Reactor biológico (`saneamiento.reactor` · todos los subtipos) y filtro percolador

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.reactor` | `uasb` (RAFA, reactor anaerobio de flujo ascendente) | `tools/blender/build_plant_uasb.receta.json` | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-07) |
| `saneamiento.reactor` | `lodos_activos`, `aireacion_extendida`, `sbr`, `mbbr` | sin receta | sin fuente leída en esta ronda |
| — | filtro percolador | desde el 09/12 es la familia `saneamiento.filtro_percolador` (D87 e), con su ficha [`saneamiento.filtro_percolador`](saneamiento.filtro_percolador.md) y la receta `build_plant_trickling_filter` (F20-07b paso 4); §1–§4 de esta ficha quedan como antecedente | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (§1–§4 solamente) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula
> cargas orgánicas, velocidades ni tiempos de retención (D4). Método: [LEEME](LEEME.md). Fuentes
> leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Colombia (RAS 2000 Título E, derogado; el Título E de 2021 ya no trae
> geometría) y Perú (RNE OS.090). **Faltan** Ecuador (CPE INEN 5), México (MAPAS de reactores
> anaerobios y de filtros percoladores: no localizados) y **cualquier fabricante** de separadores
> trifásicos, canaletas o medio plástico de filtro.
>
> **RAS 2000 Título E (consejo, 01/12, ratificado por el usuario el 09/12):** se cita rotulado «derogado», junto
> a los documentos vigentes, la Resolución 0330 de 2017 y el Título E de 2021 (no leídos para esta
> ficha). Sus cifras de geometría son **referencia histórica**, no norma colombiana vigente; el Título
> E de 2021 no se cita nunca para geometría.

## 1. Qué es

- **`uasb`:** tanque cubierto donde el agua entra por el fondo, sube a través de un manto de lodo
  anaerobio y sale por canaletas; arriba, campanas en V invertida (separador gas–líquido–sólido)
  recogen el biogás y devuelven el lodo [R1 E.4.7.7, pp. E.80–82]; [R2 5.6.3.4, pp. 57–58].
- **Filtro percolador:** lecho de piedra o de medio plástico sobre drenes, regado desde arriba por
  brazos distribuidores; cilíndrico o rectangular [R1 E.4.6.3, pp. E.68–73]; [R2 5.5.4, pp. 51–52].

## 2. Cuándo se usa y cuándo no

- **`uasb`:** el RAS y la OS.090 lo tratan como reactor anaerobio para aguas domésticas, en módulos:
  la OS.090 recomienda ≤ 400 m³ y nunca más de 1500 m³; el RAS, ≤ 500 m³ [R2 5.6.3.4, p. 58];
  [R1 E.4.7.7.5, p. E.82].
- **No es `uasb`:** el filtro anaerobio de flujo ascendente tras un séptico es
  `saneamiento.sedimentador` · `septico_con_filtro`.
- **Cómo lo distingue el agente de ingesta:** «UASB», «RAFA», «reactor anaerobio de flujo
  ascendente», campanas de gas en el corte → `uasb`. «Filtro percolador», «biofiltro», brazos
  giratorios → `saneamiento.filtro_percolador` (familia propia desde el 09/12, D87 e; consejo del
  01/12), no un subtipo de `saneamiento.reactor`.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa y muros (`losa_fondo`, `muros`) | sin material en las fuentes leídas | el reactor va cubierto | [R1 E.4.7.7.3, p. E.81] |
| Separador GLS (`separadores`) | sin material en las fuentes leídas | — | [R1 E.4.7.7.3, p. E.81] |
| Canaletas de efluente (`canaletas`) | sin material en las fuentes leídas | — | — |
| Tubos de alimentación (`entradas`) | sin material en las fuentes leídas | — | [R1 E.4.7.7.4, p. E.81] |
| Medio del filtro percolador | piedra de 25–75 mm o de 10–12 cm; medio plástico | — | [R2 5.5.4.7, p. 52] |

## 4. Rangos habituales

**UASB**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Altura | el RAS dice zona de reacción de 4,0–5,0 m y de sedimentación de 1,5–2,0 m, con borde libre de 40 cm; la OS.090, reactor de 3–5 m (domésticas) o 5–7 m (alta carga) y sedimentador de 1,5 m | [R1 E.4.7.7.2, p. E.80]; [R2 5.6.3.4, pp. 57–58] |
| Paredes del separador | 50–60° (el RAS imprime «°C», errata); la OS.090 dice 50–60° | [R1 E.4.7.7.3, p. E.81]; [R2 5.6.3.4, p. 57] |
| Traslape de pantallas | el RAS dice 10–20 cm; la OS.090, ranura de 0,15–0,20 m y traslape horizontal de 0,15–0,20 m | [R1 E.4.7.7.3, p. E.81]; [R2 5.6.3.4, p. 57] |
| Colector de gas | el RAS dice 1,5–2 m de alto; aberturas del 15–20 % del área del reactor; pantalla de natas de 20 cm | [R1 E.4.7.7.3, p. E.81] |
| Altura de la salida de la alimentación | el RAS dice «a unos 20 cm del fondo»; la OS.090, a 0,20 m de la base | [R1 E.4.7.7.4, p. E.81]; [R2 5.6.3.4, p. 58] |
| Área por punto de alimentación | la OS.090 dice 0,5–2 m² (domésticas); el RAS, de 0,5–1 a más de 2 m² según lodo y carga (tabla E.4.27) | [R2 5.6.3.4, p. 58]; [R1 tabla E.4.27, p. E.82] |

**Filtro percolador**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Profundidad del lecho | la OS.090 dice 1,5–3,0 m (baja carga), 1,0–2,0 m (alta carga), hasta 12 m con medio plástico; el RAS, lecho de piedra de 90–180 cm | [R2 5.5.4.3, p. 51]; [R1 E.4.6.3.4, p. E.69] |
| Fondo y drenes | la OS.090 dice pendiente del 1–2 %, canales llenos al 50 % y falso fondo con ≥ 15 % de orificios; el RAS, drenes de bloques ranurados con entradas ≥ 15 % del área | [R2 5.5.4.9–10, p. 52]; [R1 E.4.6.3.11, p. E.73] |
| Ventilación | la OS.090 dice pozos de 1 m² por cada 250 m² | [R2 5.5.4.10, p. 52] |
| Brazos | el RAS dice ≥ 15 cm libres bajo los brazos | [R1 E.4.6.3.4, p. E.69] |

**El diseñador lo declara; la app no lo usa:** velocidad ascensional (OS.090, 1,0 m/h), paso por las
aberturas (5 m³/m²·h), carga orgánica, tiempo de retención, producción de biogás [R2 5.6.3.4,
pp. 57–58]; [R1 E.4.7.7, pp. E.80–82].

## 5. Cómo se construye

UASB: reactor cubierto [R1 E.4.7.7.3, p. E.81]; tuberías de alimentación bajando desde un
repartidor hasta 0,20 m de la base [R2 5.6.3.4, p. 58]. Filtro percolador: la piedra se coloca a
mano en los primeros 30 cm sobre los drenes [R1 E.4.6.3.3.2, p. E.69].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho, altura útil, tirante | `largo`, `ancho`, `altura_util`, `tirante` | sí | sin pieza |
| Cámaras y puntos de alimentación | `numero_camaras`, `numero_difusores` | sí | sin pieza |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Altura de la salida de la alimentación | `altura_alimentacion` (nuevo, F20-07) | no | 0,20 m con su fuente (RAS, OS.090) |
| Geometría del separador (inclinación, traslape, número de campanas) | **no existe** | — | forma en ámbar (ticket P2) |

## 7. Medidas de la receta: clase y origen

**`build_plant_uasb`**:

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `height_m`, `water_depth_m`, `chamber_count`, `inlet_count`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `inlet_clearance_m` | atributo opcional `altura_alimentacion` (F20-07) | adaptable al sitio | sin el dato, 0,20 m **con fuente** (no ámbar) | **sí** | [R1 E.4.7.7.4, p. E.81]; [R2 5.6.3.4, p. 58] |
| `hoods_per_chamber`, `hood_width_m`, `hood_height_m`, `hood_top_below_water_m` | forma | adaptable al sitio | 2 campanas de 1,6 × 1,0 m a 0,30 m bajo el agua, **sin fuente** (ámbar) | las paredes salen a ≈ 51° (dentro de 50–60°), pero el colector del RAS mide 1,5–2 m de alto: el valor no viene de una fuente | [R1 E.4.7.7.3]; [R2 5.6.3.4] |
| `hood_plate_m`, `launder_width_m`, `launder_depth_m`, `launder_plate_m`, `inlet_wall_offset_m`, `floor_thickness_m` | forma | adaptable al sitio o del fabricante | **sin fuente** (ámbar) | sin fuente | — |
| `inlet_dn_mm` | forma | forma de catálogo | 100 mm, **sin fuente** (ámbar) | sin fuente | — |
| `hood_material`, `launder_material`, `inlet_material` | `sin_dato` (F20-07; antes fibra de vidrio, acero inoxidable y PVC) | forma de catálogo | `—` | ninguna fuente leída da el material | — |
| `segments` | `dibujo` | resolución de la malla | 16 | — | — |

**Despiece** (D24): `losa_fondo`, `muros` (volumen); `separadores`, `canaletas`, `entradas` en piezas,
con material `—`.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | ~~El filtro percolador no está en el registro~~ **hecho 09/12** (F20-07b paso 4, aprobado por el usuario el 09/12) | [R1 E.4.6.3]; [R2 5.5.4] | familia `saneamiento.filtro_percolador` con receta `build_plant_trickling_filter` (lecho, falso fondo de bloques, canal central y brazos; los pozos de ventilación quedan como ticket de su ficha) |
| P2 | El separador no tiene la geometría de las normas (colector de 1,5–2 m, traslape de deflectores, ranura). **Discrepancia visible:** el RAS da un colector de gas de 1,5–2 m de alto y la receta dibuja campanas de ≈ 1 m (`hood_height_m`, en ámbar); no se corrige, se deja a la vista | [R1 E.4.7.7.3]; [R2 5.6.3.4] | atributos opcionales `inclinacion_separador`, `traslape_separador` y `altura_colector`; deflectores bajo la ranura |
| P3 | El reactor va cubierto y la receta lo dibuja abierto | [R1 E.4.7.7.3] | losa o cubierta con salida de gas (`diametro_salida_gas`) |
| P4 | Material de separadores, canaletas y entradas | — | dato del producto |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS 2000, Título E «Tratamiento de aguas residuales» | Ministerio de Desarrollo Económico, Colombia (hoy MinVivienda) | 2000 (derogado por la Resolución 0330 de 2017 y el Título E de 2021) | E.4.6.3, E.4.7.7 (pp. E.68–E.82) | https://minvivienda.gov.co/sites/default/files/documentos/010710_ras_titulo_e_.pdf |
| R2 | Norma OS.090 «Plantas de tratamiento de aguas residuales» (RNE) | Ministerio de Vivienda, Perú; copia de la Gerencia Regional de Salud de Arequipa | sin fecha en la copia (**sin verificar** 2006 o 2009) | 5.5.4 y 5.6.3.4 (pp. 51–52, 57–58) | https://www.saludarequipa.gob.pe/desa/archivos/Normas_Legales/saneamiento/OS.090.pdf |

**Fuentes pendientes:** MAPAS (reactores anaerobios de flujo ascendente, filtros percoladores: no
localizados); CPE INEN 5; fabricantes de separadores y de medio plástico.
