# Pozo de inspección circular (`saneamiento.pozo` · `inspeccion`)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.pozo` | `inspeccion` | `tools/blender/build_manhole.receta.json` | aprobada por el usuario el 30/11/2026 (F20-01); receta ajustada a la ficha en F20-02, pendiente de aprobar sus capturas |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9.

## 1. Qué es

Estructura vertical, normalmente cilíndrica, que une tramos de alcantarillado y da acceso desde la
superficie para inspeccionarlos y limpiarlos [R1, «Cámara o pozo de inspección», glosario]. En el
fondo lleva una **cañuela** (media caña) que orienta el flujo [R1 art. 154.6] y, a los lados, la
banqueta donde se para el operario [R3 p. 55].

Nombres: pozo o cámara de inspección (Colombia, Ecuador), pozo de visita (México), buzón (Perú),
pozo de registro (España).

## 2. Cuándo se usa y cuándo no

**Se usa** (Colombia, [R1 art. 154.1]): al inicio de la red; en los cambios de dirección; en los
cambios de diámetro, material y pendiente; en la confluencia de más de dos tuberías; y a una
distancia máxima de 120 m en tramos con aportes y 300 m en interceptores y emisarios sin aportes. La
especificación de ESSMAR repite los casos y deja la distancia a la empresa [R2 §5.3].

México recomienda separaciones según el diámetro del tramo [R3 p. 71]:

| Diámetro del tramo | Separación máxima recomendada |
|---|---|
| 20 a 61 cm | 125 m |
| > 61 y ≤ 122 cm | 150 m |
| > 122 y ≤ 305 cm | 175 m |

(ampliables hasta un 10 % por los cruces de calles; el Reglamento de Construcciones del D. F. da
otras: 125–135 m, 175–190 m y 250–275 m [R3 p. 71, tabla 3.3]).

**Número de tubos y ángulos:** como máximo cuatro tubos, y el ángulo entre la entrada dominante y la
salida no menor de 90° [R2 §5.2]; en México, como máximo tres tubos que descargan y uno de salida
[R3 p. 71]; en Colombia, evitar deflexiones entre entrada y salida mayores de 90° y entradas
opuestas entre sí [R1 art. 154.2].

**No es este subtipo:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| Desnivel entre la batea de entrada y la de salida mayor de 0,75 m | [R1 art. 155.1] | `saneamiento.pozo` · `caida_exterior`, `caida_interior` o `caida_escalonada` |
| Tubos de más de 900 mm o profundidad mayor de 7,0 m (rasante a batea más baja): diseño hidráulico y estructural propio | [R1 art. 154.3] | `saneamiento.camara` · `inspeccion_rectangular` (solo existe allí: decidido por el consejo (30/11), pendiente de ratificar por el usuario) |
| Estructura sin ingreso de personas, solo para equipos (Ø interno mínimo 0,6 m) | [R1 art. 154.3] | `saneamiento.caja` · `inspeccion` |
| Inicio de tramo con boca de inspección y limpieza (Ø ≥ 200 mm) | [R1 art. 154.4] | `saneamiento.pozo` · `limpieza` |
| Velocidad de entrada > 5 m/s: disipación de energía | [R1 art. 154.8] | `saneamiento.pozo` · `disipador` |

