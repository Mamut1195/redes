# Filtro (`agua.filtro`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.filtro` | `rapido_gravedad` | `tools/blender/build_plant_filter.receta.json` | borrador, aprobado por el consejo como borrador (01/12) |
| `agua.filtro` | `lento_arena` | sin receta (P4) | ídem |
| `agua.filtro` | `rapido_presion`, `carbon_activado`, `membrana_uf` | sin receta | ídem; sin fuente de producto |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no dimensiona
> una planta (D4): tasas, expansiones y pérdidas de carga son del diseño. Método: [LEEME](LEEME.md).
> Fuentes leídas el 01/12/2026; referencias [R#] en §9 (las mismas de [agua.floculador](agua.floculador.md)).
>
> **Fuentes:** regionales de Colombia (RAS Título C) y Nicaragua (INAA). **Faltan Perú** (RNE OS.020),
> **Ecuador** (CPE INEN 5 Parte 9-1), **México** (MAPAS), el manual OPS/CEPIS de diseño y **cualquier
> fuente de producto**: INAA nombra los fondos Leopold y Wheeler y las boquillas, pero no se leyó
> ningún catálogo.

## 1. Qué es

Unidad que retiene en un lecho granular las partículas que no quedaron en el sedimentador [R1 C.Fi.1,
p. 250]. En obra, una batería de cajas de hormigón con el lecho (arena, antracita o los dos) sobre
una capa de grava y un sistema de drenaje (falso fondo, tuberías perforadas o bloques), canaletas de
lavado sobre el lecho y su galería de tuberías [R1 C.Fi.1, pp. 250–256]; [R2 §9.3.4.5, pp. 40–43].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `rapido_gravedad` | filtro rápido de flujo descendente por gravedad, lavado a contracorriente; tasa de 90 a 350 m³/m²·d | [R1 C.Fi.1, pp. 250–251] |
| `lento_arena` | caja con lecho de arena fina sobre grava, a muy baja velocidad, sin coagulante; se limpia raspando la superficie | [R1 C.Fi.2, pp. 259–262]; [R2 §9.3.3, pp. 33–34] |
| `rapido_presion` | filtro rápido en tanque a presión; el RAS **no lo acepta** en complejidad baja y media | [R1 C.Fi.1, p. 250] |
| `carbon_activado` | lecho de carbón activado granular (CAG, ANSI/AWWA B604-05 según el RAS) | [R1 C.Fi.1 a, p. 251] |
| `membrana_uf` | separación por membranas (ficha C.TA.3 del RAS, no leída) | [R1 C.3.10, p. 98] |

## 2. Cuándo se usa y cuándo no

- **Rápido:** tras coagulación, floculación y sedimentación (filtración convencional) o sin
  sedimentación (filtración directa), según la turbiedad y el color del agua cruda [R1 C.Fi.1,
  p. 250]; [R2 §9.3.4, pp. 34–35, 43–46].
- **Lento:** el RAS compara: tasa de 0,05 a 0,2 m/h frente a 5 a 15 m/h, sin pretratamiento, para
  aguas de 10 a 50 NTU [R1 tabla C.3.1, p. 87]; con aguas peores, filtración en múltiples etapas
  (FiME: filtros gruesos dinámico y ascendente antes del lento) [R1 C.Fi.3, p. 264]. INAA dice que la
  turbiedad puede limitar el filtro lento y que a veces hace falta un pretratamiento (prefiltro,
  sedimentación laminar o prefiltración en grava) [R2 §9.3.3, p. 33].
- **Número de unidades:** el RAS pide al menos tres filtros rápidos con tanque de lavado y cuatro con
  lavado mutuo [R1 C.Fi.1 i, p. 253]; al menos dos lentos [R1 C.Fi.2 i, p. 261]; INAA, al menos dos
  lentos y cuatro rápidos de lavado mutuo [R2 §9.3.3 g, p. 34; D.5, p. 46].
- **Cómo lo distingue el agente de ingesta:** «filtro rápido», «batería de filtros», «de tasa
  declinante», «autolavado» → `rapido_gravedad`; «filtro lento», «FLA», «FiME» → `lento_arena` (los
  filtros gruesos de la FiME no tienen subtipo: P5); «filtro a presión» → `rapido_presion`. Si no se
  sabe, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa y muros (`losa_fondo`, `muros`) | caja de hormigón simple o reforzado (lento, INAA) | rectangular o circular (lento) | [R2 §9.3.3 h, p. 34] |
| Lecho (`lecho`) | arena de sílice o antracita, solas o juntas; también arena de alta densidad, granate, ilmenita o CAG; arena y antracita según NTC 2572 | lecho mixto: antracita sobre arena | [R1 C.Fi.1 a–d, pp. 251–252] |
| **Filtro rápido:** grava de soporte (`grava`) | el RAS dice «El lecho de soporte que sustenta la arena debe ser de grava», según el sistema de drenaje; puede reemplazarse por placas porosas | sin grava cuando se lava con aire | [R1 C.Fi.1 e, p. 253; lavado iii, p. 254] |
| **Filtro rápido:** falso fondo o drenaje (`falso_fondo`) | tubería perforada; bloques de arcilla; bloques o canaletas de acero o plástico; boquillas; prefabricados de hormigón; placas porosas (RAS); fondos Leopold y Wheeler, tuberías perforadas y vigas prefabricadas (INAA) | según el lavado | [R1 tabla C.Fi.1.4, p. 256]; [R2 B.3, p. 42] |
| Canaletas de lavado (`canaletas`) | sin material en las fuentes leídas; INAA da su pendiente (≈ 1 %) y su separación | — | [R2 B.4, pp. 42–43] |
| **Filtro lento** (sin receta): drenaje | ladrillos tendidos de canto, tubos de PVC perforados en espina de pescado, o bloques de hormigón poroso | — | [R2 §9.3.3 f, p. 34]; [R1 C.Fi.2 k, p. 262] |

Los drenajes **no se mezclan** (consejo del 01/12): el rápido usa falso fondo con boquillas,
bloques, viguetas, placas porosas o tubería perforada bajo grava de soporte por subcapas, porque se
lava a contracorriente; el lento usa ladrillos de canto, tubos perforados en espina o bloques porosos
bajo una grava fina de tres capas, y no se lava a contracorriente. Las filas «Filtro lento» de §4 no
valen para la receta del rápido.

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Profundidad del lecho (rápido) | el RAS dice convencional de 0,6 a 0,9 m o profundo de más de 0,9 m; lecho mixto estándar 0,9 m (0,6 m de antracita sobre 0,3 m de arena) | tipo de lecho | [R1 C.Fi.1 a, f, pp. 251–253] |
| Arena estándar (rápido) | tamaño efectivo 0,45–0,65 mm, coeficiente de uniformidad 1,35–1,70 | — | [R1 tabla C.Fi.1.2, p. 252] |
| Agua sobre el lecho | el RAS dice no menos de 0,5 m | — | [R1 C.Fi.1 g, p. 253] |
| Grava de soporte (rápido) | INAA da 45 cm en cinco subcapas con vigas prefabricadas, y otras tablas por tipo de fondo | sistema de drenaje | [R2 B.3.5, p. 42] |
| Canaletas de lavado | INAA dice separación entre bordes de 1,5 a 2 veces la distancia del lecho al nivel máximo del agua de lavado, y el borde de la canaleta entre 0,75 × lecho + canaleta y lecho + canaleta sobre la superficie del lecho | espesor del lecho y de la canaleta | [R2 B.4, pp. 42–43] |
| Área de un filtro rápido | el RAS dice que el máximo práctico es cercano a 100 m² | — | [R1 C.Fi.1 i, p. 253] |
| Filtro lento: arena | el RAS dice 0,8 a 1,0 m, nunca menos de 0,5 m; tamaño efectivo 0,35–0,55 mm, CU 2 a 4; INAA, 1,20 m, TE 0,15–0,35 mm. La ficha no elige | — | [R1 C.Fi.2 a, p. 260]; [R2 §9.3.3 e, p. 34] |
| Filtro lento: grava | el RAS dice 0,20 a 0,25 m en tres capas (9–19 mm, 2–9 mm, arena gruesa 1–1,5 mm) | — | [R1 tabla C.Fi.2.2, p. 261] |
| Filtro lento: agua sobre el lecho y borde libre | el RAS dice no más de 0,80 m de agua; INAA, borde libre de 0,20 m | — | [R1 C.Fi.2 f, p. 261]; [R2 §9.3.3 h, p. 34] |
| Filtro lento: drenes | orificios de 2 a 4 mm cada 0,10–0,30 m; laterales a 1/16 de su longitud (máx. 2 m) | — | [R1 C.Fi.2 k, p. 262] |

**El diseñador lo declara; la app no lo usa:** tasas de filtración (≤ 120, 180 o 350 m³/m²·d en el
rápido según el lecho; 7 a 14 m³/m²·d en el lento; INAA, 120 a 360), expansión de lavado (20–40 %),
velocidades y tasas de lavado, carga disponible de 2 m, volumen del tanque de lavado (dos filtros
durante 10 min), pérdida de carga del drenaje, número de módulos del lento N = 0,5·∛A [R1 C.Fi.1,
C.Fi.2, pp. 253–262]; [R2 §9.3.3–9.3.4, pp. 34–46].

## 5. Cómo se construye

- Caja de hormigón con el drenaje, la grava por capas y el lecho; el filtro a la vista del operador
  para controlar el lavado [R1 C.3.6.3 b, p. 86].
- Lavado por tanque elevado, bomba o los demás filtros (lavado mutuo); canaletas de recolección con
  pendiente ≈ 1 % [R1 C.Fi.1, pp. 255–256]; [R2 B.1, B.4, pp. 40–42].
- Filtro lento: entrada por vertedero ancho con placa que amortigüe la caída sobre el lecho, salida por
  vertedero al menos 0,1 m sobre el lecho para que nunca quede seco [R1 C.Fi.2 c–d, p. 261]; [R2
  §9.3.3 b–c, p. 34].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho y altura total interiores | `largo`, `ancho`, `altura_total` | sí | sin pieza |
| Celdas, altura y tipo de lecho | `numero_celdas`, `altura_lecho`, `tipo_lecho` | sí | sin pieza |
| Espesor de la grava de soporte | `espesor_grava` (nuevo en F20-06) | no | la receta dibuja su forma (0,30 m) en ámbar |
| Cota de las canaletas de lavado | `cota_canaleta_lavado` | no (la receta aún no la lee, P2) | forma en ámbar |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Tasa, granulometría | `tasa_filtracion`, `granulometria` | no | `—`; la app no los calcula |

## 7. Medidas de la receta: clase y origen

**`build_plant_filter`** (rápido por gravedad):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `height_m`, `bed_depth_m`, `cell_count`, `bed_material`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `gravel_depth_m` | atributo opcional `espesor_grava` (F20-06); sin él, forma | adaptable al sitio | 0,30 m | sin fuente como valor: depende del drenaje (INAA da 45 cm con vigas prefabricadas) | [R1 C.Fi.1 e]; [R2 B.3] |
| `gravel_material` | forma con `fuente` | forma de catálogo | grava | sí | [R1 C.Fi.1 e, p. 253] |
| `plenum_height_m`, `false_floor_thickness_m` | forma | forma de catálogo | 0,40 / 0,10 m | sin fuente | — |
| `false_floor_material` | `sin_dato` (F20-06; antes polietileno) | forma de catálogo | `—` | el drenaje puede ser de arcilla, acero, plástico u hormigón: es del diseño o del fabricante | [R1 tabla C.Fi.1.4] |
| `troughs_per_cell`, `trough_width_m`, `trough_depth_m`, `trough_plate_m` | forma | adaptable al sitio | 2 / 0,35 / 0,35 / 0,06 m | sin fuente | — |
| `trough_crest_above_bed_m` | forma | adaptable al sitio | 0,60 m | sin fuente como valor (INAA la da relativa al lecho y a la canaleta) | [R2 B.4] |
| `trough_material` | `sin_dato` (F20-06; antes fibra de vidrio) | forma de catálogo | `—` | sin fuente | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente | — |

**Despiece** (D24): `losa_fondo`, `muros`, `falso_fondo` (material `—`), `grava`, `lecho` (volumen);
`canaletas` (piezas, material `—`).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El espesor de la grava depende del drenaje que elige el diseño | [R1 C.Fi.1 e]; [R2 B.3] | **hecho en F20-06**: atributo opcional `espesor_grava` |
| P2 | El borde de las canaletas de lavado es dato del diseño | [R2 B.4] | leer `cota_canaleta_lavado` (cota menos solera, opcional) |
| P3 | La galería de tuberías, el tanque o canal de lavado y la canaleta de agua de lavado no se dibujan | [R1 C.Fi.1, pp. 255–256] | atributos del diseño para la galería y receta del tanque de lavado |
| P4 | `lento_arena` sin receta (frecuente en plantas pequeñas) | [R1 C.Fi.2]; [R2 §9.3.3] | receta de caja con arena, grava en tres capas, drenes en espina y vertederos de entrada y salida |
| P5 | Filtros gruesos de la FiME sin subtipo | [R1 C.Fi.3] | subtipos `grueso_dinamico` y `grueso_ascendente` (decisión del usuario) |
| P6 | Materiales del falso fondo y las canaletas | [R1 tabla C.Fi.1.4] | atributo del diseño o catálogo; mientras, `—` |
| P7 | Las capas del filtro (lecho, grava, falso fondo, cámara) no se leen en una captura: el muro las tapa | consejo del 01/12 | corte de sección del filtro (plano de corte de la vista o pieza seccionada) para la captura de aprobación |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.3.6 (pp. 84–89), C.3.10 (p. 98) y fichas C.Fi.1–C.Fi.3 (pp. 250–269) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |
| R2 | Normas técnicas para el diseño de abastecimiento y potabilización del agua | INAA, Nicaragua | sin fecha en la copia leída | §9.3.3 y §9.3.4 (páginas 33–46 del PDF, OCR) | https://faolex.fao.org/docs/pdf/nic23129.pdf |

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9 y catálogos de fondos de
filtro (Leopold, Wheeler, boquillas), canaletas de lavado y filtros a presión o de membrana.
