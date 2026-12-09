# Accesorios del tanque (`agua.tanque`: escalera, tapa, ventilación, rebose, desagüe, indicador de nivel)

| Clave del registro (`agua.tanque`) | Componente del despiece | Receta | Estado |
|---|---|---|---|
| `material_escalera` | `escalera` | `tools/blender/build_tank.receta.json` | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-08) |
| `lado_tapa_acceso` | `brocal`, `tapa_acceso` | ídem | ídem |
| `dn_ventilacion` | `ventilacion` | ídem | ídem |
| `dn_rebose` (y `cota_rebose`) | `rebose` | ídem | ídem |
| `dn_desague` | `desague` | ídem | ídem |
| `indicador_nivel` | `indicador_nivel` (se cuenta, no se dibuja) | ídem | ídem |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas. **Un accesorio solo se dibuja y se cuenta si el diseño lo
> declara**; sin su atributo el despiece lo lista `—` con el motivo y la app no lo añade. Método:
> [LEEME](LEEME.md). Referencias [R#] en §9 (las de [agua.tanque](agua.tanque.md)).
>
> **Consejo del 01/12 sobre F20-08 (ratificado por el usuario el 09/12):** la posición de los accesorios
> alrededor del tanque (`accessory_azimuth_deg`, `drain_offset_deg`) es colocación del dibujo
> (`dibujo`), no medida de la obra; la cifra de tapa de OPS/CEPIS se cita literal como dudosa y la
> receta no la usa (Q4); la caseta de válvulas es su propio nodo (Q1, ver [agua.tanque](agua.tanque.md)).
>
> **Fuentes:** las de [agua.tanque](agua.tanque.md): OS.030 (copia de terceros, sin verificar), RAS
> 2010 Título B (edición anterior; Res. 0330/2017 no leída), OPS/CEPIS (apoyados 2004, elevados
> 2005), CONAGUA MAPAS (tanques, 2007), Rotoplas y Eternit. **Falta Ecuador** y cualquier catálogo
> de escaleras, tapas sanitarias, ventilaciones o indicadores de nivel.

## 1. Qué es

Lo que el tanque necesita para operar y mantenerse además de su estructura. La OS.030 dice que los
reservorios deben tener «tuberías de entrada, salida, rebose y desagüe», con «válvula de
interrupción» en entrada, salida y desagüe, y acceso con «tapa sanitaria, escaleras de acero
inoxidable» [R1 §5.2–5.3]. También pide dispositivos que indiquen el «nivel del agua en cualquier
instante» [R1 §5.2].

| Accesorio | Qué es | Fuente |
|---|---|---|
| Escalera | exterior para subir a la cubierta e interior para bajar al vaso | [R2 B.9.7.4, p. 407]; [R3 §3.1 g, p. 29]; [R4 §4.7.4] |
| Tapa de acceso | boca sobre la cubierta con tapa hermética y borde levantado | [R2 B.9.7.4, p. 407]; [R4 §4.7.3, p. 25] |
| Ventilación | tubo en U invertida con malla, o cámaras de ventilación en tanques grandes | [R2 B.9.7.2, p. 406]; [R4 §4.6.6, p. 24] |
| Rebose | tubo que evacúa el caudal máximo de entrada cuando el agua llega al nivel máximo | [R1 §5.2]; [R2 B.9.6.3, p. 403] |
| Desagüe o limpia | tubo de fondo con válvula para vaciar y lavar el vaso | [R1 §5.2]; [R4 §4.6.4, p. 23] |
| Indicador de nivel | boya, cuerda y regla graduada, o indicador con alarma | [R4 §4.6.9]; [R2 B.9.6.4, p. 404] |

## 2. Cuándo se usa y cuándo no

- **Todos los tanques** llevan rebose, desagüe y ventilación según la OS.030 y el RAS [R1 §5.2];
  [R2 B.9.6.3, B.9.7.2]. La app no lo exige: si el diseño no los declara, quedan `—` (D4, D6).
- **Ventilación por tamaño:** el RAS da dos codos de 90° (curva de 180°) para menos de 50 m³ y
  cámaras de ventilación para los mayores [R2 B.9.7.2, p. 406].
- **Rebose sin válvula:** OPS/CEPIS dice que descarga libre a la tubería de limpia y «no se proveerá
  de válvula de compuerta» [R4 §4.6.5, pp. 23–24]; MAPAS lo pone vertical, adosado al muro por
  dentro, con trampa hidráulica abajo [R5 I.5.1, p. 14]. La ficha no elige.
- **Escalera de elevado:** MAPAS pide escaleras marinas con jaula en todos los tanques elevados
  [R5 §4.7, p. 241]; OPS/CEPIS, tipo marinera con jaula y barandal arriba [R4 §4.7.4].
- **Cómo lo distingue el agente de ingesta:** busca en planos y memoria «rebose», «demasías»,
  «limpia», «desagüe», «ventilación», «tapa sanitaria», «buzón de inspección», «escalera marinera»,
  «indicador de nivel», «regla limnimétrica». Declara solo lo que la entrega trae, con su DN o
  material; si el plano lo dibuja sin DN, **pregunta**.

## 3. Partes y materiales reales

| Parte (componente) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| `escalera` | el RAS recomienda «aluminio o acero inoxidable»; la OS.030, acero inoxidable; OPS/CEPIS (apoyados), escalines de fierro galvanizado en la interior | marinera con jaula en elevados | [R2 B.9.7.8, p. 408]; [R1 §5.3]; [R3 §3.1 g, p. 29]; [R5 §4.7] |
| `tapa_acceso` | con cierre hermético (RAS), con llave o candado (OPS/CEPIS); sin material en las fuentes | buzón de inspección en la losa | [R2 B.9.7.4]; [R4 §4.7.3]; [R3 §3.1] |
| `brocal` | borde de la abertura, de la misma losa | — | [R2 B.9.7.4]; [R4 §4.7.3] |
| `ventilacion` | tubo con malla de 5 mm (RAS) o milimétrica (OPS/CEPIS); sin material en las fuentes | cámara de ventilación | [R2 B.9.7.2]; [R4 §4.6.6] |
| `rebose`, `desague` | sin material en las fuentes leídas (el del catálogo de tubería del diseño, D22) | — | — |
| `indicador_nivel` | boya, cuerda y regla graduada; flotadores según NTC 1901 en la entrada | alarma | [R4 §4.6.9]; [R2 B.9.6.4] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Tapa de acceso | el RAS dice dimensión mínima de 0,6 m (o la que permita entrar los equipos); OPS/CEPIS imprime «una abertura para inspección de 0,60 x 0,0 m como mínimo» (**errata de la propia copia, sin confirmar la cifra**: la capa de texto del PDF —original de Acrobat Distiller, no un escaneo— trae «0,0», así que no es un error de lectura; no se encontró otra copia: la de BVSDE ya no existe y la de SSWM es la misma; consejo del 01/12, Q4; F20-08c); Rotoplas, tapa de 60 cm en sus cisternas. La receta no usa ninguna de estas cifras: el lado de la tapa sale de `lado_tapa_acceso` del diseño y, sin él, no hay tapa | [R2 B.9.7.4, p. 407]; [R4 §4.7.3, p. 25]; [R6 p. 2] |
| Borde de la tapa sobre la cubierta | el RAS dice un mínimo de 0,05 m; OPS/CEPIS, bordes por lo menos 5 cm más altos | [R2 B.9.7.4, p. 407]; [R4 §4.7.3, p. 25] |
| Ubicación de la tapa | junto a un muro, de preferencia en la vertical de la tubería de ingreso (OPS/CEPIS); encima de los equipos y cerca de las paredes (RAS) | [R4 §4.7.3]; [R2 B.9.7.4] |
| Peldaños | OPS/CEPIS: de 3/4" cada 0,30 m; MAPAS: sección ≥ 19 mm cada 300 mm, jaula de radio 380 mm con aros ≥ 63,5 × 9,5 mm cada ≤ 500 mm y verticales ≥ 50,8 × 6,3 mm | [R3 §3.1 g, p. 29]; [R5 §4.7, p. 241] |
| Ventilación | OPS/CEPIS: U invertida, boca a no menos de 30 cm del techo, diámetro mínimo 2"; RAS: malla de 5 mm | [R4 §4.6.6, p. 24]; [R2 B.9.7.2, p. 406] |
| Rebose | OPS/CEPIS: no menor que el diámetro de la llegada, con más de 5 cm entre el fondo de la llegada y la cresta del rebose; RAS: descarga en cámara independiente con rejilla de 0,10 m, tramo recto de ≥ 3,0 m o 3 veces su diámetro, alarma 0,05 m bajo el rebose | [R4 §4.6.1, §4.6.5]; [R2 B.9.6.3, p. 403] |
| Desagüe | OPS/CEPIS: con válvula de compuerta, preferentemente al alcantarillado pluvial; MAPAS: nunca conectado al alcantarillado, descarga libre a no menos de dos diámetros sobre la corona del receptor. La ficha no elige | [R4 §4.6.4, p. 23]; [R5 I.5.2, p. 21] |

**El diseñador lo declara; la app no lo usa:** capacidad de la ventilación (caudal de aire ≥ el máximo
de entrada o salida, Δp ≤ 5000 Pa), capacidad del rebose (caudal máximo de entrada) y tiempo de
vaciado (< 8 h según OS.030 y RAS; ≤ 2 h según OPS/CEPIS elevados; 2 a 4 h según MAPAS) [R1 §5.2];
[R2 B.9.4.14, B.9.6.3, B.9.7.2]; [R4 §4.6.4]; [R5 I.5.1]. La app no dimensiona ningún accesorio.

## 5. Cómo se construye

- Los peldaños de la escalera interior se anclan al vaciar los muros [R3 §3.1 g, p. 29].
- La tapa se cierra con llave o candado [R4 §4.7.3]; no debe entrar luz natural al vaso salvo en
  limpieza [R2 B.9.7.5, p. 407].
- La ventilación impide la entrada de «partículas, insectos y luz directa del sol» [R1 §5.2].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Escalera exterior y su material | `material_escalera` | no | sin escalera; `escalera` `—` «el diseño no declara la escalera» |
| Lado libre de la tapa | `lado_tapa_acceso` (mm) | no | sin tapa ni brocal; `—` |
| DN de la ventilación | `dn_ventilacion` (mm) | no | sin ventilación; `—` |
| DN del rebose | `dn_rebose` (mm); su altura sale de `cota_rebose` | no | sin rebose; `—` |
| DN del desagüe | `dn_desague` (mm) | no | sin desagüe; `—` |
| Indicador de nivel | `indicador_nivel` (tipo, texto) | no | `—` |

## 7. Medidas de la receta: clase y origen

**`build_tank`** (accesorios, F20-08):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `ladder_material`, `hatch_side_mm`, `vent_dn_mm`, `overflow_dn_mm`, `drain_dn_mm`, `level_indicator` | atributo opcional; sin él, `sin_dato` (no se dibuja) | dato del diseño | — | — | — |
| `overflow_rise_m` | cota de rebose − solera | dato del diseño | — | — | — |
| `hatch_cover_material`, `pipe_material` | `sin_dato` | forma de catálogo | `—` | sin fuente | — |
| `rung_spacing_m` | forma con `fuente` | forma de catálogo | 0,30 m | sí | [R3 §3.1 g]; [R5 §4.7] |
| `rung_bar_m` | forma con `fuente` | forma de catálogo | 0,019 m | sí (3/4", ≥ 19 mm) | [R3 §3.1 g]; [R5 §4.7] |
| `hatch_curb_height_m` | forma con `fuente` | adaptable al sitio | 0,05 m | sí (mínimo) | [R2 B.9.7.4] |
| `vent_above_roof_m` | forma con `fuente` | adaptable al sitio | 0,30 m | sí (mínimo) | [R4 §4.6.6] |
| `ladder_width_m`, `ladder_standoff_m`, `ladder_rail_m`, `ladder_above_roof_m` | forma | forma de catálogo | 0,45 / 0,20 / 0,05 / 1,0 m | sin fuente (ámbar) | — |
| `hatch_curb_wall_m`, `hatch_cover_m`, `hatch_margin_m` | forma | adaptable al sitio | 0,10 / 0,05 / 0,30 m | sin fuente (ámbar) | — |
| `vent_reach_m` | forma | forma de catálogo | 0,30 m | sin fuente (ámbar) | — |
| `accessory_azimuth_deg`, `drain_offset_deg` | forma con `dibujo` (consejo del 01/12) | colocación del dibujo, no medida de la obra | 90° / 20° | no aplica: solo dicen dónde se dibujan la escalera, la tapa, el rebose (al lado opuesto) y el desagüe alrededor del tanque; no cambian ninguna medida ni el despiece, y el inspector no los lista | — |

**Despiece** (D24): `escalera`, `tapa_acceso`, `ventilacion`, `rebose`, `desague`,
`indicador_nivel` (piezas; los tubos con su DN y material `—`); `brocal` (volumen). Cada uno es `—`
con su motivo si el diseño no lo declara.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La escalera interior no se dibuja | [R2 B.9.7.4]; [R3 §3.1 g] | componente opcional `escalera_interior` (peldaños anclados al muro bajo la tapa) |
| P2 | Jaula de la escalera marinera (elevados) | [R5 §4.7]; [R4 §4.7.4] | dibujarla en la receta del elevado (F20-08, P2 de [agua.tanque](agua.tanque.md)) |
| P3 | El rebose es un tramo horizontal a la cota de rebose; MAPAS lo pone vertical con trampa | [R5 I.5.1] | forma del rebose como atributo (`vertical`/`horizontal`) |
| P4 | La cubierta no se perfora bajo la tapa | — | abertura en la losa cuando haya tapa |
| P5 | Posición en planta de los accesorios (colocación de dibujo, `dibujo`) | — | azimut de los accesorios como dato del diseño |
| P7 | La cifra «0,60 x 0,0 m» de OPS/CEPIS [R4 §4.7.3] es una errata de la copia: su texto la trae así | [R4 §4.7.3, p. 25] | cotejada el 09/12 (F20-08c): sin segunda copia (bvsde.paho.org no resuelve; old2019.sswm.info sirve el mismo PDF); la ficha la cita literal como errata y la receta no la usa |
| P6 | Cámara de rebose y válvulas de entrada, salida y desagüe | [R2 B.9.6.3]; [R1 §5.2] | en [agua.caseta-valvulas](agua.caseta-valvulas.md) |

## 9. Fuentes citadas

Las de [agua.tanque](agua.tanque.md) §9 (R1–R7).

**Fuentes pendientes:** catálogos de tapas sanitarias, escaleras, ventilaciones e indicadores de
nivel; CPE INEN 5 (Ecuador).
