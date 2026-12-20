# Reja y criba (`comun.reja` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `comun.reja` | `gruesos_manual` | `tools/blender/build_plant_screen.receta.json` | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-07) |
| `comun.reja` | `gruesos_mecanica` | ídem | ídem |
| `comun.reja` | `finos` | sin receta | ídem (solo §1–§4) |
| `comun.reja` | `criba_estatica`, `tamiz_rotativo` | sin receta | sin fuente de diseño leída (son de producto) |
| `comun.reja` | `colador` | sin receta | fuera de F20-07 (captación por bombeo) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Colombia (RAS 2000 Título E, derogado por la Resolución 0330 de 2017 y
> el Título E de 2021, que es por desempeño y ya no trae geometría), Perú (RNE OS.090, copia
> regional sin fecha leída) y México (CONAGUA MAPAS, libro 26). **Faltan** Ecuador (CPE INEN 5) y la
> Resolución 0330 en su texto, y **cualquier fabricante** de rejas o rastrillos mecánicos: las
> medidas de producto (carcasa del rastrillo, plataforma) no tienen fuente.
>
> **RAS 2000 Título E (consejo, 01/12, ratificado por el usuario el 09/12):** se cita rotulado «derogado», junto
> a los documentos vigentes, la Resolución 0330 de 2017 y el Título E de 2021 (no leídos para esta
> ficha). Sus cifras de geometría son **referencia histórica**, no norma colombiana vigente; el Título
> E de 2021 no se cita nunca para geometría.

## 1. Qué es

Barras paralelas, inclinadas, en un canal de hormigón a la entrada de la planta de aguas residuales,
que retienen los sólidos gruesos; se limpian con rastrillo a mano o con un mecanismo. MAPAS las llama
«rejillas» y OS.090 «cribas» [R4 §1.1, p. 2]; [R2 5.3.1, p. 24].

## 2. Cuándo se usa y cuándo no

- **Se usa:** al inicio de toda PTAR, antes del desarenador: la norma peruana pide que el diseño
  incluya cribas con su plataforma de operación y drenaje del material cribado [R2 5.3.1.3, p. 24].
- **Canales:** la OS.090 dice tres arreglos: 3 canales con uno de bypass, 2 canales cada uno para el
  caudal máximo horario, o 1 canal con bypass en instalaciones pequeñas [R2 5.3.1.4, pp. 24–25].
- **`gruesos_manual` o `gruesos_mecanica`:** MAPAS dice que se limpian a mano las de 25–50 mm de paso
  inclinadas 45–60° sobre la horizontal, y de forma automática las de 75–90° [R4 §1.1.2, p. 2]; el RAS
  da 15–50 mm de separación con limpieza manual y 3–77 mm con mecánica [R1 E.4.4.2.3, p. E.50].
- **`finos`:** abertura de 25 mm o menos (registro); no se leyó una fuente propia de diseño.
- **Cómo lo distingue el agente de ingesta:** «reja», «rejilla», «criba» en la entrada de la planta.
  Si el plano dibuja un rastrillo motorizado o dice «limpieza mecánica», `gruesos_mecanica`. Si no se
  sabe la limpieza, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Canal (`losa_fondo`, `muros`) | sin material en las fuentes leídas | — | — |
