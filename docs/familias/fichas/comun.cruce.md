# Cruces de la conducción (`comun.cruce` · `aereo` y los cruces de quebrada y río)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.cruce` | `aereo` (pase aéreo, cruce aéreo o en suspensión, paso elevado) | **sin receta** (ticket P1) | aprobada por el usuario el 09/12, tras el consejo del 01/12 (F20-05) |
| `comun.cruce` | `quebrada`, `rio` | sin receta | ídem (solo §1–§2) |
| `comun.cruce` | `via`, `ferrocarril`, `otra_red`, `electrica`, `telecom`, `gas`, `subfluvial`, `hinca` | sin receta | fuera de F20-05; solo la separación entre redes tiene fuente (§4) |
| `comun.cruce` | `alcantarilla_vial` (alcantarilla de cruce vial) | `tools/blender/build_road_culvert.receta.json` | borrador sin fuente leída (RD-M9, 08/12): pendiente del consejo |

> Orientación, no verificación (D20, D4). La app no calcula cables, torres ni anclajes del pase aéreo
> (D4): los dimensiona el diseñador. Los rangos son lo que se construye según las fuentes; nunca son
> valores por defecto ni reglas. Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026; referencias
> [R#] en §9.
>
> **Fuentes:** regionales de Perú (RM 192-2018, guías OPS/CEPIS de Lima) y Colombia (EMCALI). **Ninguna
> fuente oficial leída da las medidas de plano tipo** (flecha, altura de torre, péndolas, cables): las
> que hay salen de dos memorias de proyecto subidas por un usuario [R5], que no son norma. **Falta**
> cualquier fabricante de cables, abrazaderas o péndolas.

## 1. Qué es

La RM 192 define el pase aéreo como un «sistema estructural en base a anclajes de concreto y cables de
acero» que sostiene una «tubería de polietileno que conduce agua potable», donde el terreno (un valle,
una quebrada) no deja enterrar la tubería [R1 §2.9.7, p. 87]. Debe «soportar todo el peso de la tubería
llena» y el de su soporte [R1 p. 88]. En obra: dos torres o columnas de concreto, un cable principal
anclado en cámaras o macizos de anclaje en cada orilla, péndolas que cuelgan la tubería del cable, y
la tubería sujeta con abrazaderas. Para luces cortas, la tubería va «sobre apoyos de concreto» o en
viaducto [R4 §6.6, pp. 14–15].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `aereo` | pase aéreo colgado de cables (luces largas) o tubería sobre apoyos (luces cortas) | [R1 §2.9.7, pp. 87–88]; [R4 §6.6, pp. 14–15] |
| `quebrada` | hondonada angosta: fierro galvanizado por encima, con o sin apoyo intermedio, libre del nivel máximo de inundación; hondonada ancha: enterrado y, si hace falta, confinado en concreto armado | [R3 §8, pp. 14–15] |
| `rio` | riachuelo angosto como la hondonada angosta; río ancho, «cruce en suspensión» | [R3 §8, pp. 15–16] |

## 2. Cuándo se usa y cuándo no

- **Se usa:** la RM 192 lista los «cruces aéreos» entre los componentes de la línea de conducción [R1
  §2.9, p. 76]. La guía OPS pide «cruces suspendidos» en zonas con riesgo de deslizamiento o avalanchas,
  con los anclajes «sobre terreno firme» y la tubería lo bastante alta para que no la golpeen los
  detritos, y «cruce en suspensión» en ríos anchos [R3 §8, pp. 14–16].
- **Luces tipo:** la RM 192 da modelos de 5, 10, 15, 20, 25, 30, 50, 75 y 100 m; el consultor elige el
  más compatible o hace un diseño propio con los modelos de referencia, que verifica el supervisor
  [R1 §2.9.7, p. 88].
- **Material de la tubería — las fuentes no coinciden:** la RM 192 dice polietileno [R1 p. 87]; la
  especificación OPS dice que el fierro galvanizado «debe ser utilizado para cruces aéreos, de ríos o
  quebradas» [R2 §5.1.2, p. 5]; EMCALI dice: «bajo ninguna circunstancia se permitirá el uso de
  tubería de PVC sobre el nivel del terreno» [R4 §6.6, p. 15]. La ficha pone las tres y no elige.
- **Cómo lo distingue el agente de ingesta:** «pase aéreo», «cruce aéreo», «cruce en suspensión» o un
  tramo con perfil sobre el terreno y dos torres → `comun.cruce` · `aereo`. Si el plano no dice si va
  colgado o sobre apoyos, el agente **pregunta**.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Torres o columnas | concreto armado f'c = 210 kg/cm², fy = 4200 kg/cm² (proyectos) | apoyos de concreto con cimentación (luces cortas) | [R5a]; [R5b]; [R4 §6.6, p. 14] |
| Cámaras o macizos de anclaje | concreto (RM 192); f'c = 175 kg/cm² (proyectos) | — | [R1 p. 87]; [R5a]; [R5b] |
| Cable principal y péndolas | cables de acero; en los proyectos, cable tipo Boa 6×19 | péndolas o varillas con grapas | [R1 p. 87]; [R3 §8, p. 16]; [R5a]; [R5b] |
| Tubería | polietileno (RM 192), fierro galvanizado (OPS), nunca PVC expuesto (EMCALI) | uniones flexibles por temperatura (OPS) | [R1 p. 87]; [R2 p. 5]; [R4 p. 15]; [R3 p. 16] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Luces tipo | 5, 10, 15, 20, 25, 30, 50, 75 y 100 m | — | [R1 §2.9.7, p. 88] |
| Altura de la tubería | sobre la máxima crecida y lo que arrastra el río | sitio | [R3 §8, p. 16] |
| Proyecto L = 72 m (no normativo) | flecha L/11 = 6,5 m; torre de 7,60 m; péndolas de cable 1/4" cada 2 m; cable principal 3/4"; HDPE 2½"; cámara de anclaje 1,50 × 1,70 m | cálculo del diseñador | [R5a] |
| Proyecto L = 30 m (no normativo) | flecha L/11 = 2,7 m; torre de 4,30 m, columna 0,40 × 0,40 m; péndolas cada 2 m; cable 1/2"; HDPE 2½"; cámara de anclaje 1,30 × 1,00 m; zapata 2,00 × 1,50 × 0,40 m | ídem | [R5b] |
| Ángulo de contacto tubo–apoyo (acero, sobre apoyos) | 120° | — | [R4 §6.6, p. 14] |
| Cruce con otra red (enterrado) | separación mínima de 0,20 m entre planos tangentes | — | [R2 §6.5.3 d, p. 10] |

**El diseñador lo declara; la app no lo usa:** cargas de viento (80 km/h en los proyectos), factor de
seguridad del cable y péndolas (5 en los proyectos), peso de tubo, agua y montaje, distancia entre
apoyos (EMCALI da una fórmula para acero > 24") [R3 p. 16]; [R4 p. 14]; [R5a]; [R5b].

## 5. Cómo se construye

- El cable va «adecuadamente anclad[o] en ambos extremos sobre el terreno firme»; la tubería se asegura
  al cable «con varillas, o péndolas con grapas»; uniones flexibles por los cambios de temperatura [R3
  §8, p. 16].
- Con fierro galvanizado a la intemperie, protección especial; tubería expuesta «sobre soportes
  debidamente anclados» [R3 §6.3, pp. 6–7].
- Sobre apoyos: dimensiones y refuerzo calculados con el estudio geotécnico [R4 §6.6, p. 14].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Luz entre apoyos | `luz_apoyo` | sí (para una receta futura) | sin receta hoy |
| Número de apoyos o torres | `numero_apoyos` | sí | ídem |
| Longitud del cruce | `longitud_cruce` | no | — |
| Flecha del cable | **no existe** | — | ticket P2 |
| Altura de las torres, cota de la tubería | **no existe** | — | ticket P2 |
| Material y DN de la tubería | los del tramo (`material`, `diametro_nominal`) | — | — |

## 7. Medidas de la receta: clase y origen

No hay receta de cruce. El cruce aéreo se ve hoy como el tramo de tubería con su perfil; las torres,
cables y anclajes no se dibujan.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | No hay receta del pase aéreo | [R1 pp. 87–88] | receta `build_aerial_crossing`: dos torres, cable con flecha, péndolas y cámaras de anclaje, todas sus medidas como dato del diseño |
| P2 | El registro no tiene flecha, altura de torre ni cota de la tubería en el cruce | [R5a]; [R5b] | atributos `flecha`, `altura_torre`, `cota_tuberia` en `comun.cruce` · `aereo` |
| P3 | Las medidas de plano tipo de la RM 192 (Ilustración 03.40) son imagen | [R1 p. 88] | leerlas a mano de la ilustración y citarlas |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Norma Técnica de Diseño: Opciones Tecnológicas para Sistemas de Saneamiento en el Ámbito Rural (RM 192-2018-VIVIENDA) | MVCS, Perú | 2018 (copia no oficial en SlideShare) | §2.9–2.9.7, pp. 76–88 | https://www.slideshare.net/slideshow/rm-1922018vivienda-final/102535227 |
| R2 | Especificaciones técnicas para líneas de conducción e impulsión de sistemas de abastecimiento de agua rural (OPS/CEPIS/04.106) | OPS/CEPIS-UNATSABAR, Lima | 2004 | pp. 5, 10–14 | https://sswm.info/sites/default/files/reference_attachments/TIXE%202004.%20Esp%20tec%20para%20lineas%20de%20conduccion%20e%20impulsion.pdf |
| R3 | Guía de diseño para líneas de conducción e impulsión de sistemas de abastecimiento de agua rural (OPS/CEPIS/04.105) | OPS/CEPIS-UNATSABAR, Lima | 2004 | §6.3–6.5, §8, pp. 6–7, 14–16 | https://sswm.info/sites/default/files/reference_attachments/TIXE%202004.%20Dise%C3%B1o%20l%C3%ADneas%20de%20conducci%C3%B3n%20e%20impulsi%C3%B3n.pdf |
| R4 | NDI-SE-AA-017 Criterios de diseño de anclajes, apoyos y soportes en redes de acueducto y alcantarillado | EMCALI EICE ESP, Colombia | v1.0, 30/04/2014 | pp. 2–16 | https://www.emcali.com.co/documents/107516/125162/NDI-SE-AA-017.pdf |
| R5a | Memoria «Pase aéreo L = 72 m», Paras, Cangallo (subida por un usuario; no oficial) | proyecto, Perú | marzo de 2019 | memoria completa | https://www.slideshare.net/slideshow/pase-aereo-72-m/144359127 |
| R5b | Memoria «Pase aéreo L = 30 m», Paras, Cangallo (ídem) | proyecto, Perú | marzo de 2019 | memoria completa | https://www.slideshare.net/slideshow/pase-aereo-30-m-144359600/144359600 |

**Fuentes pendientes:**

- **Ilustración 03.40 de la RM 192** (detalles del pase aéreo): imagen, no leída.
- **Agüero, «Agua potable para poblaciones rurales»** (SER, 1997), citado por R3: 403.
- **MAPAS «Conducciones»** (CONAGUA): archivo de más de 10 MB, no descargado.
- **CPE INEN 5 Parte 9-1/9-2**, **OS.010**, **SANBASUR**: sin copia abierta.
- Artículo de *El Higo* (UNI Nicaragua, 2023) sobre pases aéreos de PVC y HDPE: PDF no legible; no se
  cita ninguna cifra suya.

## Alcantarilla de cruce vial (RD-M9, borrador sin fuente)

Subtipo nuevo del 08/12 (D81, ratificada por el usuario el 09/12): el conducto que lleva el agua de
una cuneta o quebrada por debajo de una vía, con sus cabezales. Es un cruce de la vía, no un colector
del alcantarillado (`ALC`/`ALCANT` en un plano es alcantarillado sanitario: pregunta). **Ninguna
fuente leída todavía.**

| Medida | Clase | Atributo |
|---|---|---|
| largo bajo la vía | dato del diseño | `longitud_cruce` (m) |
| diámetro libre del barril | dato del diseño | `diametro_alcantarilla` (mm) |
| material del barril | dato del diseño | `material` |
| rumbo del eje | dato del diseño | `azimut_eje` (grados desde el norte, en sentido horario) |
| pared del barril | dato del diseño o, sin él, forma de la receta sin fuente (0,10 m, ámbar) | `espesor_pared` (m) |
| cabezales | dato del diseño; sin los tres, no se dibujan | `ancho_cabezal`, `altura_cabezal`, `espesor_cabezal` (m), `material_cabezal` |
| aleros | no están en el diseño: `—` en el despiece | — |

La app no dimensiona la alcantarilla ni comprueba su capacidad (D4). Ticket: leer una guía de
drenaje vial (p. ej. el manual de carreteras del país del usuario) y citar sus medidas tipo.
