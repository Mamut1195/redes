# Floculador (`agua.floculador`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.floculador` | `pantallas_horizontales` | `tools/blender/build_plant_flocculator.receta.json` | borrador, aprobado por el consejo como borrador (01/12) |
| `agua.floculador` | `pantallas_verticales`, `helicoidal`, `mecanico` | sin receta (P3) | ídem |
| `agua.floculador` | `aletas` | sin receta | sin fuente leída en esta ronda |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no dimensiona
> una planta (D4): tiempos, gradientes y velocidades son del diseño. Método: [LEEME](LEEME.md).
> Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Colombia (RAS Título C) y Nicaragua (INAA). **Faltan Perú** (RNE OS.020:
> no se encontró una copia oficial), **Ecuador** (CPE INEN 5 Parte 9-1: no se encontró), **México**
> (MAPAS: la descarga se rechazó), el manual OPS/CEPIS de diseño (las copias en línea dieron 403) y
> **cualquier fuente de producto** (tabiques, láminas, paletas).

## 1. Qué es

El RAS dice que los floculadores hidráulicos «utilizan el cambio de dirección de flujo del agua […]
para producir la turbulencia necesaria para promover la formación del floc» [R1 C.3.4.1, p. 80]. En
obra es un tanque de hormigón dividido por pantallas (tabiques) que obligan al agua a recorrerlo en
zigzag, en planta (flujo horizontal) o por encima y por debajo de ellas (flujo vertical) [R1 C.F.1,
pp. 223–224]; INAA los llama «floculadores de tabiques» [R2 §9.2.4.3 B.1, p. 36].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `pantallas_horizontales` | el agua va y vuelve alrededor de pantallas verticales que dejan el paso en un extremo, alternado | [R1 C.F.1 a, pp. 223–224]; [R2 §9.2.4.3 B.1.a, p. 36] |
| `pantallas_verticales` | el agua pasa por encima y por debajo de las pantallas | [R1 C.F.1 b, p. 224]; [R2 §9.2.4.3 B.1.b, p. 36] |
| `helicoidal` | cámaras cuadradas o circulares; el agua entra por el fondo en una esquina y sale arriba en la opuesta | [R1 C.F.1 d, p. 224] |
| `mecanico` | tanque con agitador de paletas o turbina movido por motor | [R1 C.3.4.1 2, p. 80]; [R2 §9.2.4.3 C, p. 37] |
| `aletas` | ninguna fuente leída lo describe | — |

## 2. Cuándo se usa y cuándo no

- **Hidráulico o mecánico:** el RAS recomienda el hidráulico cuando el agua llega por gravedad, porque
  no consume energía y no tiene partes móviles [R1 C.F.1, p. 223], y pide evitar el mecánico en el
  nivel de complejidad bajo [R1 C.3.4.1, p. 80].
- **Horizontal o vertical:** INAA recomienda el de flujo horizontal para caudales menores de 100 L/s
  (hasta 1000 L/s si sobra terreno barato) y el vertical para plantas de más de 100 L/s [R2 §9.2.4.3
  B.1, p. 36]. El RAS no da ese límite. La ficha no elige.
- **Cerca del mezclador:** el RAS pide ubicarlo lo más cerca posible de la mezcla rápida; si no, el
  canal entre los dos no debe bajar de 1,0 m/s [R1 C.3.4.3, p. 81].
- **No es esta familia:** el floculador integrado en un sedimentador de flujo vertical (el RAS no
  acepta floculadores separados en ese sedimentador) [R1 C.S.2, p. 236] es parte de
  `agua.sedimentador`. **Los floculadores Alabama y de lechos porosos** que describen las dos normas
  **no tienen subtipo** en el registro (P4): el agente pregunta y no los fuerza a otro subtipo.
- **Cómo lo distingue el agente de ingesta:** «floculador de pantallas», «de tabiques», «de flujo
  horizontal / vertical», «Alabama», «mecánico». Si la entrega solo dice «floculador», el agente
  **pregunta** el tipo; no lo deduce de la forma de la planta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa de fondo y muros (`losa_fondo`, `muros`) | tanque de hormigón | — | [R1 C.F.1 a, p. 223] |