| Barras (`barras`) | barras rectangulares; sin material en las fuentes leídas | — | [R2 5.3.1.5 a, p. 25] |
| Guías y apoyo | la reja va en guías laterales de perfil «U» y apoya en un perfil «L» o en una grada de concreto | — | [R2 5.3.1.5 h, p. 26] |
| Plataforma (`plataforma`) | plataforma de operación y drenaje del material cribado, con barandas | placa perforada donde escurren los desechos (MAPAS) | [R2 5.3.1.3, p. 24]; [R4 §1.1.2, p. 2] |
| Rastrillo (`rastrillo`) | mecanismo del fabricante | — | sin fuente de producto |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Sección de las barras | la OS.090 dice 5–15 mm de espesor y 30–75 mm de ancho; Metcalf & Eddy, citado por MAPAS, 5,08–15,24 mm × 25,4–38,1 mm | [R2 5.3.1.5 a, p. 25]; [R4 tabla 1.3, p. 5] |
| Separación entre barras | la OS.090 dice 20–50 mm (no más de 25 mm si la recolección de basura es deficiente); el RAS, 15–50 mm (manual) y 3–77 mm (mecánica); MAPAS, 25–50 mm (manual) y 6–38 mm (mecánica) | [R2 5.3.1.5 b, p. 25]; [R1 E.4.4.2.3, p. E.50]; [R4 §1.1.2–1.1.3, pp. 2–3] |
| Inclinación | la OS.090 dice 45–60° sobre la horizontal (manual); MAPAS, 45–60° (manual) y 75–90° (automática) sobre la horizontal. La ficha no elige | [R2 5.3.1.5 f, p. 25]; [R4 §1.1.2, p. 2] |
| Borde libre del canal | el ejemplo de MAPAS usa 0,30 m; la OS.090 pide comprobarlo con el caudal máximo horario | [R4 §1.2.1, p. 6]; [R2 5.3.1.5, p. 25] |
| Pérdida de carga | el RAS dice que nunca pase de 75 cm | [R1 E.4.4.2.6, p. E.51] |

**El diseñador lo declara; la app no lo usa:** velocidades de aproximación y entre barras (RAS
0,3–0,6 m/s manual, 0,6–1,2 m/s mecánica entre barras; OS.090 0,60–0,75 m/s entre barras limpias),
factores de forma de Kirschmer (RAS tabla E.4.6) y pérdida de carga [R1 E.4.4.2.4–6, pp. E.50–51];
[R2 5.3.1.5 c–d, p. 25].

## 5. Cómo se construye

Canal de hormigón con la reja en guías laterales en «U», apoyada en un perfil «L» o una grada de
concreto [R2 5.3.1.5 h, p. 26]; el canal de aproximación llega, idealmente, perpendicular a las
barras; el sitio tiene escaleras de acceso, iluminación y ventilación [R1 E.4.4.2.2, p. E.50]; la
plataforma lleva barandas y drena el material cribado hacia el canal [R2 5.3.1.3, p. 24].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Ancho del canal, altura, inclinación | `ancho`, `altura`, `inclinacion` | sí | sin pieza |
| Abertura y espesor de barra | `abertura`, `espesor_barra` | sí | sin pieza |
| Espesor de los muros | `espesor_pared` | sí | sin pieza |
| Ancho de la barra en el sentido del flujo | `profundidad_barra` (nuevo, F20-07) | no | forma de la receta en ámbar |
| Material del canal y de las barras | no existe | no | `—` en el despiece (dato del producto) |

## 7. Medidas de la receta: clase y origen

**`build_plant_screen`** (`gruesos_manual`, `gruesos_mecanica`):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `width_m`, `screen_height_m`, `inclination_deg`, `opening_mm`, `bar_thickness_mm`, `wall_thickness_m`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `bar_depth_m` | atributo opcional `profundidad_barra` (F20-07) | adaptable al sitio | sin el dato, 0,05 m **sin fuente** (ámbar) | dentro del rango de la OS.090 (30–75 mm), pero el valor lo elige el diseño | [R2 5.3.1.5 a, p. 25] |
| `channel_length_m` | forma | adaptable al sitio | 3,0 m, **sin fuente** (ámbar) | sin fuente | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m, **sin fuente** (ámbar) | sin fuente | — |
| `channel_material`, `bar_material` | `sin_dato` (F20-07; antes forma hormigón y acero) | forma de catálogo | `—` | ninguna fuente leída da el material | — |
| `housing_depth_m`, `housing_height_m` | forma | forma de catálogo | 0,6 × 0,5 m, **sin fuente** (ámbar) | carcasa del rastrillo: dato del fabricante | — |
| `platform_depth_m`, `platform_thickness_m` | forma | adaptable al sitio | 0,5 m y 0,05 m, **sin fuente** (ámbar) | la plataforma existe [R2 5.3.1.3]; sus medidas no tienen fuente | — |

**Despiece** (D24): `losa_fondo`, `muros` (volumen); `barras`, `rastrillo` (solo `gruesos_mecanica`)
y `plataforma` en piezas, con material `—`.

