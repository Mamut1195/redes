# Sumidero (`saneamiento.sumidero` · todos sus subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.sumidero` | `calzada` (boca de lobo) | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `rejilla` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `cuneta` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `combinado` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `acera` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `patio` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `boca_tormenta` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.sumidero` | `tipo_ranura` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Una ficha para los ocho subtipos: todos son una
> cámara pequeña con una entrada (rejilla horizontal, abertura en el bordillo o ranura) y un tubo de
> conexión; cambia la entrada.

## 1. Qué es

Estructura que capta el agua que corre por las cunetas de la calle y la descarga en la red de
alcantarillado pluvial o combinado [R1 §5.3.21, p. 101]; [R2 §3.46]. Se reconoce por la rejilla de
hierro fundido en la calzada o la boca en el bordillo, con una cámara debajo y un tubo («nexo») hacia
un pozo o colector [R1 pp. 102–106].

Tipos según la entrada [R1 §5.3.21, pp. 101–107]:

| Tipo de la fuente | Qué es | Subtipo del registro |
|---|---|---|
| Horizontal transversal | reja de hierro fundido a lo ancho de la calzada sobre un canal de recolección que termina en una cámara de inspección; con o sin depresión | `rejilla` (o `calzada` si la entrega lo llama así) |
| Horizontal en solera de cuneta | abertura rectangular en la cuneta con reja; el agua cae a una cámara y de ahí al nexo | `calzada`, `cuneta` |
| Vertical (en bordillo) | abertura en la pared del bordillo; menos tapona y molesta menos al tránsito | `boca_tormenta`, `acera` |
| Combinado | abertura en el bordillo y reja en la cuneta; la abertura vertical evita que la basura tape la reja | `combinado` |

`patio` (sumidero de un predio) y `tipo_ranura` (canal de ranura continua) no aparecen en las fuentes
leídas: sin fuente.

Nombres: sumidero (Colombia, Ecuador), boca de tormenta, boca de lobo, imbornal (España), coladera
pluvial (México).

## 2. Cuándo se usa y cuándo no

- **Dónde:** antes de los cruces de vías y de las zonas de paso de peatones, donde se reduce la
  pendiente de la vía, en puntos bajos y depresiones [R3 art. 156.1]; cuando el agua en la vía excede
  la capacidad de la cuneta, en los puntos bajos y donde la forma de calles y manzanas lo pida
  [R2 §5.2.4.6]; en número y ubicación que garanticen que entre todo el caudal [R1 p. 101].
- **Qué tipo según la calle (Quito):** con pendiente longitudinal > 5 %, sumideros en solera de cuneta,
  con o sin depresión; si hay riesgo de basura, mixto [R1 p. 101]. En puntos bajos, de bordillo o
  combinados, por el riesgo de que se tape la reja en la solera [R1 p. 102]. Rejas transversales sin
  depresión en calzadas de mucho tránsito o pendiente fuerte; con depresión en calzadas de poco
  tránsito y poca pendiente [R1 p. 103].
- **Olores:** todo sumidero lleva clapeta, cierre hidráulico u otra estructura que impida la salida de
  gases [R1 p. 101]; en sistemas combinados, válvula de clapeta contra el reflujo y cierre hidráulico
  [R1 §6.2, p. 139]; en Colombia, los conectados a pozos de alcantarillado combinado [R3 art. 156.4].
- **El tipo y las dimensiones los justifica quien diseña** [R2 §5.2.4.8].

**No es este subtipo:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| Cuneta o canal que lleva el agua hasta el sumidero | [R2 §5.2.4.4] | `saneamiento.canal` (`cuneta_v`, `cuneta_u`, …) |
| Caja domiciliaria de un predio | [R2 §5.2.3.11] | `saneamiento.caja` · `revision` |
| Rejilla de una planta o de un aliviadero | [R3 art. 160.1] | `comun.reja`; `saneamiento.descarga` · `cso_reja` |

