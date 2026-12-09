# Hidrantes (`agua.hidrante`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.hidrante` | `columna` | `tools/blender/build_hydrant.receta.json` | aprobada por el usuario el 09/12, tras el consejo del 01/12 |
| `agua.hidrante` | `arqueta`, `boca_riego`, `tipo_tapon` | sin receta | ídem |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos: la ubicación y el caudal
> del hidrante son del diseño y del cuerpo de bomberos. Método: [LEEME](LEEME.md). Fuentes leídas el
> 01/12/2026; referencias [R#] en §9.
>
> **Fuentes de producto no regionales:** AVK (Dinamarca; hidrante de columna AWWA C502 y de arqueta
> EN 1074-6), Mueller (EE. UU.) y Sertubi (España). Ningún fabricante regional leído publica su
> hidrante. Normas regionales: EMCALI (Colombia) y AyA (Costa Rica); **faltan Ecuador y Perú**: la ficha
> se aprueba como borrador y v1 no dirá que cubre la región hasta reunirlos (consejo, 01/12;
> [agua.valvula](agua.valvula.md) P8).

## 1. Qué es

Toma de la red de distribución para los bomberos; también sirve para desaguar, desairear, lavar y
medir presiones, y para cargar carrotanques [R2 §4.3]. El **de columna** (barril seco o húmedo)
sobresale de la acera con sus bocas y se abre con una tuerca de operación [R2 §6.1.3]; el **de
arqueta** queda bajo una tapa en el suelo [R14]. Una válvula «ramal de hidrante» lo separa de la red
[R2 §4.11].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `columna` | barril seco (AWWA C502, NTC 2702) o húmedo (AWWA C503), con zona de quiebre que no deja fugar agua si lo golpea un vehículo | [R2 §4.4, §6.1]; [R12]; [R16 p. 7] |
| `arqueta` | hidrante bajo tierra EN 1074-6 / EN 14339, DN 100, con acople de bayoneta, Storz de 3" o 4" o NOR | [R14] |
| `boca_riego` | boca de riego de fundición; columna de riego | [R7 pp. 25–26] (gama, sin medidas) |
| `tipo_tapon` | sin fuente leída en esta ronda | — |

## 2. Cuándo se usa y cuándo no

- **Separación (EMCALI):** cada 100 m en zonas industriales y comerciales, 300 m en residenciales,
  150 m en multifamiliares, y cerca de escuelas, hospitales, iglesias y teatros [R1 §6.4.3.1]; a no
  más de 10 m de la esquina, en zona verde o andén [R2 §6.1.1]. **AyA (Costa Rica):** todo punto con
  edificación a ≤ 90 m de un hidrante [R4 p. 16]. Las dos regiones difieren: la ficha no elige.
- **Ubicación:** en el andén, a ≤ 0,5 m del borde exterior; en zona verde, a ≥ 0,5 m del cordón;
  nunca en calzada; bocas hacia la calle [R1 §6.4.3.2]; preferible en zonas bajas para usarlo
  también como purga [R2 §6.1.1].
- **Alimentación:** base de 4" para tuberías hasta 150 mm y de 6" desde 150 mm o con más de 200
  hab/ha (EMCALI) [R2 §6.1]; AyA: interconexión de 100 mm si la red es de 100 mm o menos y de 150 mm
  si es de 150 mm o más [R4 p. 21].
- **No es esta familia:** la boca de incendio dentro de un edificio; la válvula del ramal es su propio
  objeto (`agua.valvula` · `compuerta`), y la arqueta que aloja un hidrante es `agua.arqueta` ·
  `hidrante`.
- **Cómo lo distingue el agente de ingesta:** EPANET lo da como un nudo con demanda o un emisor; SIG o
  Civil 3D, como un bloque. Si no dice columna o arqueta, el agente **pregunta**.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Codo de pie (zapata) y tubo enterrado (`zapata_y_tubo`) | hierro dúctil (AVK); base de 6" con tubo de PE 100 (AVK 27/00-002) | extensiones de 152,4 / 304,8 / 457,2 mm (AVK) | [R12]; [R13] |
| Columna (`columna`) | hierro dúctil, con la parte superior pintada según el caudal: rojo hasta 32 L/s, amarillo 32–63 L/s, verde más de 63 L/s — **código propio de EMCALI**, no regional |  barril seco o húmedo | [R12]; [R1 §6.4.3.6] |
| Bocas y tapas (`tapas`) | boquillas de bronce y tapas de fundición gris con cadena (AVK) | rosca NST | [R12] |
| Tuerca de operación (`cuadradillo`) | hierro dúctil (AVK) | — | [R12] |
| Válvula ramal de hidrante | compuerta con cubre válvulas, a 1,0–1,5 m del hidrante | — | [R2 §6.1.2]; [R4 anexo 4 pp. 108–109] |
| Accesorios del sistema | tee en HD o tee partida, uniones mecánicas y de reparación, codo de 45° o 90° en HD, niple | — | [R2 §6.1.4] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Bocas | tres: dos de 2½" y una de 4½" (EMCALI); dos de 2,5" NST y una de 4" NST (AVK 27/JA-100) | [R1 §6.4.3]; [R2 §6.1]; [R12] |
| Base | 4" o 6" (EMCALI); DN 150 (AVK) | [R2 §6.1]; [R12] |
| Brida entre torre y extensión, sobre la rasante del andén | 0,15 a 0,20 m | [R2 §6.1.2] |
| Hidrante de columna AVK 27/JA-100: H5 / H3 (cotas del dibujo, sin definir en el texto; **no se usan** en la receta) | de 914,4 / 1749 a 2133,6 / 2969 mm; H3 − H5 ≈ 835 mm (834,6 a 835,4) en todas las filas | [R12] |
| Presión | trabajo ≥ 980 kPa (100 m.c.a.), prueba 1960 kPa (EMCALI); 250 psi (AVK, Mueller Modern Centurion), 350 psi (Mueller Super Centurion) | [R1 §6.4.3.5]; [R12]; [R16 p. 7] |
| Caudal | ≥ 10 L/s por hidrante; ≥ 20 L/s en zonas de más de 200 hab/ha, ≥ 5 L/s en el resto (EMCALI) | [R1 §6.4.3, §6.4.3.4] |
| Presión mínima en el hidrante | 10 m.c.a. residencial; 20 m.c.a. comercial, industrial o multifamiliar (EMCALI) | [R1 §6.4.3.5] |
| Alimentación | dos curvas de 22,5° con la válvula en la parte baja (EMCALI, anexo 8) | [R1 §6.4.3.3] |

## 5. Cómo se construye

- Se inspecciona antes de instalar (tuerca, sentido de apertura, profundidad, entrada, bocas, rosca)
  y se prueba con la tubería [R2 §6.1.2].
- Vertical, con la boca principal perpendicular a la vía; con tantas extensiones como haga falta para
  que salga entero sobre el terreno [R2 §6.1.2]; [R1 §6.4.3.2].
- Siempre con válvula ramal entre la red y el hidrante, lo más cerca de la red, en zona dura; el
  hidrante en zona blanda; anclaje independiente para cada uno; base firme de concreto [R2 §6.1.2].
- En redes de PVC o PEAD, la conexión del hidrante es del mismo material de la red [R2 §6.1.2].
- Se prueba y desinfecta con la red nueva [R2 §6.1.2].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Tipo | subtipo | sí | el agente pregunta |
| DN de la base | `diametro_nominal` | sí | sin pieza |
| Número de bocas | `numero_bocas` | sí (columna) | sin pieza |
| Altura sobre la rasante | `altura_sobre_rasante` | sí (columna) | sin pieza |
| Cotas de tapa y solera | `cota_tapa`, `cota` | sí (profundidad) | sin pieza |
| Diámetro de la boca de bomba | `diametro_boca_bomba` (nuevo en F20-04) | no | todas las bocas como la de manguera de la receta |
| Caudal nominal, presión de servicio | `caudal_nominal`, `presion_servicio` | no | `—`; la app no los calcula (D4) |

## 7. Medidas de la receta: clase y origen

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `dn_mm`, `outlets`, `height_m`, `bury_depth_m`, `ports` | atributo, tapa − solera, puertos | dato del diseño | — | — | — |
| `pumper_outlet_dn_mm` | atributo opcional `diametro_boca_bomba` (F20-04) | dato del diseño | sin dato → como las demás | la receta **no sigue a ninguna**: dibuja el DN que declara el diseño. EMCALI pide 4½" (≈ 114 mm) [R1 §6.4.3]; AVK la hace de 4" NST [R12]; la captura de F20-04 usó 100 mm, es decir la de AVK | [R1 §6.4.3]; [R12] |
| `outlet_dn_mm` | forma | forma de catálogo | 65 mm | sí: boca de 2½" | [R1 §6.4.3]; [R12] |
| `inlet_length_dn` | forma | forma de catálogo | 1,5 × DN | sin fuente | — |
| `shoe_radius_dn` | forma | forma de catálogo | 1,0 × DN | sin fuente | — |
| `pipe_od_dn` | forma | forma de catálogo | 1,2 × DN | sin fuente | — |
| `column_od_dn` | forma | forma de catálogo | 1,8 × DN | sin fuente | — |
| `flange_thickness_m` | forma | forma de catálogo | 0,03 m; la brida queda al ras de la rasante | sin fuente; y **no cae** la posición: EMCALI la pide 0,15–0,20 m sobre la rasante | [R2 §6.1.2] |
| `outlet_length_m` | forma | forma de catálogo | 0,10 m | sin fuente | — |
| `outlet_height_ratio` | forma | forma de catálogo | 0,62 de la altura | sin fuente | — |
| `buried_material` | forma | forma de catálogo | fundición | sí (hierro dúctil) | [R12] |
| `paint_material` | forma | forma de catálogo | pintura roja | sí, el rojo de hasta 32 L/s; el código de colores por caudal es **solo de EMCALI**, y sería dato del diseño (P3) | [R1 §6.4.3.6] |
| `fittings_material` | forma | forma de catálogo | latón | sin fuente (AVK: boquillas de bronce, tapas de fundición gris) | [R12] |
| `segments` | forma | resolución de la malla | 32 | — | — |

Decidido en F20-04 con la regla del consejo (30/11): las formas sin fuente llevan `sin_fuente: true`
(ámbar en el inspector).

**Despiece** (D24): `zapata_y_tubo`, `columna`, `tapas` (una por boca), `cuadradillo`. La válvula
ramal y la tee de derivación son objetos aparte.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La boca de bomba es mayor que las de manguera | [R1 §6.4.3]; [R12] | **hecho en F20-04**: atributo opcional `diametro_boca_bomba`; la primera boca, hacia la calle (+X), se dibuja con ese DN |
| P2 | La brida de la torre queda 0,15–0,20 m sobre la rasante | [R2 §6.1.2] | atributo opcional `altura_brida` (adaptable al sitio) o forma con esa fuente |
| P3 | El color de la columna depende del caudal | [R1 §6.4.3.6] | leer el color de un atributo del diseño (`color` o clase de caudal), nunca calcularlo (D4) |
| P4 | `arqueta`, `boca_riego`, `tipo_tapon` sin receta | [R14]; [R7 pp. 25–26] | receta de hidrante de arqueta (válvula con acople bajo tapa) cuando haya cotas de producto |
| P5 | Las medidas de la columna no tienen fuente | [R12] | campos de catálogo de hidrante (altura H3/H5 definidas, Ø de columna, bocas) en `redes.catalogo/1` |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | NDI-SE-DA-013 Criterios de diseño para redes de acueducto | EMCALI, Colombia | V5.0, 26/12/2023 | pp. 42–43 (§6.4.3) | https://www.emcali.com.co/documents/107516/125178/NDI-SE-DA-013.pdf |
| R2 | NCO-SE-DA-006 Instalación y/o reposición de hidrantes y sistemas para válvulas | EMCALI, Colombia | V2.0, 03/03/2021 | pp. 5–10 | https://www.emcali.com.co/documents/107516/125042/NCO-SE-DA-006.pdf |
| R4 | Norma técnica para diseño y construcción de sistemas de abastecimiento de agua potable, de saneamiento y pluvial | AyA, Costa Rica | La Gaceta 22/09/2017 y 24/02/2021 | pp. 16, 21; anexo 4 pp. 108–109 (impresas) | https://faolex.fao.org/docs/pdf/cos208343.pdf |
| R7 | Catálogo de abastecimiento | Sertubi, España | sin fecha | pp. 25–27 (gama, sin medidas) | https://construnews.com/archivos/27567/catalogo_de_abastecimiento_sertubi.pdf |
| R12 | Dry barrel fire hydrant, 250 psi / PN17,2 (27/JA-100) | AVK | web, leída el 01/12/2026 | tabla, bocas, materiales | https://www.avkvalves.eu/en/product-finder/hydrants/above-ground-fire-hydrants/27-ja-100 |
| R13 | 6" base with PE100 / PN16 connection (27/00-002) | AVK | ídem | tabla y materiales | https://www.avkvalves.eu/en/product-finder/hydrants/above-ground-fire-hydrants/27-00-002 |
| R14 | Underground fire hydrant, PN16 (29/40-003) | AVK | ídem | normas, acoples, materiales | https://avkvalves.eu/en/product-finder/hydrants/underground-hydrants/29-40-003 |
| R16 | Folleto internacional agua y aguas residuales (ES) | Mueller, EE. UU. | sin fecha | p. 7 | https://www.muellercompany.com/sites/muellercompany.com/files/uploads/media/12979es-international-brochure-water-and-wastewater-overview-a4_es.pdf |

Las normas AWWA C502/C503, NTC 2702 y RAS 0330 de 2017 (arts. 70–72) se citan **a través** de
EMCALI [R1 §6.4.3]; [R2 §6.1]: no se leyeron.

**Fuentes pendientes:** normas de Ecuador (EPMAPS/EMAAP-Q, NTE INEN) y Perú (OS.050, SEDAPAL) sobre
hidrantes; AWWA C502/C503 y NTC 2702 (de pago); fichas técnicas de hidrantes de fabricantes
regionales (no se encontró ninguna en línea).