**Pistas para el agente de ingesta:** nodo de SWMM o de Civil 3D con tapa y solera, cilíndrico, sin
dato de caída o con desnivel entre bateas de 0,75 m o menos → `inspeccion`. Si la entrega da un
desnivel mayor y no dice el tipo de caída, el agente **pregunta** (no elige entre exterior, interior
o escalonada). Si es rectangular (largo y ancho), es `saneamiento.camara` · `inspeccion_rectangular`. El agente no calcula
el desnivel para decidir: usa las cotas que trae la entrega y, si faltan, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Plantilla de asiento | material base compactado al 95 % Proctor, ≥ 10 cm; de hormigón armado en terreno blando | — | [R3 p. 55] |
| Losa de fondo (solera) | hormigón armado impermeabilizado f'c 28 MPa | prefabricada como «base» con arranque del fuste | [R2 §5.4.1]; [R4] |
| Cañuela y banqueta | hormigón 24,5 MPa esmaltado con cemento; o mortero | en pozos de PEAD vienen moldeadas de fábrica | [R2 §5.4.2]; [R3 pp. 51, 55] |
| Cuerpo (fuste) | hormigón armado vaciado en sitio, o anillos prefabricados de hormigón | PEAD, poliéster reforzado con fibra de vidrio, concreto polimérico | [R2 §5.4.3]; [R3 p. 50]; [R4] |
| Cono de reducción | hormigón armado; concéntrico o excéntrico (asimétrico) | sin cono en pozos someros: losa superior plana | [R2 §5.4.5]; [R3 p. 49]; [R4] |
| Módulo o anillo de ajuste | hormigón prefabricado, 10 cm | — | [R4] |
| Losa superior o de reparto alrededor de la boca | hormigón armado 28 MPa, 0,20 m | hormigón en masa 150 × 150 × 20 cm | [R2 §5.4.6]; [R4] |
| Escalones (peldaños, pates) | varilla corrugada n.º 5 con pintura epóxica | polipropileno en U; acero o fundición plastificados | [R2 §5.4.4]; [R4]; [R3 p. 55] |
| Marco (aro, brocal) | fundición dúctil, fundido en la losa superior | — | [R2 §5.4.6]; [R4]; [R3 p. 49] |
| Tapa | fundición dúctil o polipropileno de alto impacto; para tráfico pesado | fundición, concreto, polietileno, con respiraderos | [R2 §5.4.7]; [R3 p. 55]; [R4] |
| Junta tubo–pozo | sello hermético; junta de caucho EPDM (EN 681-1) | manga de empotramiento de poliuretano; unión de campana con anillo elastomérico | [R2 §5.4.3]; [R4]; [R3 pp. 50, 54] |
| Banda de estanqueidad en juntas frías | banda termoplástica de PVC | — | [R2 §5.4.1] |
| Junta entre anillos prefabricados | junta de estanquidad | — | [R5 p. 46] |
| Revestimiento interior | pintura epóxica resistente a aguas residuales | — | [R2 §5.4.3] |

## 4. Rangos habituales

**Diámetro interior según el mayor tubo conectado:**

| Mayor tubo conectado | Ø interior | Fuente |
|---|---|---|
| 200 a 500 mm | 1,20 m | Colombia [R1 art. 154.3, tabla 19]; [R2 §5.4, tabla 1] |
| > 500 hasta 750 mm | 1,50 m | [R1 tabla 19] |
| > 750 hasta 900 mm | 1,80 m | [R1 tabla 19] |
| hasta 0,76 m (entronques hasta 0,45 m) | 1,00 m («pozo común») | México [R3 p. 55] |
| > 0,76 hasta 1,07 m / hasta 1,22 m / > 1,50 m | 1,50 / 1,80 / 2,00 m («pozo especial») | [R3 p. 55, tabla 2.30] |
| — | 1,20 m (pozo prefabricado de hormigón armado, ejemplo) | España [R4] |

Las dos regiones no coinciden para un mismo tubo (1,20 m en Colombia y 1,00 m en México para tubos de
hasta 500 mm): la ficha no elige, el diámetro es **dato del diseño**.

