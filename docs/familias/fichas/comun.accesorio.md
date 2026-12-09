# Accesorios de tubería (`comun.accesorio`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.accesorio` | `codo` | `tools/blender/build_elbow.receta.json` | aprobada por el usuario el 09/12, tras el consejo del 01/12 |
| `comun.accesorio` | `tee` | `tools/blender/build_tee.receta.json` | ídem |
| `comun.accesorio` | `reduccion` | `tools/blender/build_reducer.receta.json` | ídem |
| `comun.accesorio` | `curva`, `cruz`, `ampliacion`, `union`, `tapon`, `brida`, `collarin`, `silla` | sin receta | ídem |
| `comun.accesorio` | `junta_desmontaje` | `tools/blender/build_dismantling_joint.receta.json` | borrador sin fuente leída (RD-M9, 08/12): pendiente del consejo |
| `comun.accesorio` | `adaptador_brida_espiga` | `tools/blender/build_flange_adapter.receta.json` | ídem |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Las medidas de un
> accesorio salen del catálogo del fabricante (D22): ángulo, DN y junta de cada boca e inserción.
> Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026; referencias [R#] en §9 (las mismas de
> [agua.valvula](agua.valvula.md) donde coinciden).
>
> **Fuentes de producto:** regional, Pavco Wavin (Perú y Colombia), que publica gamas pero **ninguna
> cota de accesorio legible**; no regional, Sertubi (España), también sin cotas. Normas regionales:
> EMCALI (Colombia) y AyA (Costa Rica); **faltan Ecuador y Perú**: la ficha se aprueba como borrador y
> v1 no dirá que cubre la región hasta reunirlos (consejo, 01/12; [agua.valvula](agua.valvula.md) P8).
> Las juntas de las bocas están en [tuberia.juntas](tuberia.juntas.md).
>
> **Pavco Wavin publica solo gamas** (qué ángulos y qué DN fabrica), **sin ninguna cota** de la pieza:
> de Pavco no sale ninguna medida de la receta.

## 1. Qué es

Pieza corta que une tubos y cambia la dirección (codo, curva), reparte el flujo (tee, cruz), cambia el
diámetro (reducción, ampliación), cierra un extremo (tapón, brida ciega), une dos extremos (unión) o
toma una derivación de una tubería en servicio (collarín, silla). EMCALI llama **piezas especiales**
a codos, tees, yees, reducciones y salidas laterales, y **accesorios** a tapones, bridas ciegas,
collares, abrazaderas y uniones [R2 §6.3.1].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `codo` | cambio de dirección con dos bocas; en hierro dúctil a 90°, 45°, 22° y 11°, con enchufes o bridas | [R7 p. 6] |
| `curva` | codo de radio grande; en PVC Pavco Perú, curvas termoformadas de 90°, 45°, 22° y 30° | [R5 p. 2] |
| `tee` | derivación a 90°; tee reducida cuando el ramal es menor | [R5 p. 2]; [R7 p. 6] |
| `cruz` | cuatro bocas; AyA interconecta las tuberías de las esquinas con cruces o tees | [R4 p. 23]; [R1 p. 37] |
| `reduccion`, `ampliacion` | cono entre dos DN | [R5 p. 2]; [R7 p. 6] |
| `union` | unión de montaje (tipo Dresser), multiuso o de reparación entre extremos lisos | [R1 §6.4.4.3]; [R2 §4.10]; [R7 p. 9] |
| `tapon` | cierre de extremo; en PVC, tapón inyectado con niple | [R5 p. 2] |
| `brida` | brida suelta, brida–enchufe, brida–liso, brida ciega | [R7 p. 6]; [R2 §6.3.1] |
| `collarin` | collarín de toma en carga para acometidas, de acero inoxidable o fundición | [R2 §6.3.3]; [R7 pp. 10–15] |
| `silla` | sin fuente leída en esta ronda | — |

## 2. Cuándo se usa y cuándo no

- **Codo o deflexión:** EMCALI llama pieza especial al codo que cambia el alineamiento más de 6°
  [R2 §6.3.1]; un cambio menor lo absorbe la junta (la deflexión por junta es dato del catálogo,
  D22; `validar` lo informa con `cambio_direccion`, F20-00d).
