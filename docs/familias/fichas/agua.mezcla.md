# Mezcla rápida (`agua.mezcla`, todos los subtipos, y la canaleta Parshall como mezclador)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.mezcla` | `resalto_hidraulico` | `tools/blender/build_plant_mixer.receta.json` | borrador, aprobado por el consejo como borrador (01/12) |
| `comun.aforador` | `parshall`, función **mezcla** | `tools/blender/build_parshall_flume.receta.json` | ídem; sigue siendo `comun.aforador` (sin familia duplicada); ficha del aforador: [comun.aforador](comun.aforador.md) |
| `agua.mezcla` | `vertedero_lateral`, `mecanica`, `mezclador_estatico`, `inyeccion` | sin receta (P3) | ídem |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no dimensiona
> una planta (D4): gradientes, números de Froude y tiempos son del diseño. Método: [LEEME](LEEME.md).
> Fuentes leídas el 01/12/2026; referencias [R#] en §9 (las mismas de [agua.floculador](agua.floculador.md)).
>
> **Fuentes:** regionales de Colombia (RAS Título C) y Nicaragua (INAA). **Faltan Perú** (RNE OS.020),
> **Ecuador** (CPE INEN 5 Parte 9-1), **México** (MAPAS), el manual OPS/CEPIS de diseño y **cualquier
> fuente de producto** (mezcladores estáticos, agitadores, difusores, canaletas Parshall
> prefabricadas).

## 1. Qué es

Primera unidad de la planta: dispersa el coagulante en toda la masa de agua en segundos. El RAS dice
que «Todo sistema de coagulación debe contar con una mezcla rápida capaz de dispersar los
coagulantes en el agua» [R1 C.C.2, p. 218]. Puede ser hidráulica (resalto, vertedero, difusor,
mezclador estático) o mecánica [R1 C.3.3, p. 79]; [R2 §9.2.4.2, p. 35].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `resalto_hidraulico` | resalto en un canal con cambio de pendiente o en la garganta de una canaleta Parshall | [R1 C.C.2 1 a, p. 219]; [R2 §9.2.4.2 B 1, p. 35] |
| `vertedero_lateral` | caída sobre un vertedero, con la dosificación a lo largo de la cresta; también mide el caudal | [R1 C.C.2 1 c, p. 219] |
| `mecanica` | tanque circular o cuadrado con hélice, paletas o turbina | [R1 C.C.2 2, p. 219]; [R2 §9.2.4.2 C, p. 35] |
| `mezclador_estatico` | elementos insertados en la tubería, de acero inoxidable o cerámica | [R1 C.C.2 1 d, p. 219] |
| `inyeccion` | difusor de tubo perforado o inyectores en la tubería | [R1 C.C.2 1 b, p. 219]; [R2 §9.2.4.2 B 2–3, p. 35] |

## 2. Cuándo se usa y cuándo no

- **Hidráulica en plantas pequeñas:** el RAS dice «Para los niveles de complejidad de sistema bajo y
  medio, no se recomienda el empleo de mezcladores mecánicos sino hidráulicos» [R1 C.3.3, p. 79].
- **Parshall como mezclador:** el RAS admite la canaleta Parshall para generar el resalto «siempre y
  cuando no trabaje ahogado» [R1 C.C.2 1 a, p. 219]. INAA la prefiere, con los vertederos, porque
  además mide el caudal de entrada, y da una tabla de estructura por capacidad de planta (canaleta
  Parshall, vertedero rectangular o canal con cambio de pendiente, y vertedero triangular
  «preferiblemente para Q < 30 lit/seg»); en la copia OCR leída no se puede asignar con certeza cada
  rango a su estructura [R2 §9.2.4.2 B, p. 35]. En el registro la Parshall es
  `comun.aforador` · `parshall` y su **función** en la planta es **mezcla** (consejo del 01/12, Q1): no
  hay familia duplicada ni objeto `agua.mezcla` aparte; si es el mezclador, el plan lo dice en la
  cadena con el atributo opcional `funcion: mezcla` (consejo del 01/12 sobre F20-08, Q3). Sin él el
  inspector muestra «función —»: la función nunca se deduce de la posición de la unidad y la receta
  `build_parshall_flume` no la lee, así que no crea ningún valor por defecto.
- **Vertederos:** el RAS los admite solo en complejidad baja y media [R1 C.C.2 1 c, p. 219].
- **Cerca de la dosificación:** las unidades de mezcla rápida van preferiblemente cerca del cuarto de
  dosificación [R1 C.C.2, p. 218].
- **Cómo lo distingue el agente de ingesta:** «mezcla rápida», «resalto», «rampa», «Parshall» (ver
  arriba), «vertedero de mezcla», «mezclador estático», «difusor». Si la entrega solo dice «mezcla»,
  pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa, muros y rampa (`losa_fondo`, `muros`, `caida`) | canal de hormigón (ninguna fuente leída fija el material) | dientes o perfil Creager al pie del vertedero para fijar el resalto | [R1 C.C.2 3, p. 220] |
| Punto de aplicación del coagulante | en el punto de mayor turbulencia, constante y uniforme | eyector, regadera o tubo perforado | [R1 C.C.2 1 b, p. 220; operación b–c, p. 221] |
| Difusor | tubo perforado o canaleta de distribución | — | [R1 C.C.2 1 b, p. 219] |
| Mezclador estático | acero inoxidable o cerámica | — | [R1 C.C.2 1 d, p. 219] |
| Control del resalto | dispositivo aguas abajo que controla su posición | — | [R1 C.C.2 1 a, p. 220] |
| Reglas de nivel (Parshall) | dos reglas fijas niveladas en los puntos de medición | — | [R1 C.C.2 operación f, p. 221] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Relación altura del agua / ancho de la canaleta (Ha/w) | el RAS dice 0,4 a 0,8 | — | [R1 C.C.2 1 a, p. 220] |
| Difusor de tubo perforado | orificios de ≤ 3 mm cada ≤ 0,10 m, chorro de ≈ 3 m/s perpendicular al flujo | — | [R1 C.C.2 2, p. 220]; [R2 §9.2.4.2 B 2, p. 35] |
| Mezclador mecánico | al menos dos unidades; pantallas transversales contra vórtices; entrada por abajo y salida por arriba | — | [R1 C.C.2 2, pp. 219–221] |
| Dimensiones de la canaleta Parshall | **sin dato**: no se leyó la tabla normalizada en ninguna fuente; el diseño declara su fila (el registro lo pide así desde F20-08b) | — | sin fuente leída |

**El diseñador lo declara; la app no lo usa:** número de Froude (1,7–2,5 o 4,5–9,0 según el RAS;
4,5–9 según INAA), gradiente medio (1000–2000 s⁻¹ en el resalto; 500–2000 s⁻¹ en el mecánico),
tiempo de mezcla (< 1 s; 1–10 s por barrido; < 60 s en el mecánico), velocidad mínima en la garganta
(> 2 m/s) y del efluente (≈ 0,75 m/s) [R1 C.C.2, pp. 218–221]; [R2 §9.2.4.2, p. 35].

## 5. Cómo se construye

- El resalto debe producirse en la garganta; el dispositivo se diseña para garantizarlo [R1 C.C.2 1 a,
  p. 219].
- En vertederos, sectores dentados o perfil Creager al pie para fijar el resalto [R1 C.C.2 3, p. 220].
- El paso de la mezcla al floculador debe ser instantáneo, sin canales largos [R2 §9.2.4.3, p. 36];
  [R1 C.3.4.3, p. 81].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho, altura útil | `largo`, `ancho`, `altura_util` | sí | sin pieza |
| Altura de caída y longitud del resalto | `altura_caida`, `longitud_resalto` | sí | sin pieza |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Parshall: garganta, entrada, salida, longitudes, muros, depresiones | `ancho_garganta`, `longitud_garganta`, `ancho_entrada`, `ancho_salida`, `longitud_convergente`, `longitud_divergente`, `altura_muro`, `depresion_garganta`, `desnivel_salida` (de `comun.aforador`) | sí | sin pieza |
| Gradiente, tiempo, dosis | `gradiente_diseno`, `tiempo_mezcla`, `dosis_coagulante` | no | `—`; la app no los calcula |

## 7. Medidas de la receta: clase y origen

**`build_plant_mixer`** (resalto hidráulico):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `height_m`, `drop_height_m`, `jump_length_m`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `drop_run_m` | forma | adaptable al sitio | 0,40 m (avance de la rampa de caída) | sin fuente | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente | — |

**`build_parshall_flume`** (`comun.aforador` · `parshall`): todas sus medidas son dato del diseño
(fila de la tabla normalizada que el diseño eligió); solo `floor_thickness_m` (0,25 m) es forma, sin
fuente. Su despiece ya lista `canal_llegada` y `limnimetro` como `—` con su motivo.

**Despiece** (D24): `losa_fondo`, `muros`, `caida` (volumen).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El punto de aplicación del coagulante (difusor o regadera) no se dibuja | [R1 C.C.2] | componente opcional cuando el diseño lo declare |
| P2 | Dispositivo de control del resalto aguas abajo | [R1 C.C.2 1 a] | dibujarlo cuando el diseño lo declare |
| P3 | Vertedero, mecánica, estático e inyección sin receta | [R1 C.C.2] | recetas cuando haya fichas de producto (mezclador estático, agitador) |
| P4 | Ficha de la canaleta Parshall como medidor (tabla normalizada) | — | leer la tabla de dimensiones de una fuente (norma ISO 9826 o manual regional) |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.3.3 (p. 79), C.3.4.3 (p. 81) y ficha C.C.2 (pp. 218–222) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |
| R2 | Normas técnicas para el diseño de abastecimiento y potabilización del agua | INAA, Nicaragua | sin fecha en la copia leída | §9.2.4.2 y §9.2.4.3 (páginas 35–36 del PDF, OCR) | https://faolex.fao.org/docs/pdf/nic23129.pdf |

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9; tabla normalizada de la
canaleta Parshall de una fuente leída; fichas de mezcladores estáticos y agitadores.