**Otras medidas:**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Profundidad | hasta 7,0 m sin diseño especial (rasante a batea) | [R1 art. 154.3] |
| Profundidad (ítems de pago) | de 1,00 a 9,00 m | [R2 §12] |
| Tolerancias de obra | ± 5 mm en dimensiones; verticalidad 2 % | [R2 §9] |
| Losa de fondo: espesor | ≥ 0,20 m; 0,25 m en el ejemplo prefabricado | [R2 §5.4.1]; [R4] |
| Losa de fondo: Ø exterior | 1,80 m para Ø interior 1,20 m (2,10 / 2,40 / 2,60 / 2,80 m para 1,50 / 1,80 / 2,00 / 2,20 m) | [R2 tabla 2] |
| Pared del fuste | 16 cm en la base prefabricada del ejemplo | [R4] |
| Cañuela | semicircular, 3/4 del diámetro del tubo al que entrega; banqueta con pendiente del 5 % hacia ella | [R2 §5.4.2] |
| Cañuela (Colombia) | ancho según la sección mínima que lleva el caudal de diseño, o sección en U que confina el tubo | [R1 art. 154.6] |
| Cono | se construye si el pozo mide más de 1,45 m; concéntrico, 0,20 m de espesor, altura ≥ 0,80 m | [R2 §5.4.5] |
| Cono prefabricado (ejemplo) | asimétrico, de Ø 120 a 60 cm, 1,20 m de alto | [R4] |
| Anillo prefabricado (ejemplo) | 1,00 m de alto | [R4] |
| Losa superior | 0,20 m; Ø 1,50 m con cono, Ø exterior del fuste sin cono | [R2 §5.4.6] |
| Boca (paso libre de la tapa) | 600 mm | [R4]; 600 mm en pozo tangencial [R3 p. 56, tabla 2.32: fila de pozo tangencial, aplicada por analogía; consejo de F20-09, Q4] |
| Marco | Ø exterior 850 mm | [R4] |
| Tapa: clase de carga | D-400 (EN 124) en calzada; «tráfico pesado» | [R4]; [R2 §5.4.7] |
| Escalones | cada 0,25 m, el primero a 0,25 m sobre la cañuela, hasta la tapa | [R2 §5.4.4] |
| Escalón (pate) | polipropileno en U de 330 × 160 mm | [R4] |
| Prueba de estanqueidad | descenso de la columna de agua ≤ 2 % | [R2 §8] |
| Cañuela (Quito) | altura del canal h = ½ D | Ecuador [R7 §4.2.18, p. 47] |
| Cañuela (Ecuador) | sección en U, prolongación de la tubería; banqueta al 4 % hacia el canal central | [R8 §5.2.3.7, p. 192] |
| Escalones (Ecuador) | no se recomiendan peldaños: escaleras portátiles | [R8 §5.2.3.6, p. 192] |
| Boca y cono (Ecuador) | abertura ≥ 0,60 m, preferiblemente tronco de cono excéntrico (sin altura) | [R8 §5.2.3.3, p. 191] |
| Ø interior (Perú) | 1,20 m para tubos de hasta 800 mm; 1,50 m hasta 1200 mm; tapa de acceso de 0,60 m | [R6 §4.8, p. 7] |
| Cono prefabricado PEAD (Colombia, fabricante) | cámara de 1000 mm: concéntrico 0,710 m, excéntrico 0,905 m | [R9 p. 9] |

Las fuentes de F20-02 (R6–R9) discrepan con las de la receta en dos puntos: la cañuela de Quito
mide ½ D y la de ESSMAR 3/4 D; la banqueta de INEN va al 4 % y la de ESSMAR al 5 %. La ficha no elige.
Decidido por el consejo (30/11), pendiente de ratificar por el usuario (Q2): la receta dibuja ESSMAR
(¾ D, 5 %) como `forma` en ámbar, y el diseño puede dar los suyos con `relacion_canal` y
`pendiente_banqueta` (§6, §7); no hay elección por región.

## 5. Cómo se construye

**Vaciado en sitio** [R2 §7]: replanteo; corte del pavimento; excavación con entibado y control de
aguas; armado y vaciado de la losa de fondo con banda de PVC en la junta fría; armado y vaciado de
muros, cono y losa superior (28 MPa, con formaleta); peldaños; cañuelas esmaltadas; acabado y pintura
epóxica interior; prueba de estanqueidad antes de recibir [R2 §8]. El marco queda fundido en la losa
superior, que se apoya sobre un anillo de 2,00 m de material compactado o subbase [R2 §5.4.6–5.4.7].
La tapa abre hacia aguas arriba [R2 §5.4.7].