- **Codo o curva en PVC:** Pavco Perú ofrece curvas termoformadas (90°, 45°, 22°, 30°) con anillo de
  junta segura, de DN 63 a 315 [R5 p. 2]; un tubo flexible (PEAD) puede curvarse sin accesorio con el
  radio del catálogo (D22, F20-00d).
- **Tee y cruz:** en tees y cruces se especifican las válvulas de corte que aíslan cada tramo [R1
  p. 37]; un hidrante se alimenta desde una tee en HD o una tee partida [R2 §6.1.4].
- **Tapón:** cierra un extremo; en la prueba hidrostática su movimiento debe estar restringido [R6
  p. 18].
- **No es esta familia:** la válvula (`agua.valvula`), el dado de anclaje (`agua.dado_anclaje`), la
  junta del tubo ([tuberia.juntas](tuberia.juntas.md)).
- **Cómo lo distingue el agente de ingesta:** Civil 3D (Pressure Network) da el tipo de pieza y sus
  ángulos; EPANET no trae accesorios (solo nudos). Si la entrega no da el tipo, el agente **pregunta**;
  no infiere un codo de un vértice del trazado.

## 3. Partes y materiales reales

Dos productos distintos según el material, que no se mezclan: los **accesorios de PVC** (curvas,
uniones y reducciones termoformadas; tees y tapones inyectados; junta de campana con anillo) y los
**accesorios de hierro dúctil** (con enchufes de junta mecánica o con bridas PN16). La receta dibuja una
sola forma genérica para los dos (en ámbar); cada material tendrá sus cotas del catálogo (P1).

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Cuerpo (`cuerpo`) | PVC-U: curvas, uniones y reducciones termoformadas; tees de cuerpo inyectado con niples soldados; tapones inyectados con niple (Pavco Perú) | hierro dúctil con epoxi (Sertubi); acero inoxidable 304 en tee partida (EMCALI) | [R5 p. 2]; [R7 p. 6]; [R2 §6.3.2] |
| Embocaduras (`embocaduras`) | campana con anillo «junta segura» (Pavco Perú); enchufe con junta mecánica o brida PN16 (Sertubi) | — | [R5 p. 2]; [R7 p. 6] |
| Anillos o empaques (`empaques`) | SBR (Pavco Perú); brida: nitrilo, EPDM o SBR, ≥ 3,18 mm, de cara completa (EMCALI) | — | [R5 p. 2]; [R2 §6.3.2] |
| Anclaje | dado de hormigón por pieza (fuera del accesorio: `agua.dado_anclaje`) | junta acerrojada en HD | [R2 §6.1.2]; [R1 §6.4.4.4] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| **PVC (termoformado e inyectado)** | | |
| Curvas PVC-U (Pavco Perú) | 90°, 45°, 22°, 30°; DN 63, 75, 90, 110, 140, 160, 200, 250, 315 (gama, sin cotas) | [R5 p. 2] |
| Tees PVC-U (Pavco Perú) | DN 63 a 315; tees reducidas de 75 × 63 a 315 × 250 | [R5 p. 2] |
| Reducciones PVC-U (Pavco Perú) | de 75 × 63 a 315 × 250 | [R5 p. 2] |
| Tapones PVC-U (Pavco Perú) | DN 63 a 315 | [R5 p. 2] |
| Codos 90° y 45°, tees, tees reducidas y tapones de PVC presión, soldados o roscados (Pavco Colombia) | ½" a 4" (21 a 114 mm), sin cotas | [R6 p. 6] |
| **Hierro dúctil (enchufe o brida)** | | |
| Codos de hierro dúctil (Sertubi) | 90°, 45°, 22°, 11° con dos enchufes DN 60–600; con bridas DN 40–600; codo 90° con zapata | [R7 p. 6] |
| Tees y reducciones de hierro dúctil (Sertubi) | tee con dos enchufes y derivación brida PN16 de 60-40 a 350-200; tee de tres bridas DN 40–300; cono de reducción con bridas DN 80–400 | [R7 p. 6] |
| Tee partida (EMCALI) | acero inoxidable 304; 200 psi hasta 20 × 8; salidas de 10" a 18" a 150 psi; Ø interior de salida ≥ DN + ⅜" | [R2 §6.3.2] |
| Collarines (EMCALI) | DN 2" a 12", salidas ½" a 2", 150 psi | [R2 §6.3.3] |
| Cotas de los accesorios (longitud, radio, inserción) | **sin fuente**: ningún catálogo leído las publica de forma legible | — |