**Pistas para el agente de ingesta:** nodo pluvial en el borde de la calzada con nota «sumidero»,
«SUM», «boca de tormenta», «inlet» (SWMM, Civil 3D *Structure* de tipo *inlet*). El tipo de entrada
(reja en la cuneta, abertura en el bordillo o ambas) lo da casi siempre el detalle tipo de la entrega;
si no, el agente **pregunta**. El agente no decide el tipo por la pendiente de la calle.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Rejilla (reja) | hierro fundido | fundición dúctil normalizada, clase C-250 (EN 124), abatible y antirrobo | [R1 p. 102]; [R4] |
| Marco de la rejilla | fundición del mismo tipo que la rejilla, enrasado al pavimento | — | [R4] |
| Abertura en el bordillo (boca) | concreto del bordillo | — | [R1 p. 106] |
| Cámara (caja) del sumidero | concreto; prefabricado de concreto fck 25 MPa en el ejemplo | — | [R4] |
| Solera o plantilla | concreto en masa de 10 cm (HM-20) en el ejemplo | — | [R4] |
| Clapeta o cierre hidráulico | — | válvula de clapeta, sello hidráulico | [R1 pp. 101, 139] |
| Tubo de conexión (nexo) al pozo o colector | — | — | [R1 p. 102]; [R3 art. 156.5] |
| Tapa de inspección de la cámara | — | — | [R1 esquema 5.3.21.2, p. 105] (rótulos) |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Tubo de conexión: diámetro | ≥ 200 mm (Quito); ≥ 215 mm interno real (Colombia) | [R1 p. 102]; [R3 art. 156.5] |
| Tubo de conexión: pendiente y largo | ≥ 2,0 %; ≤ 15 m | [R3 art. 156.5] |
| Cuneta | profundidad máx. 15 cm y ancho 60 cm en vías rápidas sin estacionamiento; hasta 1 m de ancho con estacionamiento | [R2 §5.2.4.4] |
| Pendiente de la cuneta | ≥ 4 % recomendada; transversal de la calle ≥ 1 % | [R2 §5.2.4.3] |
| Sumidero combinado de un módulo (esquema) | rejilla de largo L; cotas 0,150 / 0,700 / 0,150 m (1,000 m en total) en planta; transiciones de 1,000 m a cada lado; pendiente de fondo de la cámara ≥ 5 % | [R1 esquema 5.3.21.4, p. 108] (cotas leídas en la figura) |
| Sumidero de calzada (esquema) | sin cotas legibles en la copia leída | [R1 esquema 5.3.21.2, p. 105] |
| Obstrucción a suponer en el cálculo | P ≥ 25 % (transversal sin depresión); ≥ 50 % (solera de cuneta con depresión) | [R1 pp. 104, 106] |
| Factor de reducción de capacidad | punto bajo: bordillo 0,8; solera 0,5; combinado 0,65. Pendiente continua: bordillo 0,8; solera 0,6; combinado 1,1 × solera | [R1 tabla 5.3.21.1, p. 102] |
| Ancho de inundación admisible | 2,00 m (vía < 6 m) a 4,00 m (vía ≥ 9 m) | [R3 art. 156.2, tabla 21] |
| Imbornal prefabricado (ejemplo de producto) | interior 50 × 30 × 60 cm; solera de 10 cm; rejilla C-250 | [R4] |

Las cifras de obstrucción, reducción e inundación son de cálculo hidráulico: la app no las usa (D4);
se ponen para que el revisor sepa de dónde salen las dimensiones de la entrega.

## 5. Cómo se construye

Producto prefabricado de ejemplo [R4]: replanteo; excavación; limpieza del fondo; solera de concreto
en masa; colocación del imbornal prefabricado; empalme y rejuntado al colector; relleno del trasdós;
marco y rejilla. Sin fuente leída para el vaciado en sitio, el ensayo de la rejilla ni la prueba del
cierre hidráulico.

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Cota de la rasante (tapa de la rejilla) | `cota_rasante` | sí (requerido) | sin rasante no se coloca |
| Cota de fondo de la cámara | **no existe** (`cota_solera`) | sí para la profundidad | hoy se usa `z_invert` del nodo (ticket P2) |
| Largo y ancho útiles de la entrada | `largo_util`, `ancho` | sí | `—` |
| Tipo de rejilla | `tipo_rejilla` (texto) | no | `—` |
| Número de barras | `numero_barras` | no | `—` |
| Alto de la boca en el bordillo | `altura_boca` | sí (`cuneta`, `combinado`, `boca_tormenta`) | `—` |
| Ranura: largo y ancho | `longitud_ranura`, `ancho_ranura` | sí (`tipo_ranura`) | `—` |
| Diámetro del tubo de conexión | `diametro_conexion` (mm) | no | `—`; el tubo puede venir como tramo del plan |
| Muro de banqueta | `muro_banqueta` | no | `—` |
| Clase de carga de la rejilla | **no existe** | no | — (ticket P3) |
| Clapeta o cierre hidráulico | **no existe** | no | — (ticket P4) |
| Caudal de captación | `caudal_captacion` | no | se muestra; la app no lo calcula (D4) |

## 7. Medidas de la receta: clase y origen

No hay receta de Blender. Se dibuja con la pieza de respaldo `crates/redes-core/src/parts.rs`, función
`sumidero` (llamada desde `single_piece` en `view.rs`), igual para los ocho subtipos:

| Parámetro del respaldo | Origen hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| Caja (cámara) | fija | dato del diseño (`largo_util`, `ancho`, profundidad) | 0,75 × 0,55 × 0,90 m | sin fuente; no usa los atributos (el ejemplo de producto mide 0,50 × 0,30 × 0,60 m interior) | [R4] |
| Rejilla (placa) | fija | dato del diseño | 0,80 × 0,60 × 0,05 m, hierro | no usa `largo_util`, `ancho` ni `tipo_rejilla` | — |
| Barras | fijas | forma de catálogo (`numero_barras`) | 4 barras de 15 mm | no usa `numero_barras` | — |
| Abertura en el bordillo, ranura, transiciones de la cuneta | no se dibujan | dato del diseño | — | — | [R1 pp. 105–108] |
| Tubo de conexión | no se dibuja como parte | dato del diseño (`diametro_conexion`) | — | — | [R1 p. 102]; [R3 art. 156.5] |
| Clapeta o sello | no se dibuja | forma de catálogo | — | — | [R1 pp. 101, 139] |

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P1 | Los ocho subtipos son la misma caja fija con rejilla | [R1 §5.3.21] | receta paramétrica por tipo de entrada: reja horizontal (con o sin depresión), abertura en bordillo, combinada, ranura; medidas desde `largo_util`, `ancho`, `altura_boca`, `longitud_ranura`, `ancho_ranura` |
| P2 | No hay cota de fondo de la cámara en la familia | — | atributo `cota_solera` (o `profundidad`) como **dato del diseño** |
| P3 | La rejilla no tiene clase de carga | [R4] | atributo `clase_carga` (EN 124) o `comun.tapa` con clase; la rejilla del fabricante como forma de catálogo (D22) |
| P4 | No se dibuja clapeta ni cierre hidráulico, que las normas piden contra olores | [R1 pp. 101, 139]; [R3 art. 156.4] | atributo `cierre` (clapeta / hidráulico / ninguno) y componente del despiece |
| P5 | La cámara no tiene fondo inclinado hacia la salida | [R1 esquema 5.3.21.4] | pendiente de fondo como forma del detalle tipo (5 % en Quito), no como valor de la app |
| P6 | `patio` y `tipo_ranura` sin fuente leída | — | **pregunta abierta**: ¿se mantienen? |
| P7 | La depresión de la cuneta y sus transiciones no se dibujan | [R1 pp. 103–108] | parte del pavimento, fuera de la pieza (D4: no es movimiento de tierras, pero tampoco es la pieza): **pregunta abierta** |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Normas de diseño de sistemas de alcantarillado para la EMAAP-Q | EMAAP-Q, Quito, Ecuador | 2009, primera edición | §5.3.21 Sumideros (pp. 101–108), tabla 5.3.21.1, esquemas 5.3.21.1–5.3.21.4; §6.2 (p. 139) | https://www.aguaquito.gob.ec/Alojamientos/PROYECTO%20LA%20MERCED/ANEXO%202%20NORMAS_ALCANTARILLADO_EMAAP.pdf |
| R2 | CPE INEN 5 Parte 9-1:1992 | INEN, Ecuador | primera edición, 1992 (copia de Public.Resource.Org) | octava parte, §3.46 (p. impresa 183), §5.2.3.11 y §5.2.4 (pp. impresas 192–193) | https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf |
| R3 | Resolución 0330 de 2017 (RAS) | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 08/06/2017, texto compilado | arts. 156 (tabla 21) y 160.1 | https://normas.cra.gov.co/gestor/docs/resolucion_minviviendact_0330_2017.htm |
| R4 | IUS091 Imbornal prefabricado de hormigón en masa | Generador de precios de la construcción, CYPE Ingenieros, España | página web sin fecha (consultada 30/11/2026) | descripción, proceso de ejecución | https://generadordeprecios.info/espacios_urbanos/Instalaciones/Urbanas/Redes_de_saneamiento/IUS091_Imbornal_prefabricado_de_hormigon_e.html |

**Fuentes pendientes:**

- **Ficha de un fabricante de rejillas** (EN 124, clases C-250 / D-400): las fichas de Saint-Gobain PAM
  (pamline.com) devolvieron 403 o verificación de navegador; Benito solo publica fichas sin medidas en
  Archiexpo; no se halló un fabricante latinoamericano con ficha abierta. R4 describe un producto tipo,
  no el catálogo de un fabricante.
- **EN 124** (texto original, clases y ensayos): de pago.
- Perú: la OS.070 no trata sumideros; la norma de drenaje pluvial urbano (OS.060) no se buscó.
- El esquema 5.3.21.2 de [R1] (sumidero de calzada) está rasterizado y sus cotas no se leen.