**Prefabricado** [R4; R3 pp. 50–51]: solera de hormigón armado; base prefabricada con las
perforaciones y juntas EPDM para los colectores; anillos y cono asimétrico apilados con junta de
estanquidad [R5 p. 46]; módulo de ajuste; losa de hormigón alrededor de la boca; marco y tapa; pates;
pruebas de servicio. En hormigón, las perforaciones para los tubos se hacen en fábrica [R3 p. 50]; en
PEAD la base viene sellada con el cuerpo y las medias cañas moldeadas [R3 p. 51]. Normas de producto:
EN 1917 y su complemento UNE 127917 en España [R5]; NMX-C-413-ONNCCE en México [R3 p. 50].

**Unión con el tubo:** sistema que absorba los movimientos diferenciales entre tubo y estructura,
según el material y el fabricante [R1 art. 154.5]; estructura impermeabilizada por dentro y por fuera
[R1 art. 154.10].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Diámetro interior | `diametro_interior` | sí | `—`; queda la pieza de respaldo (F18-12) |
| Cota de tapa y cota de solera | `cota_tapa`, `cota_solera` | sí (dan `depth_m`) | sin profundidad no se hornea |
| Espesor de pared | `espesor_pared` | sí | `—`; la receta no lo supone |
| Material del cuerpo | `material` | sí | `—` |
| Tubos que llegan, con su cota de batea y DN | `conexiones` (tramos del plan) | para las anclas y la cañuela | `sin_ancla` y `W_SIN_ANCLA` |
| Número de entradas y salidas | `numero_entradas`, `numero_salidas` | no | `—` |
| Cota de terreno | `cota_terreno` | no | — |
| Sistema constructivo: vaciado en sitio o prefabricado (adaptable al sitio) | `sistema_constructivo` (`fundido` / `prefabricado`) | no | cuerpo de una pieza; los anillos salen `—` en el despiece con el motivo y el inspector dice «sin dato del diseño». Nunca se supone el sistema |
| Tipo de cono (adaptable al sitio) | `tipo_cono` (`excentrico` / `concentrico`, F20-02) | no | forma de la receta (excéntrico); el inspector lo dice |
| Tapa: paso libre (adaptable al sitio) | `diametro_tapa` (mm): **el paso libre** de la boca, no el Ø exterior del marco, que es un dato aparte del catálogo (consejo, Q3) | no | forma de la receta (600 mm); el inspector lo dice |
| Tapa: clase de carga (adaptable al sitio) | `tipo_tapa` (`peatonal` / `vehicular_ligera` / `vehicular_pesada`) | no | sin clase en el despiece; el inspector dice «sin dato del diseño» |
| Material de los escalones (dato del producto, D22) | `material_escalones` (F20-02) | no | `sin_dato`: `—` en el despiece y «sin dato del diseño» en el inspector; la receta ya no supone polipropileno (consejo) |
| Altura de la base prefabricada (adaptable al sitio) | `altura_base` (m) (consejo, Q1) | no | forma de la receta «sin fuente»: lo que dejan los anillos enteros; el inspector lo dice en ámbar. Si la altura del diseño deja un hueco que ningún anillo entero llena, no se hornea (no se estira nada) |
| Altura de la cañuela sobre la batea, en DN de la salida (adaptable al sitio) | `relacion_canal` (consejo, Q2) | no | forma de la receta: 0,75 (ESSMAR), en ámbar |
| Pendiente de la banqueta, m/m (adaptable al sitio) | `pendiente_banqueta` (consejo, Q2) | no | forma de la receta: 0,05 (ESSMAR), en ámbar |

## 7. Medidas de la receta: clase y origen

Tabla al día con la receta de F20-02. Una medida **adaptable al sitio** es un `atributo_opcional`:
si el diseño trae el atributo, la receta lo usa; si no, dibuja con su `forma` (o sin el dato) y el
inspector lo dice en «Pieza horneada» (D20). Una `forma` no es un valor por defecto del diseño: es
el dibujo declarado de la receta, con su fuente o «sin fuente».