## 5. Cómo se construye

- Las piezas especiales se instalan en los sitios y cotas de los planos; sus uniones (soldadas,
  bridadas u otras) van con el montaje [R2 §6.3.2].
- Cada elemento se ancla por separado para que la tubería no cargue el peso de los accesorios [R2
  §6.1.2]; antes de la prueba hidrostática, los anclajes de los accesorios llevan al menos 3 días de
  curado y los tapones de los extremos tienen el movimiento restringido [R6 p. 18].
- La tee partida se prueba a 1,5 veces la presión de trabajo durante al menos 3 minutos antes de
  perforar [R2 §6.3.2].
- En PVC, las curvas, uniones y reducciones vienen con su anillo [R5 p. 2]; la unión cementada se
  hace con cemento solvente ([tuberia.juntas](tuberia.juntas.md)).

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Tipo | subtipo | sí | el agente pregunta |
| DN de las bocas | `diametro_nominal`; `dn_ramal` (tee); `dn_salida` (reducción) | sí | sin pieza |
| Material | `material` | sí | sin pieza |
| Tubos que llegan | conexiones del plan | sí (puertos) | sin pieza, con el motivo |
| Ángulo del codo | `angulo`; el dibujado sale de los tubos | no | ángulo de los tubos; `validar` lo contrasta con el catálogo |
| Catálogo del fabricante | `redes.catalogo/1` (ángulo e inserción por boca) | no | «sin especificación de fabricante» |

## 7. Medidas de la receta: clase y origen

Las tres recetas leen del catálogo el ángulo (codo) y la inserción de cada boca (D22, F20-00c); sin
catálogo, `sin_dato`.

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `dn_mm`, `branch_dn_mm`, `outlet_dn_mm`, `material`, `ports` | atributo, puertos | dato del diseño | — | — | — |
| `angle_deg` (codo) | catálogo `angulo_grados` | forma de catálogo | sin catálogo: `—` | sí: 11°, 22°, 30°, 45°, 90° según línea | [R5 p. 2]; [R7 p. 6] |
| `insertion_m` | catálogo `insercion_mm` | forma de catálogo | sin catálogo: `—` | — | — |
| `body_od_dn` | forma | forma de catálogo | 1,2 × DN | sin fuente | — |
| `socket_od_dn` | forma | forma de catálogo | 1,45 × DN | sin fuente | — |
| `socket_length_dn` | forma | forma de catálogo | 0,6 × DN | sin fuente | — |
| `bend_radius_dn` (codo) | forma | forma de catálogo | 1,0 × DN | sin fuente (Pavco muestra el radio R de la curva en el dibujo, sin cifra) | [R5 p. 2] |
| `max_arm_dn` (codo) | forma | forma de catálogo | 3,0 × DN | sin fuente | — |
| `cone_length_per_step` (reducción) | forma | forma de catálogo | 1,5 por escalón | sin fuente | — |
| `ramal_libre_deg` (tee) | contrato | convención de dibujo | 90° | — (F20-14) | — |
| `segments`, `steps_per_quarter` | forma | resolución de la malla | 24, 8 | — | — |

Decidido en F20-04 con la regla del consejo (30/11): las seis formas sin fuente llevan `sin_fuente:
true` y el inspector las muestra en ámbar.

