# Sedimentador de aguas residuales (`saneamiento.sedimentador` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.sedimentador` | `septico` (tanque séptico) | `tools/blender/build_plant_septic_tank.receta.json` (F20-07b, aprobado por el usuario el 09/12) | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-07) |
| `saneamiento.sedimentador` | `septico_con_filtro` (séptico con filtro anaerobio de flujo ascendente, FAFA) | `tools/blender/build_plant_septic_filter.receta.json` (F20-07b, aprobado por el usuario el 09/12; D87) | ídem |
| `saneamiento.sedimentador` | `imhoff` (tanque Imhoff) | `tools/blender/build_plant_imhoff_tank.receta.json` (F20-07b, aprobado por el usuario el 09/12; D87) | ídem |
| `saneamiento.sedimentador` | `secundario` | `tools/blender/build_plant_clarifier.receta.json` | ídem (solo §7: no se leyó fuente de su geometría) |
| `saneamiento.sedimentador` | `primario`, `espesador`, `lamela` | sin receta | sin fuente leída en esta ronda |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no calcula
> volúmenes, tiempos de retención ni cargas (D4). Método: [LEEME](LEEME.md). Fuentes leídas el
> 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Colombia (RAS 2000 Título E, derogado; el Título E de 2021 ya no trae
> geometría), Perú (RNE OS.090; la guía OPS/CEPIS de Lima, que dice tomar sus criterios del tanque
> séptico de la «Norma S090» y de las especificaciones de UNATSABAR de 2003). **No se leyó la IS.020**
> (Perú, tanques sépticos: gob.pe respondió 418), así que las cifras del séptico de la guía OPS/CEPIS
> van como «citado por» esa guía. **Faltan** Ecuador (CPE INEN 5), México (MAPAS de tanques sépticos
> e Imhoff) y **cualquier fabricante** de sépticos prefabricados (PEAD, PRFV).
>
> **RAS 2000 Título E (consejo, 01/12, ratificado por el usuario el 09/12):** se cita rotulado «derogado», junto
> a los documentos vigentes, la Resolución 0330 de 2017 y el Título E de 2021 (no leídos para esta
> ficha). Sus cifras de geometría son **referencia histórica**, no norma colombiana vigente; el Título
> E de 2021 no se cita nunca para geometría. **La IS.020 no se leyó**: ninguna cifra del séptico es de
> la norma peruana de tanques sépticos.

## 1. Qué es

- **`septico`:** tanque enterrado, de dos o más compartimentos en serie, donde el agua residual
  sedimenta y el lodo se digiere; entrada y salida por tees o pantallas, losa con registros [R3 cap.
  II §6, p. 9]. Puede ser de concreto, fibra de vidrio u otro material, rectangular o cilíndrico [R1
  E.3.4.1, p. E.30].
- **`septico_con_filtro`:** séptico seguido de un filtro anaerobio de flujo ascendente: lecho de
  piedra o grava con difusor en el fondo [R1 E.3.4.1, p. E.30; E.4.7.9, pp. E.85–86].
- **`imhoff`:** tanque profundo de dos pisos: arriba el sedimentador con fondo en V y ranura central,
  abajo el digestor de lodos en tolva, y a los lados la zona de espumas y gases [R2 5.4.2, pp. 29–30];
  [R3 cap. III §4, pp. 15–17].

## 2. Cuándo se usa y cuándo no

- **Imhoff:** el RAS lo da para 5000 habitantes o menos [R1 E.3.5.6, p. E.38]; la guía OPS/CEPIS dice
  que son estructuras profundas, de más de 6 m [R3 cap. III §3.2, p. 13].
- **Séptico:** la guía OPS/CEPIS lo da para viviendas y pequeñas comunidades sin alcantarillado; el
  RAS fija distancias de 1,5 m a construcciones y linderos, 3 m a árboles y redes de agua y 15 m a
  pozos y cuerpos de agua [R1 E.3.4.2, p. E.30].