Decidido por el consejo (30/11), pendiente de ratificar por el usuario: toda medida sin fuente se
marca «forma, sin fuente» en esta tabla y `sin_fuente: true` en la receta; el inspector la muestra
en ámbar como «forma de la receta, sin fuente». Las que tienen fuente (escalones cada 0,25 m, losa
de fondo DI + 0,60 m, cono, anillos, cañuela y banqueta de ESSMAR) la conservan.

| Parámetro de la receta | `desde` | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `inner_diameter_m` | atributo `diametro_interior` | dato del diseño | — | — | [R1 tabla 19]; [R3 p. 55] |
| `depth_m` | `tapa_menos_solera` | dato del diseño | — | — | [R1 art. 154.3] |
| `wall_thickness_m` | atributo `espesor_pared` | dato del diseño | — | — | [R4] (16 cm) |
| `body_material` | atributo `material` | dato del diseño | — | — | [R2]; [R3 p. 50] |
| `connections` | `conexiones` | dato del diseño | — | — | — |
| `construction_system` | atributo opcional `sistema_constructivo` | adaptable al sitio | sin dato: cuerpo de una pieza | sí (vaciado en sitio o prefabricado) | [R2 §7]; [R4] |
| `cone_type` | atributo opcional `tipo_cono` | adaptable al sitio | excéntrico: **forma, sin fuente** (las fuentes dan los dos tipos; ninguna elige el excéntrico) | sí (concéntrico o excéntrico) | [R3 p. 49]; [R2 §5.4.5]; [R4] |
| `cover_diameter_mm` | atributo opcional `diametro_tapa` | adaptable al sitio | 600 mm de **paso libre** (consejo, Q3); el Ø exterior del marco es otro dato del catálogo | sí: 600 mm de paso libre | [R4]; [R3 p. 56, tabla 2.32: fila de pozo tangencial, aplicada por analogía] |
| `cover_class` | atributo opcional `tipo_tapa` | adaptable al sitio | sin dato (el despiece no pone clase) | — (D-400 en calzada en el ejemplo) | [R4]; [R2 §5.4.7] |
| `step_material` | atributo opcional `material_escalones` | dato del producto (D22) | sin dato: `—` en el despiece (consejo) | — (PP, acero con epoxi, fundición plastificada según las fuentes) | [R4]; [R2 §5.4.4]; [R3 p. 55] |
| `precast_base_height_m` | atributo opcional `altura_base` | adaptable al sitio | **forma, sin fuente**: lo que dejan los anillos enteros (entre 1 y 2 alturas de anillo) | sin fuente (el ejemplo no da la altura de la base) | — |
| `channel_depth_ratio` | atributo opcional `relacion_canal` | adaptable al sitio | 0,75: cañuela semicircular con paredes hasta 3/4 del DN de la salida | sí; ½ D en Quito [R7] | [R2 §5.4.2] |
| `bench_slope` | atributo opcional `pendiente_banqueta` | adaptable al sitio | 5 % desde el borde de la cañuela | sí; 4 % en INEN [R8] | [R2 §5.4.2] |
| `origins` | `origenes` | (rótulo) | de dónde salió cada atributo opcional | — | D20 |
| `base_thickness_m` | forma | adaptable al sitio | 0,20 m | sí (≥ 0,20 m; 0,25 m en el ejemplo) | [R2 §5.4.1]; [R4] |
| `base_projection_m` | forma | adaptable al sitio | 0,30 m por lado desde la cara interior (Ø losa = DI + 0,60 m) | sí: 1,80 / 2,10 / 2,40 / 2,60 / 2,80 m para DI 1,20 / 1,50 / 1,80 / 2,00 / 2,20 m | [R2 tabla 2] |
| `cone_min_depth_m` | forma | forma de catálogo | 1,45 m: cono solo en un pozo más profundo; si no, la losa superior cierra el fuste | sí | [R2 §5.4.5] |
| `cast_cone_height_m` | forma | forma de catálogo | 0,80 m (vaciado en sitio y sin dato del sistema) | sí (altura ≥ 0,80 m) | [R2 §5.4.5] |
| `precast_cone_height_m` | forma | forma de catálogo | 1,20 m | sí (cono prefabricado del ejemplo) | [R4] |
| `precast_ring_height_m` | forma | forma de catálogo | 1,00 m | sí (anillo del ejemplo) | [R4] |
| `adjusting_ring_height_m` | forma | forma de catálogo | 0,10 m, solo en prefabricado | sí (módulo de ajuste) | [R4] |
| `top_slab_thickness_m` | forma | adaptable al sitio | 0,20 m | sí | [R2 §5.4.6]; [R4] |
| `top_slab_projection_m` | forma | adaptable al sitio | **forma, sin fuente**: con cono, la losa vuela 0,15 m sobre la cara exterior del fuste y se centra en él (Ø = DI + 2 × espesor + 0,30 m; nunca menor que el cuerpo, consejo); sin cono, cierra el fuste a ras | ESSMAR da Ø 1,50 m con cono, que para DI 1,20 m y pared 0,15 m quedaría a ras del cuerpo; el ejemplo de España es cuadrado de 150 × 150 cm | [R2 §5.4.6]; [R4] |
| `frame_height_m` | forma | forma de catálogo | 0,10 m, empotrado en la losa superior: **forma, sin fuente** | sin fuente (marco fundido en la losa [R2 §5.4.6]) | — |
| `frame_width_m` | forma | forma de catálogo | 0,08 m: **forma, sin fuente** | no: Ø exterior 850 mm en el ejemplo (es dato del catálogo, Q3) | [R4] |
| `frame_seat_m` | forma | forma de catálogo | 0,03 m: **forma, sin fuente** | sin fuente | — |
| `cover_thickness_m` | forma | forma de catálogo | 0,05 m: **forma, sin fuente** | sin fuente | — |
| `cover_clearance_m` | forma | forma de catálogo | 0,005 m: **forma, sin fuente** | sin fuente | — |
| `cover_material` | forma | adaptable al sitio | fundición | sí (fundición dúctil, polipropileno, concreto, polietileno) | [R2 §5.4.7]; [R3 p. 55]; [R4] |
| `step_first_height_m` | forma | forma de catálogo | 0,25 m sobre la banqueta (borde de la cañuela); sin banqueta, sobre la solera | sí (0,25 m sobre la cañuela) | [R2 §5.4.4] |
| `step_spacing_m` | forma | forma de catálogo | 0,25 m | sí | [R2 §5.4.4] |
| `step_top_clearance_m` | forma | forma de catálogo | 0,25 m bajo el arranque del cono superior: **forma, sin fuente** | sin fuente («hasta la tapa» [R2]) | [R2 §5.4.4] |
| `step_width_m` | forma | forma de catálogo | 0,30 m: **forma, sin fuente** | cerca: pate de 330 mm | [R4] |
| `step_projection_m` | forma | forma de catálogo | 0,15 m: **forma, sin fuente** | cerca: pate de 160 mm | [R4] |
| `step_embed_m` | forma | forma de catálogo | 0,05 m: **forma, sin fuente** | sin fuente | — |
| `step_bar_m` | forma | forma de catálogo | 25 mm: **forma, sin fuente** | cerca: varilla n.º 5 (5/8", ≈ 16 mm) | [R2 §5.4.4] |
| `segments` | forma | forma de catálogo | 48 (96 alrededor en la banqueta) | (dibujo, no obra) | — |

**Componentes del despiece** (`despiece` del contrato, D24):

| Componente | Medida | Cuándo sale |
|---|---|---|
| `losa_fondo` | volumen | siempre |
| `cuerpo` | volumen | vaciado en sitio o sin dato del sistema |
| `cono` | volumen | vaciado en sitio o sin dato, si el pozo lleva cono |
| `base_prefabricada` | piezas | prefabricado |
| `anillos` | piezas | prefabricado; sin dato del sistema, `—` con el motivo (`cantidades --grupo despiece` conserva el `—` y el motivo) |
| `cono_prefabricado`, `ajuste` | piezas | prefabricado con cono |
| `losa_superior` | volumen | siempre (de reparto con cono; cierre del fuste sin cono) |
| `banqueta` | volumen | si hay salida con DN |
| `escalones` | piezas | si caben; sin `material_escalones`, material `—` |
| `marco`, `tapa` | piezas | siempre, con la clase de `tipo_tapa` si el diseño la trae |

La cama de apoyo bajo la losa de fondo no se dibuja ni entra en el despiece (D20, D4).

## 8. Qué cambia en la receta (tickets propuestos)

Propuestas de F20-01. Tras aprobar la ficha (30/11), F20-02 hizo P1–P3 y P5–P9 en la receta; P4 y
P10 siguen abiertos.

| # | Diferencia con la obra real | Fuente | Propuesta | Estado |
|---|---|---|---|---|
| P1 | El cuerpo es un sólido único (losa + fuste + cono); el prefabricado son base, anillos de 1,00 m y cono apilados con junta | [R4]; [R5 p. 46]; [R3 p. 49] | atributo `sistema_constructivo` (docs/20 §5) y, si es prefabricado, anillos y juntas como objetos con nombre y componentes del despiece | hecho en F20-02 (base, anillos y cono prefabricados); **las juntas entre anillos no se dibujan ni se cuentan** (sin medida de fuente) |
| P2 | No hay módulo o anillos de ajuste entre cono y marco | [R4] | parte `ajuste` (forma de catálogo) | hecho en F20-02 (prefabricado) |
| P3 | No hay losa superior o de reparto alrededor de la boca | [R2 §5.4.6]; [R4] | parte `losa_superior` (adaptable al sitio: 0,20 m; Ø 1,50 m o 150 × 150 cm) | hecho en F20-02 (circular, Ø 1,50 m) |
| P4 | Los tubos no tienen junta ni manguito en la pared (EPDM, manga de poliuretano) | [R4]; [R3 p. 54]; [R1 art. 154.5] | componente `junta_conexion` por tubo, del catálogo del fabricante (D22) si lo publica | F20-03: ficha [`tuberia.union-pozo.md`](tuberia.union-pozo.md); la receta dibuja un collar por tubo solo si el diseño declara `junta_conexion` (forma sin fuente, en ámbar) |
| P5 | Cañuela de fondo plano y alto DN/2, solo para la salida; las entradas no tienen canal | [R2 §5.4.2]; [R3 p. 55] | sección semicircular; canal por cada entrada hasta la salida; banqueta con pendiente hacia la cañuela | hecho en F20-02 |
| P6 | Cono de 0,60 m, por debajo de las fuentes (≥ 0,80 m; 1,20 m) | [R2 §5.4.5]; [R4] | revisar la forma con el usuario | hecho en F20-02: 0,80 m vaciado en sitio, 1,20 m prefabricado; sin cono si el pozo mide ≤ 1,45 m |
| P7 | Escalones a 0,40 m + cada 0,30 m; las fuentes dan 0,25 / 0,25 m | [R2 §5.4.4] | revisar la forma; el paso real lo da el pate del fabricante | hecho en F20-02 (0,25 / 0,25 m) |
| P8 | La tapa no tiene clase de carga ni diámetro propios | [R4]; [R2 §5.4.7] | atributos `diametro_tapa` y `tipo_tapa` (docs/20 §5), o `comun.tapa` con `clase_carga` | hecho en F20-02 (`diametro_tapa`, `tipo_tapa`) |
| P9 | Losa de fondo: Ø exterior 1,70 m frente a 1,80 m de la especificación para DI 1,20 m | [R2 tabla 2] | revisar `base_overhang_m` | hecho en F20-02 (`base_projection_m` = 0,30 m desde la cara interior) |
| P10 | No se dibujan banda de PVC en la junta fría, revestimiento epóxico ni plantilla de asiento | [R2 §5.4.1, §5.4.3]; [R3 p. 55] | solo despiece (F20-10), sin geometría | la plantilla de asiento queda fuera por decisión del usuario (D20, D4); banda y revestimiento, abiertos |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Resolución 0330 de 2017, Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico (RAS) | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 08/06/2017, texto compilado con las modificaciones (art. 154 corregido por el art. 9 de la Res. 908 de 2021) | arts. 154 (tabla 19) y 155 (tabla 20); glosario | https://normas.cra.gov.co/gestor/docs/resolucion_minviviendact_0330_2017.htm |
| R2 | ETC-ALC-03-5 Pozos de inspección vaciados en sitio | ESSMAR E.S.P. (Santa Marta), Colombia | 30/05/2023, revisión 0 | §§ 1–12, tablas 1 y 2 (pp. 1–12) | https://essmar.gov.co/sites/default/files/2025-08/ETC-ALC-03-5%20%5BPozos%20de%20inspecci%C3%B3n%20vaciados%20en%20sitio%5D.pdf |
| R3 | Manual de Agua Potable, Alcantarillado y Saneamiento (MAPAS): Alcantarillado sanitario | CONAGUA, México | diciembre de 2009 (hay edición 2015, libro 20, no leída) | pp. 49–56 (§2.2.2, tablas 2.30–2.32, fig. 2.31–2.42) y p. 71 (§3.1.6.1, tabla 3.3); páginas impresas | https://agua.org.mx/wp-content/uploads/2019/09/SGAPDS-29.pdf |
| R4 | IUS055 Pozo de registro prefabricado de hormigón armado | Generador de precios de la construcción, CYPE Ingenieros, España | página web sin fecha (consultada 30/11/2026) | descripción, justificación, pliego y normas (UNE-EN 1917, UNE-EN 124, UNE-EN 681-1) | https://generadordeprecios.info/espacios_urbanos/Instalaciones/Urbanas/Redes_de_saneamiento/IUS055_Pozo_de_registro_prefabricado_de_ho.html |
| R5 | López Vidal, A. y Rodríguez Soalleiro, J. «Evolución reglamentaria de los pozos de hormigón para saneamiento» | Tecnoaqua n.º 15 / Andece, España | septiembre–octubre de 2015 | pp. 46–51 | https://www.andece.org/images/BIBLIOTECA/pozos_registro_tecnoaqua.pdf |
| R6 | RNE OS.070 Redes de aguas residuales | Ministerio de Vivienda, Perú | versión 2009 (copia del ICG) | §4.8, p. 7 | https://cdn-web.construccion.org/normas/rne2012/rne2006/files/titulo2/03_OS/RNE2009_OS_070.pdf |
| R7 | Normas de diseño de sistemas de alcantarillado | EMAAP-Q (Quito), Ecuador | 2009 | §4.2.18, p. 47 | https://www.aguaquito.gob.ec/Alojamientos/PROYECTO%20LA%20MERCED/ANEXO%202%20NORMAS_ALCANTARILLADO_EMAAP.pdf |
| R8 | CPE INEN 5 Parte 9-1:1992 | INEN, Ecuador | 1992 (copia de Public.Resource.Org) | §5.2.3.3–5.2.3.9, pp. 191–192 | https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf |
| R9 | Manual técnico NOVACAM (cámara de inspección de PEAD) | Pavco Wavin, Colombia | marzo de 2026 | p. 9 | https://pavcowavin.com.co/download/219 |

**Fuentes pendientes** (buscadas, no se pudieron abrir o no se encontró el original):

- OS.070, INEN y EMAAP-Q: leídos en F20-02 (R6–R8). El PDF de gob.pe sigue dando 403; se usó la copia del ICG.
- **Manual de fabricante de pozo prefabricado de hormigón** de la región (NMX-C-413, EN 1917): sigue sin hallarse abierto; R9 es de PEAD. Se leyeron planos de dos prefabricadores de EE. UU. (ASTM C478) que no se citan como fuente de la región.
- **EN 124** (clases de tapa) y **EN 13101** (pates) en su texto original: de pago; se citan solo a
  través de R2 y R4.