| Pantallas (`pantallas`) | el RAS dice «pantallas de concreto u otro material adecuado»; INAA, tabiques removibles de madera, plástico o asbesto-cemento, o cualquier otro material de bajo costo y sin riesgo de contaminación | madera machihembrada tratada con impermeabilizante; láminas planas u onduladas. **Asbesto-cemento: cita heredada de INAA, no práctica actual** (consejo del 01/12) | [R1 C.F.1 a, p. 223]; [R2 §9.2.4.3 B.1.a, p. 36] |
| Pantallas del flujo vertical | madera machihembrada de 1,5 a 2,0" de espesor; INAA cita también asbesto-cemento (cita heredada, no práctica actual) | abertura en la base de cada pantalla para el drenaje | [R2 §9.2.4.3 B.1.b, p. 36]; [R1 C.F.1 b, p. 224] |
| Desagüe de lodos | uno por cámara (helicoidal); múltiple de fondo (Alabama) | — | [R1 C.F.1 c–d, p. 224] |

INAA da también las medidas de unas láminas de asbesto-cemento: es una **cita de producto en una
norma**, no un catálogo leído, y la ficha no la reproduce como medida [R2 §9.2.4.3 B.1.a, p. 36]. El
asbesto-cemento es una cita heredada de INAA, no práctica actual (consejo del 01/12).

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Profundidad del agua (horizontal) | el RAS dice 1,0 a 2,0 m; INAA, 1,50 a 2,00 m (y una variante con tabiques de asbesto-cemento, cita heredada) | material de las pantallas | [R1 C.F.1 a 2, p. 225]; [R2 §9.2.4.3 B.1.a, p. 36] |
| Paso libre en el extremo de la pantalla | las dos normas dicen 1,5 veces la separación entre pantallas | separación del diseño | [R1 C.F.1 a 3, p. 225]; [R2 §9.2.4.3 B.1.a, p. 36] |
| Cruce de las pantallas | como mínimo 1/3 del ancho de la unidad | — | [R1 C.F.1 a 3, p. 225]; [R2 §9.2.4.3 B.1.a, p. 36] |
| Profundidad del tanque (vertical) | el RAS dice 3,0 a 4,0 m; INAA, 4,00 a 5,00 m con tabiques de madera machihembrada | material de las pantallas | [R1 C.F.1 b 2, p. 225]; [R2 §9.2.4.3 B.1.b, p. 36] |
| Altura del agua (vertical) | 2 a 3 m (las dos normas); el RAS añade 0,20 m bajo el orificio de paso | — | [R1 C.F.1 b 3, p. 225]; [R2 §9.2.4.3 B.1.b, p. 36] |
| Abertura en la base de cada pantalla (vertical) | el RAS dice 5 % del área horizontal del compartimiento (la cifra de INAA no es legible en la copia leída) | — | [R1 C.F.1 b, p. 224] |
| Helicoidal | cámara cuadrada o circular con relación lado (o diámetro) a profundidad mínima de 1:2; pantallas horizontales delgadas que cubren el 30 % del área | — | [R1 C.F.1 c–d, pp. 224–225] |

**El diseñador lo declara; la app no lo usa:** gradiente medio de 20 a 70 s⁻¹ y tiempo de 20 a
30 min (RAS) o de 70 a 20 s⁻¹ decreciente y 10 a 30 min (INAA); velocidad de 0,1 a 0,6 m/s
(horizontal) o 0,2 a 0,6 m/s (vertical); gradiente en los pasos entre cámaras no mayor de 20 s⁻¹;
coeficiente de pérdida en las vueltas 1,5 a 2; cámaras del Alabama (mínimo 9) y su carga superficial
[R1 C.3.4.3, p. 82; C.F.1, pp. 225–226]; [R2 §9.2.4.3, pp. 35–37]. Todo sale de la prueba de jarras y
del cálculo del diseñador.

## 5. Cómo se construye

- Tanque de hormigón con las pantallas colocadas para que el agua vaya y vuelva; si los canales son
  estrechos, las pantallas deben ser removibles para limpiarlos [R1 C.F.1, pp. 223–224].
- Con madera, machihembrada y tratada [R2 §9.2.4.3 B.1.a, p. 36]. INAA admite asbesto-cemento en
  aguas no ácidas: cita heredada, no práctica actual (consejo del 01/12).
- En el de flujo vertical, una abertura en la base de cada pantalla para drenar y no acumular lodo
  [R1 C.F.1 b, p. 224].