- **Cómo lo distingue el agente de ingesta:** «tanque séptico», «fosa séptica» → `septico`; con
  «filtro anaerobio» o «FAFA» después → `septico_con_filtro`; «Imhoff», «tanque de doble cámara» con
  digestor debajo → `imhoff`. Si no se sabe, pregunta.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Cuerpo (séptico) | concreto, fibra de vidrio u otro material | rectangular o cilíndrico | [R1 E.3.4.1, p. E.30] |
| Tabique entre compartimentos (séptico) | sin material en las fuentes leídas | — | [R3 cap. II §7, p. 10] |
| Tees o pantallas de entrada y salida (séptico) | sin material en las fuentes leídas | tee o pantalla | [R3 cap. II §6, p. 9] |
| Losa con registros (séptico) | losas removibles y registros de 150 mm | — | [R3 cap. II §6, p. 9] |
| Medio del filtro anaerobio | piedra o grava de 4–7 cm | — | [R1 E.4.7.9.3, p. E.86] |
| Sedimentador, digestor y zona de espumas (Imhoff) | sin material en las fuentes leídas | rectangular o circular | [R1 E.3.5.6, p. E.38] |
| Tubería de lodos (Imhoff) | ≥ 200 mm; sin material leído | — | [R2 5.4.2.5, p. 30] |

## 4. Rangos habituales

**Tanque séptico**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Profundidad útil | el RAS la da por volumen útil: 1,2–2,2 m (hasta 6 m³), 1,5–2,5 m (6–10 m³), 1,8–2,8 m (más de 10 m³) | [R1 E.3.4.3.3, tabla E.3.3, p. E.31] |
| Medidas mínimas | el RAS dice diámetro de 1,10 m, largo interno de 0,80 m y relación 2:1 a 4:1 (el texto escribe «ancho/largo»; que sea largo/ancho está **sin verificar**: la ficha no corrige la fuente) | [R1 E.3.4.3.3, p. E.31] |
| Compartimentos | el RAS dice 2 en serie (rectangular) o 3 (cilíndrico); la guía OPS/CEPIS, hasta 4, cada uno de al menos 0,60 m de largo, con tabiques si pasa de 5 m³ | [R1 E.3.4.3.4, p. E.31]; [R3 cap. II §7, p. 10] |
| Reparto entre compartimentos | la guía OPS/CEPIS dice que, con ancho W, el primero mide 2W y el segundo W; el primero lleva el 50–60 % del volumen de sedimentación | [R3 cap. II §6–7, pp. 9–10] |
| Ancho y profundidad neta | la guía OPS/CEPIS dice ancho ≥ 0,60 m y profundidad neta ≥ 0,75 m; largo/ancho ≥ 2:1 y profundidad no mayor que el largo | [R3 cap. II §6, p. 9] |
| Entrada y salida | la guía OPS/CEPIS dice tuberías ≥ 100 mm, la salida 0,05 m más baja que la entrada; pantallas a 0,20–0,30 m de la pared | [R3 cap. II §6, p. 9] |
| Espacio libre bajo la losa | la guía OPS/CEPIS dice ≥ 300 mm entre la cara superior de las natas y la losa, y 0,05 m de luz de ventilación | [R3 cap. II §6, p. 9] |
| Pendiente del fondo | la guía OPS/CEPIS dice 2 % hacia la entrada | [R3 cap. II §6, p. 9] |

**Filtro anaerobio (FAFA)**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Altura | el RAS dice 0,6 ≤ H ≤ 1,80 m | [R1 E.4.7.9.2, p. E.85] |
| Planta | el RAS dice D ≤ 2H (circular); b ≤ L ≤ 3b y L ≤ 2H (rectangular) | [R1 E.4.7.9.2, p. E.85] |
| Medio | piedra o grava de 4–7 cm, que llena todo menos el 15 % superior; difusor en el fondo | [R1 E.4.7.9.3, p. E.86] |
| Salida | por encima de 1,5 m de diámetro, canaleta de bordes aserrados | [R1 E.4.7.9.3, p. E.86] |
| Filtro de grava tras el séptico | profundidad útil 1,80 m y diámetro ≥ 0,95 m | [R1 E.3.4.3.5.3, p. E.31] |

