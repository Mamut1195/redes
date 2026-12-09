# Válvulas (`agua.valvula`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.valvula` | `compuerta`, `mariposa`, `retencion` | `tools/blender/build_valve.receta.json` | aprobada por el usuario el 09/12, tras el consejo del 01/12 |
| `agua.valvula` | `aire` | `tools/blender/build_air_valve.receta.json` | ídem |
| `agua.valvula` | `purga` | `tools/blender/build_purge_valve.receta.json` | ídem |
| `agua.valvula` | `reduccion_presion`, `sostenedora`, `reguladora_caudal`, `alivio`, `flotador`, `pie`, `altitud`, `guillotina`, `pinch` | sin receta | ídem |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Las medidas de una
> válvula salen del catálogo del fabricante (D22). Método: [LEEME](LEEME.md). Fuentes leídas el
> 01/12/2026; referencias [R#] en §9.
>
> **Fuentes de producto no regionales:** las medidas de producto leídas son de AVK (Dinamarca, norma
> EN) y de Sertubi (España); el único fabricante regional leído es Apolo (Colombia, ventosas). Las
> normas regionales leídas son de Colombia (EMCALI) y Costa Rica (AyA); **faltan Ecuador y Perú**
> (§9, «Fuentes pendientes»).
>
> **Cobertura regional (consejo, 01/12):** la ficha se aprueba como borrador; **Ecuador y Perú aún no
> están cubiertos**, y v1 no puede decir que cubre la región hasta reunir esas fuentes (ticket propuesto
> P8).

## 1. Qué es

Pieza en línea que corta, regula o protege el flujo de una tubería a presión. En planos se dibuja con
su símbolo sobre el tramo y en obra queda enterrada bajo una caja (cubre válvulas) o dentro de una
cámara. Nombres: válvula de corte o de seccionamiento; compuerta o cortina [R3 §4.4]; cheque o
retención [R1 §6.4.1.6]; ventosa o válvula de aire [R1 §6.4.1.3]; purga o desagüe [R1 §6.4.2].

| Subtipo | Qué hace | Fuente |
|---|---|---|
| `compuerta` | corte todo o nada en redes secundarias; no se usa en primaria, salida de tanques ni descargas (EMCALI); compuerta de asiento elástico y vástago no ascendente | [R3 §4.4]; [R1 §6.4.1.1]; [R4 p. 25] |
| `mariposa` | corte en primaria o secundaria, salida de tanques; puede servir para regular caudal (excéntrica calibrada) | [R3 §4.5]; [R1 §6.4.1.1, §6.4.1.5] |
| `retencion` | impide el contraflujo; aguas abajo de una bomba | [R3 §4.7]; [R1 §6.4.1.6] |
| `aire` | expulsa el aire acumulado y lo admite al vaciar; simple (orificio pequeño), de admisión (orificio grande), doble o triple efecto | [R1 §6.4.1.3]; [R4 anexo 4 p. 105]; [R15 p. 2] |
| `purga` | vacía y limpia la tubería en sus puntos bajos; es una válvula de compuerta o mariposa en un ramal | [R3 §4.6]; [R1 §6.4.2]; [R4 anexo 4 p. 106] |
| `reduccion_presion` | mantiene aguas abajo una presión fija, independiente del caudal | [R3 §4.3]; [R1 §6.4.1.2]; [R4 anexo 4 p. 107] |
| `sostenedora` | impide que la presión aguas arriba baje de un valor | [R4 anexo 4 pp. 107–108] |
| `reguladora_caudal` | fija un caudal máximo; EMCALI: mariposa excéntrica calibrada, nunca de compuerta | [R1 §6.4.1.5]; [R4 anexo 4 p. 108] |
| `alivio` | abre al superar una presión y descarga a un colector o canal | [R1 §6.4.1.8]; [R3 §4.3] |
| `flotador`, `altitud` | control de nivel de un tanque por flotador o por presión (pilotada) | [R4 anexo 4 p. 108]; [R7 p. 22] (gama, sin medidas) |
| `pie`, `guillotina`, `pinch` | sin fuente leída en esta ronda para redes de agua potable | — |

## 2. Cuándo se usa y cuándo no

- **Corte (`compuerta`, `mariposa`)** — *pauta de diseño que la app no aplica ni comprueba (D4,
  D6); se cita para que el revisor la conozca:* EMCALI pide que el tramo aislado en un circuito no pase de
  600 m en DN ≤ 250 mm y da una tabla de distancias para DN mayores (400 m en 300 mm; 600 m en
  350–450; 800 m en 500–600; 1000 m en 700–800; 1500 m en 900–1000); en un empalme de diámetros la
  válvula va en el menor; todo ramal de una principal de 12" o más lleva válvula a ≤ 3 m del arranque
  [R1 §6.4.1.1, tabla 4]. AyA (Costa Rica) pide válvulas de corte cada 1000 m como máximo en
  conducción, cada 500 m en distribución y en todas las tuberías de una intersección [R4 anexo 4
  p. 106]. Ni la separación de 600 m (EMCALI) o de 500/1000 m (AyA) ni la regla de la válvula a
  ≤ 3 m del arranque del ramal se aplican en `validar`.
- **Compuerta o mariposa:** EMCALI usa compuerta solo hasta 12" y menos de 60 m.c.a.; la mariposa
  para todos los diámetros, con cierre lento [R1 pp. 37–38]. Si la entrega no dice cuál, el agente
  **pregunta**.
- **Aire:** EMCALI: en puntos altos, quiebres de pendiente y cada 1000 m en tramos horizontales;
  automática de escape en tubería rígida y de escape y admisión en flexible; tamaño 25–50 mm en red
  secundaria; mínimo 50 mm en conducción DN ≤ 100 y 75 mm en DN > 100 [R1 pp. 38–39]. AyA: cada
  400–800 m en tramos horizontales o de pendiente continua [R4 anexo 4 p. 105].
- **Purga:** en los puntos bajos; EMCALI la exige desde 400 mm y la deja al proyectista por debajo
  [R1 §6.4.2]. El desagüe mide entre ⅓ y ¼ del DN principal, mínimo 75 mm sobre 100 mm (EMCALI)
  [R1 p. 41]; AyA: en DN ≤ 100 mm la purga es del mismo DN de la tubería [R4 anexo 4 p. 106].
- **No es esta familia:** la llave domiciliaria (`agua.llave`), la compuerta de canal o de planta
  (`comun.compuerta`) y el hidrante (`agua.hidrante`). La cámara que aloja la válvula es su propio
  objeto, `agua.arqueta` · `valvula`/`purga`/`aire` ([agua.arqueta](agua.arqueta.md)).
- **Cómo lo distingue el agente de ingesta:** EPANET da `GPV`, `PRV`, `PSV`, `FCV`, `TCV`, `PBV`;
  Civil 3D o SIG dan el nombre del bloque. Si la entrega dice solo «válvula», el agente **pregunta** el
  tipo; no lo deduce de la posición (un punto alto no prueba que haya ventosa).

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Cuerpo y bonete (`cuerpo`) | hierro dúctil GJS-500-7 con epoxi 300 µm (AVK); hierro dúctil o fundido, o acero (AyA) | compuerta sólida o doble disco; mariposa doble excéntrica | [R8]; [R9]; [R4 p. 25]; [R4 anexo 4 p. 109] |
| Bridas (`bridas`) | del cuerpo; taladro EN 1092-2 PN10/16 (AVK) o ANSI B16.1 cl. 125 / B16.42 cl. 150 (AyA) | extremo liso o campana en PVC (EMCALI) | [R8]; [R4 p. 186]; [R2 §6.2.3] |
| Compuerta o disco | hierro dúctil encapsulado en EPDM (AVK); disco con sello EPDM y asiento de acero inoxidable soldado (mariposa AVK) | — | [R8]; [R9] |
| Vástago | acero inoxidable dúplex 1.4362 (AVK); sello de anillo «O» (AyA) | ascendente solo en descargas expuestas de bombeo (AyA) | [R8]; [R4 anexo 4 p. 109]; [R4 p. 186] |
| Accionamiento (`accionamiento`) | enterrada: **dado de operación de 50 mm ± 5 %** para llave portátil (AyA); volante o reductor en cámara | reductor IP67/IP68 (mariposa AVK) | [R4 anexo 4 p. 109]; [R9] |
| Caja (`caja_valvula`) | cubre válvulas de hierro fundido (ASTM A48) o dúctil (ASTM A536), recto o cónico, con tapa con seguro | tapa «chorote» con seguridad (EMCALI) | [R4 anexo 4 pp. 108–109]; [R2 §6.2.1] |
| Tubo guía (`tubo_guia`) | tubo de PVC de 6" u 8" bajo la tapa de la caja | — | [R2 §6.2.1] |
| Uniones de montaje | unión multiuso o acople universal en HD; en PVC, dos uniones universales o de reparación; en PEAD, dos uniones bridadas | unión de desmontaje autoportante desde 12" | [R2 §6.2.3]; [R1 §6.4.4.3] |
| Ventosa: cuerpo, flotador, válvula de alivio | cuerpo y tapa de hierro dúctil ASTM A536, flotador de acero inoxidable 304, empaque EPDM (Apolo); flotador de PP espumado (AVK) | doble o triple acción; antifraude con compuerta integrada (Apolo) | [R15 pp. 1–2]; [R11] |
| Ventosa: collarín o te de derivación (`collarin`) | collarín de fundición dúctil | — | [R7 pp. 10–15] |
| Purga: válvula de compuerta, te, tubería de desagüe | dos compuertas bridadas, una antirretorno, tres niples, una unión universal (EMCALI) | — | [R2 §6.2.3] |

## 4. Rangos habituales

Cada cifra es de un producto o de una empresa concreta; la ficha no la generaliza. **Las longitudes
cara a cara de AVK siguen EN 558 y no valen para una compuerta AWWA C509/C515** (la norma que citan
EMCALI y AyA): esa serie tiene sus propias longitudes, que no se leyeron (AWWA es de pago).

**Longitud cara a cara y brida (AVK, EN 558 serie 14 en compuerta y mariposa, serie 48 en retención)**

| Medida | DN 80 | DN 100 | DN 150 | DN 200 | DN 300 | Fuente |
|---|---|---|---|---|---|---|
| Compuerta 06/52: L | 180 | 190 | 210 | 230 | 270 mm | [R8] |
| Compuerta 06/52: W (diámetro de brida) | 200 | 220 | 285 | 340 | 455 mm | [R8] |
| Compuerta 06/52: H / H3 (cotas del dibujo; el texto no las define) | 282 / 382 | 305 / 415 | 401 / 543 | 490 / 660 | 740 / 968 mm | [R8] |
| Mariposa 756/106-025: L | — | — | 210 | 230 | 270 mm (DN 400: 310; DN 600: 390) | [R9] |
| Retención 41/60-004: L | 260 | 300 | 400 | 500 | 699 mm | [R10] |
| Retención 41/60-004: D (diámetro de brida) | 200 | 220 | 285 | 340 | 460 mm | [R10] |
| Brida PN16 de fundición: diámetro exterior | — | 220 | 285 | 340 | 460 mm | citado por [tuberia.juntas](tuberia.juntas.md) R13 p. 34 |

**Otras cifras**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Velocidad en mariposa | ≤ 4,8 m/s; en servicio ordinario < 3,0 m/s | [R1 p. 38] |
| Presión de trabajo de la compuerta de hidrante | ≥ 1379 kPa (200 psi) | [R4 anexo 4 p. 109] |
| Dado de operación | 50 mm ± 5 % | [R4 anexo 4 p. 109] |
| Ventosa: relación de diámetros derivación / tubería | 1:12 (escape de aire), 1:8 (escape y admisión) | [R1 p. 39] |
| Ventosa: tamaño | 25–50 mm en red secundaria; ≥ 50 mm en conducción DN ≤ 100; ≥ 75 mm en DN > 100; si > 4", otra ventosa menor junto a ella | [R1 p. 39] |
| Ventosa Apolo | AWWA C512; 300 psi; orificio de expulsión y admisión Ø 48,5 mm; epoxi AWWA C550 | [R15 p. 2] |
| Ventosa AVK 701/60-010 (L / H3) | DN 50: 168 / 315; DN 80: 205 / 339; DN 150: 399 / 439 mm (EN 1074-4) | [R11] |
| Combinación (AyA) | de 25 mm («½ pulgada», así en el texto) a 100 mm, o cuerpo doble hasta 200 mm; AWWA C512 | [R4 p. 186] |
| Ramal de purga | desagüe ⅓–¼ del DN, ≥ 75 mm sobre 100 mm; ≥ 100 mm sobre 400 mm; ≥ 2" bajo 16" | [R1 pp. 41–42] |
| Reductora | presión estática ≤ 50 m.c.a. aguas abajo (EMCALI); acompañada de válvulas de cierre | [R1 §6.4.1.2] |
| Hidrante: distancia válvula–hidrante | 1,0 a 1,5 m entre ejes | [R2 §6.1.2] |

## 5. Cómo se construye

- **Sistema de válvula de red (EMCALI):** en CCP hasta 12", acero o HD, una válvula, una unión
  multiuso y un niple bridado de un diámetro de largo; en PVC, válvula de compuerta elástica con dos
  uniones universales o de reparación; en PEAD, válvula bridada con dos uniones bridadas [R2 §6.2.3].
  Las bridas verticales con los dos agujeros superiores en un mismo plano horizontal [R2 §6.2.1].
- **Apoyo:** toda válvula de campana o extremo liso descansa sobre un apoyo, fijada con varillas; si es
  bridada, el apoyo va en el niple; 3 cm de holgura entre tubería y muro de la cámara [R1 p. 45].
- **Caja:** el cubre válvulas de hierro va al ras de la rasante, sobre un tubo guía de PVC de 6" u 8"
  que baja hasta la válvula; la tapa, con seguro contra robo y anclada al andén [R2 §6.2.1]; [R4 anexo
  4 pp. 108–109]. Las válvulas de purga, especiales y de captación o tanque van en cajas de bloques con
  losa y tapa metálica de 90 cm y drenaje (AyA) o en cámaras ([agua.arqueta](agua.arqueta.md)).
- **Ventosa:** aislada de la principal con una válvula de corte, dentro de una cámara accesible con
  drenaje [R1 p. 40]; el sistema EMCALI: compuerta elástica, niple bridado o roscado y ventosa [R2
  §6.2.3].
- **Purga:** el ramal sale de la batea de la tubería principal y no debe desplazarse; descarga por
  gravedad o a una cámara de bombeo adosada a la de la válvula [R1 §6.4.2].
- **Pruebas:** hidráulicas según el fabricante, con protocolo [R2 §6.2.3]; revestimiento interior
  AWWA C550 [R2 §6.2.2].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Tipo | subtipo | sí | el agente pregunta |
| DN | `diametro_nominal` | sí | sin pieza; el CLI dice qué falta |
| Material del cuerpo | `material` | sí (compuerta, mariposa, retención) | sin pieza |
| Cotas de tapa y solera | `cota_tapa`, `cota` | solo para la caja | sin caja |
| Caja de la válvula | `caja_valvula` (nuevo en F20-04; su material) | no | no se dibuja ni se cuenta |
| Tipo de accionamiento | `tipo_accionamiento` | no | la receta dibuja volante, o dado si hay caja |
| Catálogo del fabricante | `redes.catalogo/1` | no | «sin especificación de fabricante» (D22) |

Lo que la obra necesita y el registro no tiene se apunta como ticket (§8), no se añade desde la ficha.

## 7. Medidas de la receta: clase y origen

**`build_valve`** (compuerta, mariposa, retención). Longitud = `length_base_m` + `length_per_dn` × DN;
Ø de brida = `flange_od_dn` × DN + `flange_od_extra_m`.

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `dn_mm`, `material`, `subtype`, `ports` | atributo, subtipo, puertos | dato del diseño | — | — | — |
| `valve_box` | atributo opcional `caja_valvula` (F20-04) | dato del diseño | sin dato → sin caja; en la retención, fila del despiece «caja declarada; la retención va en cámara, no se dibuja» | sí: cubre válvulas de hierro | [R4 anexo 4 p. 108] |
| `box_depth_m` | `tapa_menos_solera_si` `caja_valvula` (F20-04) | dato del diseño | solo si hay caja; el inspector dice «tapa − solera (dato del diseño)» | — | — |
| `box_barrel_height_m` | forma | forma de catálogo | 0,30 m | sí (mínimo AyA) | [R4 anexo 4 p. 109] |
| `box_barrel_od_m`, `box_barrel_id_m` | forma | forma de catálogo | 0,20 / 0,19 m (recto) | sí (mínimos AyA) | [R4 anexo 4 p. 109] |
| `box_lid_thickness_m` | forma | forma de catálogo | 0,02 m | sí (mínimo AyA) | [R4 anexo 4 p. 109] |
| `box_lid_clearance_m` | forma | forma de catálogo | 2,5 mm | sin fuente (AyA da tapa ≥ 135 mm y saliente ≤ 10 mm, no la holgura) | — |
| `guide_pipe_od_m`, `guide_pipe_material` | forma | forma de catálogo | 6" nominal (152,4 mm), PVC | sí, el tamaño nominal y el PVC, con `fuente` en la receta; **el diámetro exterior real sale del catálogo del tubo**, no de la ficha | [R2 §6.2.1] |
| `guide_pipe_wall_m` | forma | forma de catálogo | 5 mm | sin fuente | — |
| `operating_nut_m` | forma | forma de catálogo | 0,05 m | sí | [R4 anexo 4 p. 109] |
| `operator_material` | forma | forma de catálogo | acero | sí (vástago de acero inoxidable) | [R8]; [R4 p. 186] |
| `flange_od_dn`, `flange_od_extra_m` | forma | forma de catálogo | 1,5 × DN + 0,08 m | no en DN ≥ 150: 0,305 m en DN 150 frente a 285 mm; 0,38 m en DN 200 frente a 340 mm (sí en DN 100: 230 frente a 220) | [R8]; [R10] |
| `flange_thickness_m` | forma | forma de catálogo | 0,025 m | sin fuente (AVK da F/F1/F2 sin definir) | [R8] |
| `gate` (proporciones) | forma | forma de catálogo | L = 0,1 + 0,9 DN; cuerpo 1,35 DN; bonete 1,3 DN; volante | L: sí en DN 100 (190 mm), no en DN 150 (235 frente a 210) ni 200 (280 frente a 230); el resto sin fuente | [R8] |
| `butterfly` | forma | forma de catálogo | L = 0,05 + 0,25 DN | no para la bridada doble excéntrica serie 14 (88 mm en DN 150 frente a 210); la de tipo wafer no se leyó | [R9] |
| `check` | forma | forma de catálogo | L = 0,15 + 1,4 DN | no: 360 mm en DN 150 frente a 400; 430 en DN 200 frente a 500 (cerca en DN 100: 290 frente a 300) | [R10] |
| `segments` | forma | resolución de la malla | 32 | — | — |

**`build_air_valve`** (ventosa sobre collarín): `saddle_od_main`, `saddle_length_dn`, `riser_m`,
`flange_od_dn`, `flange_thickness_m`, `body_od_dn`, `body_height_dn` son forma de catálogo **sin
fuente** (AVK publica L y H3 de ventosas de DN 50–150, pero no el collarín ni el niple); `saddle_material`
= hierro dúctil, sí [R7 p. 10]. Falta la válvula de aislamiento que piden EMCALI y AyA (§8, P3).

**`build_purge_valve`**: `branch_azimuth_deg` = 90° (ramal horizontal) **no cae**: EMCALI conecta el
ramal a la batea de la principal [R1 §6.4.2]; `tee_od_main`, `tee_length_dn`, `branch_m`,
`flange_od_dn`, `flange_thickness_m`, `body_length_dn`, `body_od_dn`, `bonnet_height_dn`,
`stem_height_m`, `stem_diameter_m` sin fuente; `nut_m` = 0,05 m, sí [R4 anexo 4 p. 109];
`tee_material` = hierro dúctil, sí [R2 §6.1.4]; [R7 p. 6].

Decidido en F20-04 con la regla del consejo (30/11): toda forma sin fuente lleva `sin_fuente: true` y
el inspector la muestra en ámbar; lo prueba `every_shape_of_the_fittings_without_a_source_is_amber`.
**Consejo del 01/12 (Q2):** las formas con fuente de la caja (barril, diámetros y tapa mínimos de AyA,
dado de operación de AyA, tubo guía de 6" y su PVC de EMCALI) llevan `fuente` en la receta y el
inspector la cita sin ámbar («forma de la receta, según …»); la pared del tubo guía sigue en ámbar. Lo
prueba `the_valve_box_shapes_cite_their_source_and_the_wall_stays_amber`. **Q1:** la profundidad de la
caja sigue siendo `tapa_menos_solera_si`, sin atributo `profundidad_caja`.

**Despiece** (D24): `cuerpo`, `bridas` (2), `accionamiento`; desde F20-04, `caja_valvula` y `tubo_guia`
solo si el diseño declara `caja_valvula` y la válvula tiene cota de tapa; `pernos` y `empaques` siguen
`—` (son del catálogo de bridas).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La válvula enterrada se maniobra con llave sobre un dado de 50 mm bajo un cubre válvulas; la receta dibujaba siempre volante | [R4 anexo 4 pp. 108–109]; [R2 §6.2.1] | **hecho en F20-04**: con `caja_valvula` y cota de tapa, compuerta y mariposa llevan dado, tubo guía de PVC 6" y cubre válvulas al ras |
| P2 | Las proporciones de cuerpo y brida no siguen la serie EN 558 ni las bridas EN 1092-2 | [R8]; [R9]; [R10] | campos de catálogo `longitud_cara_a_cara_mm`, `diametro_brida_mm`, `altura_mm` por DN y PN para válvulas (D22); hasta entonces, ámbar |
| P3 | La ventosa va aislada por una válvula de corte y dentro de una cámara con drenaje | [R1 p. 40]; [R2 §6.2.3]; [R4 anexo 4 p. 105] | dibujar la compuerta de aislamiento bajo la ventosa (atributo opcional) y enlazar su `agua.arqueta` · `aire` |
| P4 | El ramal de purga sale de la batea, no horizontal | [R1 §6.4.2] | `branch_azimuth_deg` como atributo opcional o forma «hacia abajo»; con la cámara de descarga (`agua.arqueta` · `purga`) |
| P5 | Reductora, sostenedora, reguladora, alivio, flotador, altitud sin receta | [R1]; [R4 anexo 4] | receta de válvula de control (cuerpo globo con piloto) cuando haya ficha de producto leída |
| P6 | El cubre válvulas tiene anillo de apoyo de 30 mm en la base y asiento de tapa | [R4 anexo 4 p. 109] | dibujarlos cuando el catálogo de la caja dé la altura del anillo y del asiento |
| P7 | La retención en un pozo de bombeo de aguas residuales lleva indicador de posición | [R4 p. 184] | fuera de agua potable: ficha de F20-08 (bombeo) |
| P8 | Ecuador y Perú no están cubiertos | — | reunir CPE INEN 5 parte 9-1, normas EPMAPS y RNE OS.050/SEDAPAL antes de que v1 diga que cubre la región (consejo, 01/12) |
| P9 | Si la solera del diseño es el eje de la válvula y no la solera del tubo, la profundidad de la caja sale ≈ DN/2 corta o larga | — | que el plan diga qué cota trae la válvula, o que `validar` informe la diferencia con la solera de sus tubos (consejo, 01/12, Q1) |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | NDI-SE-DA-013 Criterios de diseño para redes de acueducto | EMCALI, Colombia | V5.0, 26/12/2023 | pp. 36–46 (§6.4) | https://www.emcali.com.co/documents/107516/125178/NDI-SE-DA-013.pdf |
| R2 | NCO-SE-DA-006 Instalación y/o reposición de hidrantes y sistemas para válvulas en redes secundarias | EMCALI, Colombia | V2.0, 03/03/2021 | pp. 5–19 | https://www.emcali.com.co/documents/107516/125042/NCO-SE-DA-006.pdf |
| R3 | NCO-SE-DA-010 Aspectos técnicos para instalación de válvulas | EMCALI, Colombia | V2.0, 14/09/2021 | pp. 5–10 | https://www.emcali.com.co/documents/107516/125046/NCO-SE-DA-010.pdf |
| R4 | Norma técnica para diseño y construcción de sistemas de abastecimiento de agua potable, de saneamiento y pluvial | AyA, Costa Rica | La Gaceta 22/09/2017 y 24/02/2021 | pp. 16, 21, 23, 25 y anexo 4 pp. 105–109, 184–186 (numeración impresa) | https://faolex.fao.org/docs/pdf/cos208343.pdf |
| R7 | Catálogo de abastecimiento | Sertubi, España | sin fecha | pp. 6, 10–15, 17–24 (gamas, sin medidas) | https://construnews.com/archivos/27567/catalogo_de_abastecimiento_sertubi.pdf |
| R8 | Premium 100 gate valve, flanged, PN10/16 (06/52-010) | AVK, Dinamarca | web, leída el 01/12/2026 | tabla de medidas y materiales | https://www.avkvalves.eu/en/product-finder/gate-valves/resilient-seated-gate-valves/06-52-010 |
| R9 | Double eccentric butterfly valve, PN10/16 (756/106-025) | AVK | ídem | ídem | https://avkvalves.eu/en/product-finder/butterfly-valves/double-eccentric-butterfly-valves-resilient-seated/756-106-025 |
| R10 | Swing check valve, resilient seated, PN10/16 (41/60-004) | AVK | ídem | ídem | https://www.avkvalves.eu/en/product-finder/check-valves/swing-check-valves/41-60-004 |
| R11 | Combination air valve, PN16 (701/60-010) | AVK | ídem | ídem | https://www.avkvalves.eu/en/product-finder/air-valves/air-valves/701-60-010 |
| R15 | Válvulas ventosa | Apolo, Colombia | versión 1, abril de 2018 | pp. 1–2 | https://todovalvulas.com/wp-content/uploads/2023/10/Ficha-Tecnica-Ventosa-Apolo.pdf |
| R16 | Folleto internacional agua y aguas residuales (ES) | Mueller, EE. UU. | sin fecha | p. 7 (retención y ventosas, sin medidas) | https://www.muellercompany.com/sites/muellercompany.com/files/uploads/media/12979es-international-brochure-water-and-wastewater-overview-a4_es.pdf |

Las normas AWWA C500, C508, C509, C512 y C515 e ISO 7259 se citan **a través** de EMCALI [R3 §5.4,
§5.7] y AyA [R4 pp. 184–186]: no se leyeron.

**Fuentes pendientes:**

- **Ecuador:** normas de diseño de EPMAPS/EMAAP-Q y CPE INEN 5 parte 9-1: no se encontraron en línea.
- **Perú:** RNE OS.050 y especificaciones de SEDAPAL: la copia buscada no abrió.
- **AWWA C504** (mariposa) y **AWWA C509/C515** (compuerta), **ISO 7259**: de pago; no leídas.
- **Saint-Gobain PAM** (pamline.com) e **Hidroval**: la web de PAM bloqueó la descarga (verificación
  del navegador); Hidroval no apareció en la búsqueda.
- EMCALI NCO-SE-DA-008 (cajas para válvulas) y los anexos gráficos de NDI-SE-DA-013 (planos de
  cámaras: sin texto legible).