- Desagüe por cámara para extraer lodos [R1 C.F.1 c–d, p. 224].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho y altura útil interiores | `largo`, `ancho`, `altura_util` | sí | sin pieza |
| Cámaras, pantallas y su separación | `numero_camaras`, `numero_pantallas`, `separacion_pantallas` | sí | sin pieza |
| Paso libre en el extremo de cada pantalla | `paso_pantalla` (nuevo en F20-06) | no | la receta dibuja su forma (0,60 m) en ámbar |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Material de las pantallas | no hay atributo (P1) | no | `—` en el despiece |
| Tiempo, gradiente, caudal | `tiempo_retencion`, `gradiente_diseno`, `caudal_diseno` | no | `—`; la app no los calcula (D4) |

## 7. Medidas de la receta: clase y origen

**`build_plant_flocculator`** (pantallas horizontales):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `height_m`, `chamber_count`, `baffle_count`, `baffle_spacing_m`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `baffle_gap_m` | atributo opcional `paso_pantalla` (F20-06); sin él, forma | adaptable al sitio | 0,60 m | sin fuente como valor: las normas dan 1,5 × la separación (1,2 m con la separación de 0,8 m del piloto), una regla del diseño que la app no aplica | [R1 C.F.1 a 3]; [R2 §9.2.4.3 B.1.a] |
| `baffle_thickness_m` | forma | forma de catálogo | 0,06 m | sin fuente (ninguna da el espesor de la pantalla horizontal) | — |
| `baffle_material` | `sin_dato` (F20-06; antes «polietileno») | forma de catálogo | `—` | el polietileno no lo cita ninguna fuente; RAS: hormigón u otro; INAA: madera, plástico o asbesto-cemento | [R1]; [R2] |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente | — |

Las formas sin fuente llevan `sin_fuente: true` y el inspector las muestra en ámbar (consejo del
30/11 sobre F20-02).

**Despiece** (D24): `losa_fondo` y `muros` (volumen), `pantallas` (piezas; material `—`).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El material de las pantallas cambia de una planta a otra (hormigón, madera, plástico; asbesto-cemento solo como cita heredada) | [R1]; [R2] | atributo opcional `material_pantallas`; mientras, `—` |
| P2 | El paso en el extremo depende de la separación (regla de 1,5 ×) | [R1]; [R2] | **hecho en F20-06**: el diseño lo declara con `paso_pantalla`; sin él, forma en ámbar |
| P3 | Flujo vertical, helicoidal y mecánico sin receta | [R1 C.F.1] | recetas con pantallas que dejan paso arriba y abajo (abertura de fondo del 5 %), cámaras helicoidales y agitador |
| P4 | Alabama y lechos porosos no son subtipos del registro | [R1 C.F.1]; [R2 §9.2.4.3] | subtipos nuevos (decisión del usuario; hoy el agente pregunta) |
| P5 | Desagüe de lodos por cámara | [R1 C.F.1 c–d] | dibujar el desagüe cuando el diseño dé su DN |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF publicado en diciembre de 2013) | C.3.4 (pp. 80–82), C.S.2 (p. 236) y fichas técnicas C.F.1 (pp. 223–227) del anexo 1 | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |
| R2 | Normas técnicas para el diseño de abastecimiento y potabilización del agua | INAA (Instituto Nicaragüense de Acueductos y Alcantarillados), Nicaragua | sin fecha en la copia leída (el prólogo parte de las normas del MCT de 1989) | §9.2.4.3 (páginas 35–37 del PDF, copia escaneada con texto OCR) | https://faolex.fao.org/docs/pdf/nic23129.pdf |

**Fuentes pendientes:** RNE OS.020 (Perú; solo se hallaron tesis que la reproducen, no la copia
oficial); CPE INEN 5 Parte 9-1 (Ecuador; no encontrada); OPS/CEPIS, «Tratamiento de agua para
consumo humano. Plantas de filtración rápida. Manual II: Diseño de plantas de tecnología apropiada»
(Lima, 2004; las copias en confluence.cornell.edu respondieron 403); CONAGUA, MAPAS libro 24 «Diseño
de plantas potabilizadoras de tecnología simplificada» (las descargas fueron rechazadas); Resolución
0330 de 2017 (Colombia; la descarga quedó incompleta: sus cifras pueden diferir de las del RAS 2010);
catálogos de tabiques, láminas o floculadores mecánicos.