**Tanque Imhoff**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Fondo del sedimentador | la OS.090 dice V con lados a 50–60° sobre la horizontal; el RAS da una «pendiente de 1,25:1 a 1,75:1» sin decir cuál es la vertical. La ficha no elige | [R2 5.4.2.2 c, p. 29]; [R1 E.3.5.6.3, p. E.39] |
| Ranura central y traslape | la OS.090 dice ranura de 0,15–0,20 m y proyección horizontal de 0,15–0,20 m; el RAS, 15–30 cm las dos | [R2 5.4.2.2 d–e, p. 29]; [R1 E.3.5.6.3, p. E.39] |
| Borde libre | la OS.090 dice al menos 0,30 m (la guía OPS/CEPIS imprime «0,30 cm», errata) | [R2 5.4.2.2 f, p. 29]; [R3 cap. III §4, p. 15] |
| Tolva del digestor | la OS.090 dice tronco de pirámide con paredes a 15–30° sobre la horizontal; lodo como máximo 0,50 m bajo el fondo del sedimentador | [R2 5.4.2.3, p. 30] |
| Zona de espumas | la OS.090 dice espaciamiento libre ≥ 1,00 m y ≥ 30 % de la superficie; el RAS, ventilación del 15–30 % del total con abertura de 45–75 cm | [R2 5.4.2.4, p. 30]; [R1 E.3.5.6.3, p. E.39] |
| Tubería de lodos | la OS.090 dice ≥ 200 mm, 15 cm sobre el fondo y carga ≥ 1,80 m; el RAS, 200–300 mm | [R2 5.4.2.5, p. 30]; [R1 E.3.5.6.3, p. E.39] |
| Profundidad total | el RAS dice 7–10 m | [R1 E.3.5.6.3, p. E.39] |

**El diseñador lo declara; la app no lo usa:** periodo de retención, tasa de acumulación de lodos,
volúmenes de sedimentación, digestión y natas, carga superficial y del vertedero [R3 cap. II §5,
pp. 6–8; cap. III §4, pp. 15–17]; [R2 5.4.2, pp. 29–30].

## 5. Cómo se construye

Séptico: fondo con pendiente del 2 % hacia la entrada, tabiques entre compartimentos, tees o pantallas
de entrada y salida, losas removibles con registros de 150 mm [R3 cap. II §6, p. 9]. Imhoff: no se
leyó un procedimiento de obra.

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho, altura útil, tirante, cotas | `largo`, `ancho`, `altura_util`, `tirante`, `cota_fondo`, `cota_agua` | sí (cuando haya receta) | sin pieza |
| Compartimentos (séptico) o cámaras (Imhoff) | `numero_camaras` | sí | sin pieza |
| Altura del filtro (FAFA) | `altura_filtro` | sí (`septico_con_filtro`) | sin pieza |
| Largo del filtro (FAFA) | `largo_filtro` (F20-07b, D87) | sí, para la receta (`build_plant_septic_filter`) | sin pieza; el horneado nombra la clave |
| Volumen de digestión (Imhoff) | `volumen_digestion` | no: el diseñador lo declara; la app no lo usa (D4) | — |
| Inclinación del fondo del sedimentador y de la tolva, ranura y traslape (Imhoff) | `inclinacion_sedimentador`, `inclinacion_tolva` (°), `abertura_ranura`, `traslape_ranura` (m) (F20-07b, D87) | no | la receta dibuja 55°, 30°, 0,20 m y 0,20 m en ámbar (forma sin fuente: las fuentes dan rangos, no un valor) |
| Diámetro de la tubería de lodos (Imhoff) | `diametro_purga` | sí (la familia lo pide) | sin pieza |
| Diámetro de entrada y de salida (tees del séptico) | `diametro_entrada`, `diametro_salida` | no | la receta dibuja el tee de 110 mm en ámbar (forma sin fuente) |
| Tees, pantallas, registros del séptico | **no existen** como atributos: son forma de la receta `build_plant_septic_tank` (§7) | — | — |

## 7. Medidas de la receta: clase y origen