**Despiece** (D24): `cuerpo` (1 u), `embocaduras` (no se cuentan: van con el cuerpo), `empaques` `—`
(la receta no lee la junta de cada boca).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Ninguna cota de accesorio tiene fuente | — | campos de catálogo de accesorio `longitud_mm` (centro a boca), `diametro_exterior_mm`, `radio_mm` (curva); la skill `redes-catalogo` los lee cuando el fabricante los publica |
| P2 | `curva` (radio grande, termoformada en PVC) no tiene receta | [R5 p. 2] | receta de curva (o `build_elbow` con `subtipos: [codo, curva]` y radio del catálogo) |
| P3 | `cruz` y `tapon` no tienen receta | [R4 p. 23]; [R5 p. 2] | recetas de cruz (cuatro puertos) y tapón (un puerto, `extremo_libre`) |
| P4 | La tee partida y el collarín abrazan la tubería existente; no son una tee de tres bocas | [R2 §6.3.2–6.3.3] | receta de collarín (como el de la ventosa) para `collarin` y `silla` |
| P5 | `empaques` no cuenta los anillos de cada boca | [R5 p. 2] | leer la junta de cada boca del catálogo y contarla |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | NDI-SE-DA-013 Criterios de diseño para redes de acueducto | EMCALI, Colombia | V5.0, 26/12/2023 | pp. 37, 43–44 | https://www.emcali.com.co/documents/107516/125178/NDI-SE-DA-013.pdf |
| R2 | NCO-SE-DA-006 Instalación y/o reposición de hidrantes y sistemas para válvulas | EMCALI, Colombia | V2.0, 03/03/2021 | pp. 5–6, 9–10, 14–18 | https://www.emcali.com.co/documents/107516/125042/NCO-SE-DA-006.pdf |
| R4 | Norma técnica para diseño y construcción de sistemas de abastecimiento de agua potable, de saneamiento y pluvial | AyA, Costa Rica | La Gaceta 22/09/2017 y 24/02/2021 | p. 23 (impresa) | https://faolex.fao.org/docs/pdf/cos208343.pdf |
| R5 | Ficha técnica PVC-U para agua a presión, NTP ISO 1452-2 | Pavco Wavin, Perú | edición septiembre 2025 | pp. 1–2 (componentes y tablas de curvas, tees, reducciones y tapones) | https://mediahub.wavin.com/m/374e9b4d5e52d073/original/Ficha_Tecnica_PVC-U_Pavco_Wavin.pdf |
| R6 | Manual técnico Tubosistemas PVC Presión | Pavco Wavin, Colombia | diciembre de 2023 | pp. 6, 18 | https://pavcowavin.com.co/download/10 |
| R7 | Catálogo de abastecimiento | Sertubi, España | sin fecha | pp. 6, 9–15 | https://construnews.com/archivos/27567/catalogo_de_abastecimiento_sertubi.pdf |

R5 es una imagen sin capa de texto: se leyó la página renderizada.

**Fuentes pendientes:**

- **Cotas de accesorios:** AWWA C110/C153 (hierro dúctil), ISO 2531 / EN 545, NTE INEN y NTP ISO
  1452-3 (accesorios de PVC): de pago o no encontradas.
- **Plastigama** (Ecuador): no se encontró su catálogo de accesorios de presión.
- **Saint-Gobain PAM**: la guía de accesorios (pamline.com) pidió verificación del navegador.
- **Ecuador y Perú** (normas de diseño): ver [agua.valvula](agua.valvula.md) §9.

## Junta de desmontaje y adaptador brida–espiga (RD-M9, borrador sin fuente)

Subtipos nuevos del 08/12 (D81, ratificada por el usuario el 09/12). **Ninguna fuente leída todavía:**
lo que sigue dice qué dibuja la receta y qué se pide al diseño, no cómo se construye; las cifras de
forma de las recetas van en ámbar («forma de la receta, sin fuente») hasta leer un catálogo.

| Subtipo | Qué es | Datos del diseño | Forma de la receta (ámbar) | Del catálogo (`—` en el despiece) |
|---|---|---|---|---|
| `junta_desmontaje` | pieza bridada telescópica que se monta junto a una válvula o un equipo para poder desmontarlo sin cortar la tubería | `diametro_nominal`, `material`, `longitud_cara_a_cara` (m), `diametro_brida` (mm); `espesor_brida` (mm) si lo da | cuerpo ×1,1 DN, anillo prensaestopas ×1,3 DN y 0,5 DN de largo; brida de 25 mm sin `espesor_brida` | tirantes y empaques |
| `adaptador_brida_espiga` | pieza con brida en un extremo y espiga lisa en el otro, para pasar de una válvula o pieza bridada a tubo de espiga y campana | `diametro_nominal`, `material`, `longitud_cara_a_cara` (m), `diametro_brida` (mm); `espesor_brida` (mm) si lo da | cuerpo ×1,2 DN, espiga ×1,05 DN en el 45 % del largo; brida de 25 mm sin `espesor_brida` | pernos y empaque |

La brida del adaptador va hacia el puerto de referencia del marco de puertos (el primero por flujo):
el plan no dice qué tubo llega a la brida, así que es una convención de dibujo, como el ramal libre de
la tee. Ticket: leer fichas de fabricante (hierro dúctil) y citar las cifras de forma.