**En ámbar, sin fuente (consejo, 01/12):** el canal de 3,0 m (`channel_length_m`) y el ancho de barra
de 0,05 m (`bar_depth_m` cuando el diseño no da `profundidad_barra`). Ninguna fuente leída da esos
valores; que 0,05 m caiga en los 30–75 mm de la OS.090 no lo convierte en dato citado.

**Pieza de respaldo (sin pieza horneada, VR-07):** la reja se dibuja dentro de su tramo de canal, del
largo de `channel_length_m` de esta misma receta (3,0 m, «forma de la receta, sin fuente»; el núcleo
lee la receta de `tools/blender`, y una prueba la compara con la copia de `biblioteca-oficial`): losa
y dos muros de `espesor_pared`, ancho libre `ancho`, altura `altura`, y el marco y las barras
atravesados al flujo, inclinados `inclinacion` sobre la horizontal con la cabeza aguas abajo, como
los inclina la receta. El canal sigue el flujo del colector que sale de la reja (si no hay, el del que
entra), y cada colector termina en la cara exterior del canal que cruza, donde la receta pone su
ancla (`rect_exit`): a lo largo, a medio canal; de lado, en la cara de un muro. Lo que el diseño no da,
o da de forma que no se puede dibujar, se dibuja con la proporción de antes (ancho 1,2 m, altura 1,4 m,
muros de 0,12 m, barras verticales, 8 barras) y la nota del inspector y de `redes objeto ver` lo dice
(«proporción de dibujo»); no se rellena ningún atributo. La losa del respaldo tiene el espesor de los
muros, no el `floor_thickness_m` de la receta. Si el eje de un colector que entra cruza la cara del
canal aguas abajo del marco y las barras, la nota lo dice («el colector CL-307 entra aguas abajo de
la reja: el agua que trae no cruza las barras; el dibujo sigue al diseño y no se corrige»); el
dibujo no se acomoda (decisión de Jonnathan del 19/12).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | La reja manual no dibuja la placa perforada de escurrido ni las barandas de la plataforma | [R2 5.3.1.3]; [R4 §1.1.2] | barandas y placa como partes de la plataforma, con medidas del diseño |
| P2 | Las guías «U» y el apoyo «L» no se dibujan | [R2 5.3.1.5 h] | perfiles de apoyo si el diseño los declara |
| P3 | Compuerta, canal de bypass y ataguías (tablones de cierre) de la reja (OS.090 pide bypass en los arreglos de 1 y 3 canales) | [R2 5.3.1.4] | solo si el diseño los declara: compuertas como objetos aparte (`comun.compuerta`), bypass como otro canal, ataguías como componente opcional del canal; revisar que la cadena demo los traiga |
| P4 | `finos` sin receta | — | variante de la misma receta |
| P5 | Material del canal y de las barras | — | atributo opcional `material` en `comun.reja` |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS 2000, Título E «Tratamiento de aguas residuales» | Ministerio de Desarrollo Económico, Colombia (hoy MinVivienda) | 2000 (derogado: la Resolución 0330 de 2017 y el Título E de 2021 lo reemplazan) | E.4.4.2 (pp. E.50–E.51) | https://minvivienda.gov.co/sites/default/files/documentos/010710_ras_titulo_e_.pdf |
| R2 | Norma OS.090 «Plantas de tratamiento de aguas residuales» (RNE) | Ministerio de Vivienda, Perú; copia de la Gerencia Regional de Salud de Arequipa | sin fecha en la copia (2006 o la del DS 022-2009: **sin verificar**) | 5.3.1 (pp. 24–26) | https://www.saludarequipa.gob.pe/desa/archivos/Normas_Legales/saneamiento/OS.090.pdf |
| R4 | MAPAS, libro 26: Diseño de plantas de tratamiento de aguas residuales municipales: pretratamiento y tratamiento primario | CONAGUA, México | 2015 | §1.1–1.2, tablas 1.2 y 1.3 (pp. 2–6) | https://sswm.info/sites/default/files/reference_attachments/CONAGUA%202015.%20Manual%20%20Pretratamiento%20y%20Tratamiento%20primario..pdf |

**Fuentes pendientes:** OS.090 oficial del DS 022-2009 (gob.pe respondió 403); Resolución 0330 de
2017 (no se abrió en esta ronda); CPE INEN 5 (Ecuador); fichas de fabricante de rejas y rastrillos.