**`build_plant_septic_tank`** (`septico`, F20-07b, aprobado por el usuario el 09/12): `largo`, `ancho`, `altura_util`
(del fondo a la cara inferior de la losa), `tirante` (la solera de la salida), `numero_camaras`,
`espesor_pared` y `material` son del diseño; **solo dibuja dos compartimentos**, porque la única
fuente leída da el reparto de dos (2W y W): con otro `numero_camaras` la receta no hornea y lo dice.
La pendiente del 2 % hacia la entrada no se dibuja (fondo plano).

| Parámetro de la receta | `desde` | Clase | Valor de la receta | Fuente |
|---|---|---|---|---|
| `first_compartment_share` | forma | reparto de la guía | 0,6667 (2W de 3W) | [R3 cap. II §6–7, pp. 9–10] |
| `vent_gap_m` | forma | luz de ventilación bajo la losa (el tabique se detiene ahí) | 0,05 m | [R3 cap. II §6, p. 9] |
| `inlet_above_outlet_m` | forma | la entrada sobre la salida | 0,05 m | [R3 cap. II §6, p. 9] |
| `inspection_port_dn_mm` | forma | registros sobre los tees | 150 mm | [R3 cap. II §6, p. 9] |
| `inlet_dn_mm`, `outlet_dn_mm` | atributo opcional `diametro_entrada`, `diametro_salida` | dato del diseño; si falta, forma | 110 mm **sin fuente** (ámbar; la guía da «≥ 100 mm», un mínimo, no un valor) | — |
| `floor_thickness_m`, `cover_thickness_m`, `partition_thickness_m`, `partition_window_width_m`, `partition_window_height_m`, `partition_window_rise_m`, `tee_offset_m`, `tee_submergence_m`, `tee_rise_m`, `inspection_port_rise_m` | forma | adaptable al sitio | 0,20; 0,15; 0,15; 0,40; 0,30; 0,60; 0,25; 0,40; 0,15; 0,10 m, **sin fuente** (ámbar) | — |
| `tee_material`, `port_material` | `sin_dato` | — | `—` | ninguna fuente leída da el material |
| `segments` | `dibujo` | resolución de la malla | 16 | — |

**Despiece** (D24): `losa_fondo`, `muros`, `tabique`, `losa_cubierta` (volumen); `tees` (2) y
`registros` (2) en piezas, con material `—`. Piloto: `tools/blender/piloto/plant/build_plant_septic_tank.json`
(un séptico de ejemplo de 3,60 × 1,20 m, no de un proyecto).

**`build_plant_septic_filter`** (`septico_con_filtro`, FAFA, F20-07b, aprobado por el usuario el 09/12; D87):
el séptico de `build_plant_septic_tank` seguido de un muro y del filtro anaerobio de flujo
ascendente, en la misma caja. `largo` es el largo interior **de toda la unidad**; `largo_filtro`
(atributo nuevo) y `altura_filtro` son las del filtro; `numero_camaras` cuenta los compartimentos
**del séptico, sin el filtro**, y como en el séptico solo se dibujan dos (2W y W): con otro número la
receta no hornea y lo dice. Del séptico sale el efluente por su tee de salida, atraviesa el muro y
baja por una tubería hasta un difusor que corre por el fondo del filtro, porque el RAS dice que el
flujo entra al lecho por el fondo, a un «difusor» al que llega por un tubo o ducto dentro o fuera de la
unidad [R1 E.4.7.9.3, p. E.86]. El medio llena el filtro desde el fondo hasta el 85 % de
`altura_filtro` («cargados en su totalidad con elementos de anclaje, salvo el 15 % superior de su
profundidad total» [R1 E.4.7.9.3, p. E.86]); `altura_filtro` debe quedar bajo el agua (`tirante`).
La salida del filtro es la tubería del diseño (su ancla); la canaleta de bordes aserrados que el RAS
pide para filtros de más de 1,5 m de diámetro no se dibuja (la receta es rectangular). Las
proporciones «h = 0.10H» y «P = 0.15H» de E.4.7.9.2 (p. E.85–86) no se usan: la copia leída no trae
la figura que dice qué miden. El fondo es plano.

