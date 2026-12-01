# Desarenador (`comun.desarenador` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.desarenador` | `longitudinal` (flujo horizontal) | `tools/blender/build_intake_desander.receta.json` | aprobada por el consejo (01/12), pendiente de ratificar (F20-05) |
| `comun.desarenador` | `dos_naves` | sin receta (ticket P4) | ídem |
| `comun.desarenador` | `vortex`, `aireado`, `prefabricado` | sin receta | sin fuente leída en esta ronda (son de aguas residuales o de producto) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 01/12/2026; referencias [R#] en §9. El desarenador de planta de aguas residuales
> (`camara.desarenadora` de alcantarillado y unidades de planta) no es esta ficha (D20, consejo Q7).
>
> **Fuentes:** regionales de Perú (OPS/CEPIS de Lima, RM 192-2018) y Colombia (RAS Título B, Resolución
> 0330 de 2017, cartilla del MAVDT). **Faltan** Ecuador y México y **cualquier fuente de producto**
> (compuertas, válvulas de purga, desarenadores prefabricados).

## 1. Qué es

La guía OPS dice: «componente destinado a la remoción de las arenas y sólidos que están en suspensión
en el agua, mediante un proceso de sedimentación» [R1 §2, p. 3]; remueve partículas mayores de 0,2 mm
[R1 §4.2, p. 4]. En obra es un tanque rectangular abierto de hormigón, después de la captación de
agua superficial, con cuatro zonas: entrada, desarenación, salida con «vertedero de rebose» y depósito
de arena con «tolva con pendiente mínima de 10%» hacia el canal de limpieza [R1 §5.1, p. 8]. La
cartilla colombiana describe las mismas zonas, con pantalla deflectora a la entrada y pantalla
sumergida, vertedero y canal de recolección a la salida [R5 pp. 68–69].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `longitudinal` | una nave de flujo horizontal con las cuatro zonas | [R1 §5.1, p. 8]; [R5 pp. 68–69] |
| `dos_naves` | dos unidades en paralelo para operar una mientras se limpia la otra; la RM 192 pone «dos compuertas metálicas» al final de la transición y «dos vertederos de rebose» | [R1 fig. 4, p. 9]; [R2 §2.10.1, pp. 92–93] |
| `vortex`, `aireado`, `prefabricado` | ninguna fuente leída (agua potable rural) los trata | — |

## 2. Cuándo se usa y cuándo no

- **Se usa:** tras una captación de agua superficial con arrastre de arena [R1 §2, p. 3].
- **Una o dos unidades:** la guía OPS pide mínimo 2 unidades en paralelo, o 1 con canal de by-pass si
  el caudal es pequeño y la turbiedad baja [R1 §5.2, p. 9]; la RM 192 considera «dos (02) unidades»
  [R2 §2.10.1, p. 92]; el RAS admite uno solo con canal de paso directo en complejidad baja o media
  [R3 §4.6, p. 83]; la Resolución 0330 exige «sistema de paso directo» [R4 art. 55]. La ficha no elige.
- **Cubierta:** la cartilla colombiana dice que la zona de salida «debe estar cubierta con una tapa»
  [R5 p. 69]; la Resolución 0330 dice «sin placa de cubierta», con cerramiento [R4 art. 55]. Las dos
  van aquí. **Consejo del 01/12:** el conflicto (cubierto o descubierto) lo resuelve el diseñador; la
  app dibuja lo que el diseño declare y no elige.
- **Cómo lo distingue el agente de ingesta:** «desarenador» en la tabla de estructuras; si trae dos
  naves o dos compuertas de entrada, `dos_naves`; si es de una planta de aguas residuales, no es esta
  familia. Si no se sabe, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa de fondo y muros (`losa_fondo`, `muros`) | «estructura de concreto o ladrillo, de forma rectangular» | el RAS no fija material | [R5 p. 68] |
| Transición de entrada | la del cuerpo | ángulo de divergencia «no mayor de 12° 30´» | [R1 §5.2, p. 10] |
| Compuertas de entrada (`dos_naves`) | «metálicas» | — | [R2 p. 92] |
| Vertedero de salida | la del cuerpo | — | [R1 §5.1, p. 8] |
| Tolva y canal de limpieza | la del cuerpo | pendiente de fondo, §4 | [R1 §5.1, p. 8]; [R3 pp. 86–87] |
| Purga (`purga`) | sin material leído en desarenadores | válvula a trampa de arena (RM 192); caja de inspección en la tubería de limpieza (RAS) | [R2 p. 93]; [R3 §4.6.5, p. 86] |
| Lámina de agua (`agua`) | no es material | — | — |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Relación largo / ancho | la guía OPS dice entre 10 y 20; el RAS dice largo de al menos 4 veces el ancho. La ficha no elige | — | [R1 §5.2, p. 10]; [R3 §4.6.4, p. 85] |
| Profundidad efectiva para arena | el RAS dice entre 0,75 y 1,50 m; relación longitud útil / profundidad 10 a 1 (recomendada) | — | [R3 §4.6.4, p. 85] |
| Ángulo de la transición | «no mayor de 12° 30´»; L = (B − b) / (2·tg θ) | anchos de canal y nave | [R1 §5.2, p. 10; §5.3, p. 16] |
| Pendiente del fondo | la guía OPS dice tolva con pendiente mínima de 10 %; la Resolución 0330, «pendientes superiores al 10%»; el RAS con limpieza manual, placa de fondo de 5 a 8 % | limpieza hidráulica o manual | [R1 §5.1, p. 8]; [R4 art. 55]; [R3 §4.6.7, pp. 86–87] |
| Depósito de arena (limpieza manual) | al menos el 10 % del volumen total; RM 192: tolva para al menos 4 días de arena | — | [R3 §4.6.7, p. 86]; [R2 p. 93] |
| Descarga de rebose y limpieza | tubería o canal de al menos 0,25 m o pendiente de al menos 2 % | — | [R3 §4.6.5, p. 86] |
| Ejemplo de la guía OPS (Q = 20 l/s) | l = 5 m, B = 0,5 m, h = 0,4 m, transición de 0,25 m | — | [R1 §7.1, pp. 23–24] |
| Borde libre | no se encontró en las fuentes leídas | — | — |

**El diseñador lo declara; la app no lo usa:** velocidades de sedimentación y horizontal, Vh/Vs < 20,
Vh ≤ 0,25 m/s, retención ≥ 20 min, carga superficial ≤ 1000 m³/m²/día, partícula de diseño (0,1 a
0,2 mm), eficiencia ≥ 80 %, caudal de diseño (QMD; mínimo 0,50 l/s en la RM 192), periodo de diseño de
8 a 16 años, control con vertedero sutro o Parshall [R1 pp. 9–16, 23]; [R3 pp. 83–85]; [R4 art. 55];
[R2 tabla 03.04].

## 5. Cómo se construye

- El desarenador «siempre debe ser del tipo autolimpiante», con tolvas en el fondo; la tubería de
  limpieza se diseña para al menos 2 m/s; caja de inspección en la tubería de limpieza [R3 §4.6.5,
  p. 86].
- Tubería de llegada en el eje longitudinal, dispositivo que reparte el flujo a la entrada, canal
  recolector con vertedero a la salida, rebose con vertedero lateral cerca de la entrada [R3 §4.6.5,
  p. 86].
- Con limpieza manual, ancho que permita el paso de operarios [R3 §4.6.7, p. 87].
- Ninguna fuente leída da pasos de obra ni prueba de estanqueidad.

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho, altura útil, tirante | `largo`, `ancho`, `altura_util`, `tirante` | sí | no se hornea |
| Cota de fondo | `cota_fondo` | sí | ídem |
| Diámetro de la purga | `diametro_purga` | sí | ídem |
| Espesor de muro y material | `espesor_muro`, `material` | sí | ídem |
| Material de la purga | **no existe** | no | `sin_dato` (ticket P5) |
| Transición, vertederos, naves, compuertas | `longitud_transicion`, `cota_vertederos`, `numero_naves`, `numero_compuertas` | no | la receta no los dibuja (tickets P1–P4) |
| Espesor de la losa de fondo | **no existe** | no | forma sin fuente (ticket P6) |

## 7. Medidas de la receta: clase y origen

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m` | `largo`, `ancho` | dato del diseño | — | — | — |
| `bottom_rise_m` | `cota_fondo` menos solera | dato del diseño | — | — | — |
| `wall_height_m` | `altura_util` | dato del diseño | — | — | — |
| `water_depth_m` | `tirante` | dato del diseño | — | — | — |
| `purge_dn_mm` | `diametro_purga` | dato del diseño | — | — | — |
| `wall_thickness_m`, `body_material` | `espesor_muro`, `material` | dato del diseño | — | — | [R5 p. 68] (concreto o ladrillo) |
| `connections` | conexiones | dato del diseño | — | — | — |
| `slab_thickness_m` | forma | adaptable al sitio | 0,25 m, **sin fuente** (ámbar) | sin fuente | — |
| `purge_stub_m` | forma | (dibujo) | 0,60 m que sobresale del muro, **sin fuente** (ámbar) | sin fuente | — |
| `purge_material` | `sin_dato` (F20-05; antes forma «pvc») | forma de catálogo | sin dato: la purga sale con material `—` | el material de la purga no lo da ninguna fuente leída de desarenadores | — |
| `water_sheet_m` | forma | (dibujo) | 0,02 m de lámina para ver el tirante; no es obra | — | — |
| `segments` | forma | (dibujo) | 24 | — | — |
| `origins` | orígenes (F20-05) | (rótulo) | formas sin fuente | — | D20 |

**Despiece** (D24): `losa_fondo` y `muros` en m³, `purga` en unidades (material `—`); `agua` no se cuenta.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | **Primer ticket (consejo del 01/12).** La receta dibuja fondo plano; la obra tiene tolva con pendiente (≥ 10 % o 5–8 % según la fuente) | [R1 p. 8]; [R3 pp. 86–87]; [R4 art. 55] | tolva con la pendiente como dato del diseño (atributo nuevo `pendiente_fondo`) |
| P2 | Falta la transición de entrada (≤ 12° 30´) | [R1 p. 10] | dibujarla con `longitud_transicion` y el ancho del canal de llegada |
| P3 | Falta el vertedero de salida y el rebose | [R1 p. 8]; [R3 p. 86] | dibujarlos con `cota_vertederos` |
| P4 | `dos_naves` sin receta (dos naves, dos compuertas, by-pass) | [R1 p. 9]; [R2 p. 92] | variante de la receta con `numero_naves` y `numero_compuertas` |
| P5 | El material de la purga es dato del producto | — | atributo `material_purga` o campo de catálogo |
| P6 | El espesor de la losa de fondo no tiene fuente ni atributo | — | atributo opcional `espesor_losa` en `comun.desarenador` |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Guía para el diseño de desarenadores y sedimentadores (OPS/CEPIS/05.158) | OPS/CEPIS-UNATSABAR, Lima, Perú | 2005 | pp. 1–16, 21–25 | https://sswm.info/sites/default/files/reference_attachments/OPS%202005b.%20Gu%C3%ADa%20desarenadores%20y%20sedimentadores.pdf |
| R2 | Norma Técnica de Diseño: Opciones Tecnológicas para Sistemas de Saneamiento en el Ámbito Rural (RM 192-2018-VIVIENDA) | MVCS, Perú | 2018 (copia no oficial en SlideShare) | §2.10.1, pp. 92–93; tabla 03.04 | https://es.slideshare.net/mixuri1/rm-1922018vivienda-final |
| R3 | RAS Título B, Sistemas de acueducto (2.ª ed.) | MinVivienda, Colombia | archivo de 2014 | §4.6, pp. 83–87 | https://www.minvivienda.gov.co/sites/default/files/documentos/titulob-030714.pdf |
| R4 | Resolución 0330 de 2017, art. 55 | MinVivienda, Colombia | 2017, mod. Res. 799 de 2021 | art. 55 | https://normas.cra.gov.co/Gestor/Docs/resolucion_minviviendact_0330_2017.htm |
| R5 | Fontanería rural práctica (cartilla) | MAVDT, Colombia | sin fecha leída | pp. 68–69, 72 | https://link.landfood.ubc.ca/ACCCR/recursos/capacidad_institucional/Cart011FontRural.pdf |

**Fuentes pendientes:**

- Desarenador **aireado** y **vortex** (aguas residuales): OS.090 (Perú) y RAS Título E, no leídos.
- **CPE INEN 5 Parte 9-1/9-2**, **OS.010**, **MAPAS**, **SANBASUR**: sin copia abierta.
- Agüero, «Agua potable para poblaciones rurales» (SER, 1997): 403.
- Fabricantes de desarenadores prefabricados, compuertas y válvulas de purga: no buscados con éxito.