| Parámetro de la receta | `desde` | Clase | Valor de la receta | Fuente |
|---|---|---|---|---|
| `filter_length_m`, `filter_height_m` | atributo `largo_filtro`, `altura_filtro` | dato del diseño | — | — |
| `media_share` | forma | el medio llena el filtro salvo el 15 % superior | 0,85 | [R1 E.4.7.9.3, p. E.86] (derogado: referencia histórica) |
| `first_compartment_share`, `vent_gap_m`, `inlet_above_outlet_m`, `inspection_port_dn_mm` | forma | los del séptico | 0,6667; 0,05 m; 0,05 m; 150 mm | [R3 cap. II §6–7, pp. 9–10] |
| `inlet_dn_mm`, `outlet_dn_mm` | atributo opcional `diametro_entrada`, `diametro_salida` | dato del diseño; si falta, forma | 110 mm **sin fuente** (ámbar) | — |
| `filter_wall_thickness_m`, `feed_offset_m`, `diffuser_rise_m` y las demás formas del séptico | forma | adaptable al sitio | 0,15; 0,25; 0,10 m y las del séptico, **sin fuente** (ámbar) | — |
| `pipe_material`, `media_material`, `port_material` | `sin_dato` | — | `—` | el RAS recomienda piedra de 4–7 cm, pero admite otro medio que el ingeniero sustente [R1 E.4.7.9.3, p. E.86]: el material es del diseño |
| `segments` | `dibujo` | resolución de la malla | 16 | — |

**Despiece** (D24): `losa_fondo`, `muros`, `tabique`, `muro_filtro`, `losa_cubierta` y
`medio_filtrante` (volumen); `tees` (2), `alimentacion_filtro` (1: bajante y difusor) y `registros`
(2) en piezas, con material `—`. Piloto: `tools/blender/piloto/plant/build_plant_septic_filter.json`
(un FAFA de ejemplo de 5,40 × 1,20 m con filtro de 1,50 m de largo y alto, no de un proyecto).

**`build_plant_imhoff_tank`** (`imhoff`, F20-07b, aprobado por el usuario el 09/12; D87): tanque rectangular
abierto («El tanque imhoff típico es de forma rectangular» [R3 cap. III §4, p. 14]). `largo`,
`ancho`, `altura_util` (del fondo de la tolva, la `cota_fondo`, a la corona de los muros), `tirante`,
`diametro_purga` (la tubería de lodos), `espesor_pared` y `material` son del diseño. Dibuja **un solo
sedimentador** a lo largo del tanque, centrado: paredes verticales hasta 1 m bajo el agua y fondo en V
cuyos lados terminan en la ranura; un lado sigue bajo el otro, de modo que los gases del digestor no
suben al sedimentador [R2 5.4.2.2 c–d, p. 29]. A los dos lados queda la zona de espumas y debajo el
digestor, cuyo fondo es un tronco de pirámide invertido con la misma inclinación en sus cuatro paredes
[R2 5.4.2.3 d, p. 30]. La tubería de lodos toma 0,15 m sobre el fondo [R2 5.4.2.5 b, p. 30; R3 cap.
III §4.3, p. 17], sube por la pendiente de la tolva hasta la zona de espumas y por ella sale 0,30 m
sobre los muros. **La abertura de la ranura se mide en vertical** entre el labio del lado corto y el
lado que pasa por debajo; el traslape es la proyección horizontal de ese lado más allá del labio,
como la OS.090 [R2 5.4.2.2 d, p. 29]. No se usan `numero_camaras` (las fuentes no dicen qué cuenta en
un Imhoff: la OPS/CEPIS habla de tres compartimientos, sedimentación, digestión y natas [R3 cap. III
§4, p. 14]) ni `volumen_digestion` (D4). El borde libre es `altura_util − tirante`: la receta no lo
comprueba contra los 0,30 m de la OS.090 (D6). Sin losa: ninguna fuente leída da una cubierta.

| Parámetro de la receta | `desde` | Clase | Valor de la receta | Fuente |
|---|---|---|---|---|
| `settler_side_angle_deg` | atributo opcional `inclinacion_sedimentador` | dato del diseño; si falta, forma | 55° **sin fuente** (ámbar: la OS.090 da 50–60°, un rango [R2 5.4.2.2 c, p. 29]) | — |
| `slot_m` | atributo opcional `abertura_ranura` | ídem | 0,20 m **sin fuente** (la OS.090 da 0,15–0,20 m [R2 5.4.2.2 d, p. 29]) | — |
| `overlap_m` | atributo opcional `traslape_ranura` | ídem | 0,20 m **sin fuente** (la OS.090 da 0,15–0,20 m [R2 5.4.2.2 d, p. 29]) | — |
| `hopper_wall_angle_deg` | atributo opcional `inclinacion_tolva` | ídem | 30° **sin fuente** (la OS.090 da 15–30° [R2 5.4.2.3 d, p. 30]) | — |
| `sludge_intake_rise_m` | forma | toma de lodos sobre el fondo | 0,15 m | [R2 5.4.2.5 b, p. 30]; [R3 cap. III §4.3, p. 17] |
| `scum_gap_m` | forma | ancho de la zona de espumas a cada lado | 1,00 m **sin fuente** (ámbar: la OS.090 da «1,00 m como mínimo» [R2 5.4.2.4 a, p. 30], un mínimo, no un valor) | — |
| `floor_thickness_m`, `hopper_bottom_m`, `settler_wall_thickness_m`, `settler_wall_depth_m`, `sludge_pipe_rise_m` | forma | adaptable al sitio | 0,25; 0,50; 0,15; 1,00; 0,30 m, **sin fuente** (ámbar) | — |
| `pipe_material` | `sin_dato` | — | `—` | ninguna fuente leída da el material |
| `segments` | `dibujo` | resolución de la malla | 24 | — |

**Despiece** (D24): `tolva` (losa de fondo y tolva del digestor), `muros` y `sedimentador` (paredes y
fondo en V), en volumen; `purga_lodos` (1) en piezas, con material `—`. Piloto:
`tools/blender/piloto/plant/build_plant_imhoff_tank.json` (un Imhoff de ejemplo de 6,00 × 4,60 m y
7,50 m de altura útil, no de un proyecto).

**`build_plant_clarifier`** (`secundario`; no se leyó fuente de su geometría en esta ronda):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `inner_diameter_m`, `height_m`, `water_depth_m`, `drain_dn_mm`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `floor_thickness_m`, `floor_rise_m`, `sump_diameter_m`, `feed_well_diameter_m`, `feed_well_depth_m`, `feed_well_plate_m`, `column_diameter_m`, `launder_width_m`, `launder_depth_m`, `launder_plate_m`, `bridge_width_m`, `bridge_depth_m` | forma | adaptable al sitio o del fabricante | los de F17-07, **sin fuente** (ámbar) | sin fuente | — |
| `launder_material`, `metal_material`, `drain_material` | `sin_dato` (F20-07; antes fibra de vidrio, acero y PVC) | forma de catálogo | `—` | ninguna fuente leída da el material | — |
| `segments` | `dibujo` | resolución de la malla | 48 | — | — |

**Despiece** (D24): `losa_fondo`, `muros`, `columna` (volumen); `canaleta`, `campana`, `puente`,
`purga` en piezas, con material `—`.

**Salida del secundario (consejo, 01/12, ratificado por el usuario el 09/12):** la canaleta perimetral con su
vertedero de salida se acepta como forma de la receta, en ámbar mientras no tenga fuente. El consejo
señala que la OS.090 pide una canaleta Parshall después de la unidad. **Releída la norma (F20-09d,
09/12), no la pide tras el secundario:** 5.3.3.1 dice «Después de las cribas y desarenadores se debe
incluir en forma obligatoria un medidor de caudal de régimen crítico, pudiendo ser del tipo Parshall o
Palmer Bowlus. No se aceptará el uso de vertederos» [R2 5.3.3.1, p. 27; en la copia el título del
apartado se imprime «5.5.3.3 Medidor y Repartidores de Caudal» y sus numerales «5.3.3.x»], y el
apartado del secundario [R2 5.5.3.2 a–f, pp. 47–48] trata de cargas, profundidad, tolvas, barredor,
forma y retorno de lodos sin nombrar medidor alguno. La única otra salida con medición que la norma
exige es la de las lagunas, «vertedero o medidor de régimen crítico» [R2 5.5.2.6, p. 40]. La lectura
del consejo se confirma; la app **no dibuja** una Parshall tras el secundario: si el diseño la trae,
es otro objeto (`comun.aforador`). Ticket P5.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | **hecho (F20-07b, 09/12, aprobado por el usuario el 09/12):** `septico` (`build_plant_septic_tank`) e `imhoff` (`build_plant_imhoff_tank`, con inclinaciones, ranura y traslape como atributos opcionales en ámbar si faltan, D87); la cadena demo no trae ninguno | [R1]; [R2]; [R3] | queda: una unidad séptica o Imhoff en una red demo (cambia su geometría: otra ronda) |
| P2 | **hecho (F20-07b, 09/12, aprobado por el usuario el 09/12):** `septico_con_filtro` (`build_plant_septic_filter`, con `largo_filtro` nuevo, D87) | [R1 E.4.7.9] | queda: el filtro circular (canaleta de bordes aserrados) y las proporciones de E.4.7.9.2 con una copia que traiga su figura |
| P3 | El secundario no tiene fuente de su geometría (rasquetas, campana, canaleta) | — | buscar RAS 2000 E.4.5 y OS.090 5.5.3.2 en la próxima ronda |
| P4 | Material de canaletas, campana, puente y purga | — | dato del producto: campo de catálogo o atributo opcional |
| P5 | La salida del secundario es siempre la canaleta con vertedero de la receta; la OS.090 no pide una Parshall tras el secundario (releído en F20-09d: solo tras cribas y desarenadores) | [R2 5.3.3.1, p. 27; 5.5.3.2, pp. 47–48] | salida **opcional** que declara el diseño (vertedero, canaleta, Parshall aparte); nunca una Parshall por defecto (consejo, 01/12) |

Orden de las recetas que faltan (consejo, 01/12; docs/18 F20-07b): 1) séptico, 2) séptico con filtro
anaerobio (FAFA), 3) Imhoff, 4) filtro percolador (familia propia, ver
[saneamiento.reactor](saneamiento.reactor.md)).

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS 2000, Título E «Tratamiento de aguas residuales» | Ministerio de Desarrollo Económico, Colombia (hoy MinVivienda) | 2000 (derogado por la Resolución 0330 de 2017 y el Título E de 2021) | E.3.4, E.3.5.6, E.4.7.9 (pp. E.30–E.39, E.85–E.86); E.3.4.1 y E.4.7.9.2–3 (pp. E.30, E.85–E.86) releídos el 09/12/2026 (F20-07b) | https://minvivienda.gov.co/sites/default/files/documentos/010710_ras_titulo_e_.pdf |
| R2 | Norma OS.090 «Plantas de tratamiento de aguas residuales» (RNE) | Ministerio de Vivienda, Perú; copia de la Gerencia Regional de Salud de Arequipa | sin fecha en la copia (**sin verificar** 2006 o 2009; los metadatos del PDF dicen creado el 05/11/2005) | 5.4.2 (pp. 29–30), releído el 09/12/2026 (F20-07b); 5.3.3, 5.5.2.6 y 5.5.3.2 (pp. 27, 40, 47–48), releídos el 09/12/2026 (F20-09d) | https://www.saludarequipa.gob.pe/desa/archivos/Normas_Legales/saneamiento/OS.090.pdf |
| R3 | Guía para el diseño de tanques sépticos, tanques Imhoff y lagunas de estabilización (OPS/CEPIS/05.163) | OPS/CEPIS/UNATSABAR, Lima | 2005 | caps. II y III (pp. 6–20); cap. III §3.2–4.4 (pp. 13–17) releído el 09/12/2026 (F20-07b) | https://sswm.info/sites/default/files/reference_attachments/OPS%202005.%20Gu%C3%ADa%20para%20el%20dise%C3%B1o%20de%20tanques%20s%C3%A9pticos.pdf |

**Fuentes pendientes:** IS.020 (Perú, tanques sépticos: 418 en gob.pe); OPS/CEPIS «Especificaciones
técnicas para el diseño de tanque séptico» (2003, no localizado); MAPAS de tanques sépticos e Imhoff;
CPE INEN 5; fabricantes de sépticos prefabricados (Rotoplas, Eternit, Plastigama).
