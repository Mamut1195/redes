# Sedimentador de agua potable (`agua.sedimentador`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.sedimentador` | `convencional` (flujo horizontal) | `tools/blender/build_plant_sedimentator.receta.json` | borrador, aprobado por el consejo como borrador (01/12) |
| `agua.sedimentador` | `alta_tasa_placas`, `lamela_tubular` | sin receta (P4) | ídem |
| `agua.sedimentador` | `manto_lodos`, `decantador_contacto` | sin receta | ídem |

> **Consejo del 01/12 sobre F20-06 (ratificado por el usuario el 09/12):** RAS 2010 Título C, edición anterior;
> Res. 0330/2017 no leída. Ninguna cifra de esta ficha se presenta como norma colombiana vigente.
> Estado: borrador, aprobado por el consejo como borrador (01/12); no pasa a definitiva hasta citar
> OPS/CEPIS y al menos Perú (OS.020) o Ecuador (INEN).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. La app no dimensiona
> una planta (D4): cargas, tiempos y velocidades son del diseño. Método: [LEEME](LEEME.md). Fuentes
> leídas el 01/12/2026; referencias [R#] en §9 (las mismas de [agua.floculador](agua.floculador.md)).
>
> **Fuentes:** regionales de Colombia (RAS Título C) y Nicaragua (INAA). **Faltan Perú** (RNE OS.020),
> **Ecuador** (CPE INEN 5 Parte 9-1), **México** (MAPAS), el manual OPS/CEPIS de diseño y **cualquier
> fuente de producto** (módulos de placas o tubos, canaletas, pantallas difusoras). El clarificador
> circular de aguas residuales es `saneamiento.sedimentador` (F20-07), no esta ficha.

## 1. Qué es

Unidad que separa el flóculo por gravedad después de la floculación. El RAS dice que debe constar de
«zona de entrada, zona de sedimentación, zona de salida y zona de recolección de lodos» [R1 C.3.5.1,
p. 82]. INAA lo llama decantación o sedimentación floculenta [R2 §9.2.4.4, p. 37].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `convencional` | tanque rectangular de flujo horizontal con pantalla difusora a la entrada, canaletas o vertederos a la salida y tolva o fondo inclinado para el lodo | [R1 C.S.1, pp. 232–234]; [R2 §9.2.4.4 2, p. 38] |
| `alta_tasa_placas` | tanque con placas paralelas inclinadas por las que el agua sube en flujo laminar | [R1 C.S.3, pp. 238–239]; [R2 §9.2.4.4 3, p. 39] |
| `lamela_tubular` | ídem con módulos de tubos (circulares, cuadrados, hexagonales…) | [R1 C.S.3, p. 238] |
| `manto_lodos` | manto de lodos de suspensión hidráulica o mecánica (la ficha C.S.4 del RAS no se leyó) | [R1 C.3.5.1, pp. 82–83] |
| `decantador_contacto` | sin descripción propia en las fuentes leídas | — |

## 2. Cuándo se usa y cuándo no

- **Se usa** siempre que haya coagulación de barrido o por adsorción; en otros casos es opcional
  según los ensayos [R1 C.3.5.1, p. 82].
- **Plantas pequeñas y medianas:** en los niveles de complejidad bajo y medio el RAS acepta el de flujo
  horizontal o el de alta tasa y **no acepta** el de manto de lodos [R1 C.3.5.1, p. 83]. El RAS dice
  también que el de flujo horizontal «ha entrado en desuso debido al gran espacio que ocupa» [R1 C.S.1,
  p. 232]. **Lo que se construye hoy en plantas pequeñas y medianas es el sedimentador de alta tasa,
  de placas o de tubos** (`alta_tasa_placas`, `lamela_tubular`); **aún no tienen receta** (P4) y sin
  ella el objeto queda sin pieza horneada (consejo del 01/12).
- **Número de unidades:** las dos normas piden al menos dos [R1 C.3.5.1 a, p. 83]; [R2 §9.2.4.4 5,
  p. 40]; el RAS pide tres en complejidad media alta y alta [R1 C.S.1 16, p. 234].
- **No es esta familia:** el desarenador (`comun.desarenador`), el clarificador de aguas residuales
  (`saneamiento.sedimentador`).
- **Cómo lo distingue el agente de ingesta:** «sedimentador», «decantador»; «de placas», «de alta
  tasa», «laminar» → `alta_tasa_placas`; «módulos tubulares» → `lamela_tubular`; «de manto de lodos»,
  «pulsator» → `manto_lodos`. Si no se sabe, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Losa, tolva y muros (`losa_fondo`, `tolva`, `muros`) | tanque de hormigón (ninguna fuente leída fija el material) | tolvas continuas o separadas por orificio | [R1 C.S.5 5, p. 244]; [R2 §9.2.4.4 4, pp. 39–40] |
| Pantalla difusora (`pantalla_difusora`) | pantalla perforada o tabique difusor (sin material en las fuentes) | — | [R1 C.S.1 1, p. 233]; [R2 §9.2.4.4 2 B, p. 38] |
| Canaletas o vertederos de salida (`canaletas`) | el RAS dice «No deben emplearse canaletas lisas, todas deben ser dentadas o con orificio» | tubos perforados sumergidos | [R1 C.3.5.1 b, p. 83] |
| Placas (alta tasa) | plástico (RAS); madera o plástico (INAA); las dos normas citan también asbesto-cemento, cita heredada y no práctica actual | placa angosta o profunda; las medidas que dan las normas son **cita de producto en una norma**, no catálogo leído | [R1 C.S.3, pp. 238–239]; [R2 §9.2.4.4 3, p. 39] |
| Purga de lodos (`purga`) | sin material en las fuentes leídas | múltiple perforado, sifones | [R1 C.S.5, pp. 244–245]; [R2 §9.2.4.4 4, p. 40] |
| Acceso | escaleras permanentes o escalones interiores y barandas en las zonas de paso | — | [R1 C.3.5.1 c, p. 83] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Pantalla difusora: distancia a la pared de entrada | el RAS dice 0,7 a 1,00 m (pantalla) y 0,80 m (tabique difusor) | — | [R1 C.S.1 1 ii y 12, pp. 233–234] |
| Orificios de la pantalla | los más bajos a 1/4–1/5 de la altura del agua sobre el fondo; los más altos a 1/5–1/6 bajo la superficie | altura del agua | [R1 C.S.1 1 i, p. 233]; INAA no pone orificios en el quinto superior ni en el inferior [R2 §9.2.4.4 2 B, p. 38] |
| Altura del agua (horizontal) | el RAS dice 4 a 5 m | — | [R1 C.S.1 10, p. 234] |
| Proporciones (horizontal) | el RAS dice ancho:largo 1:4 a 1:8 y largo:profundidad 5:1 a 25:1; INAA, L/B 2 a 5 y L/H 6 a 20. La ficha no elige | — | [R1 C.S.1 15, p. 234]; [R2 §9.2.4.4 2 A, p. 38] |
| Pendiente del fondo (horizontal) | el RAS dice mayor del 2 %, entre 5 y 10 %; INAA, 4 % hacia la entrada, o tolva de 45° a 60° | limpieza manual o hidráulica | [R1 C.S.1 11, p. 234]; [R2 §9.2.4.4 D, p. 39] |
| Paredes de la tolva | el RAS dice 30° a 60°; INAA, 45° a 60° | lodo pesado o liviano | [R1 C.S.5 5 a, p. 244]; [R2 §9.2.4.4 4 a, p. 40] |
| Canaletas de salida | INAA dice canaletas o tubos en el 25 % final de la longitud, separados 0,25 a 0,60 de la altura; el RAS, prolongables a 1/3 de la longitud | — | [R2 §9.2.4.4 2 C, p. 38]; [R1 C.S.1 3, p. 233] |
| Placas: inclinación y separación | el RAS dice 45° a 60° y 5 cm entre placas; INAA, 40° a 60° | — | [R1 C.S.3 6, p. 239]; [R2 §9.2.4.4 3 A 2, p. 39] |
| Placas de asbesto-cemento | espesor 8 a 10 mm; longitud inclinada 1 a 2 m | — | [R1 C.S.3 6, p. 239] |
| Agua sobre y bajo las placas | al menos 1 m por encima del bloque y 50 cm por debajo | — | [R1 C.S.3 6, p. 239] |
| Profundidad del tanque de alta tasa | el RAS dice 4 a 5,5 m, y 3 a 5 m más abajo en la misma ficha | — | [R1 C.S.3 2 y 6, p. 239] |

**El diseñador lo declara; la app no lo usa:** tiempo de detención (2–4 h horizontal; 10–15 o 15–25
min alta tasa), carga superficial (15–30, 20–45 o 120–300 m³/m²·d según el tipo; INAA da la tabla
tasa–tiempo), velocidad horizontal ≤ 1 cm/s (RAS) o < 0,75 cm/s (INAA), gasto de vertederos (6 a
12 m³/h por metro, RAS; ≤ 3 L/s por metro, INAA), número de Reynolds, vaciado en menos de 6 h,
almacenamiento de 60 días de lodo [R1 C.S.1, C.S.3, C.S.5, pp. 233–245]; [R2 §9.2.4.4, pp. 37–40].

## 5. Cómo se construye

- Entrada por un dispositivo que reparta el caudal en toda la sección (vertedero a todo lo ancho y
  pantalla difusora), con el gradiente de la última cámara del floculador [R1 C.S.1, p. 232]; [R2
  §9.2.4.4 2 B, p. 38].
- Salida por vertederos, canaletas dentadas o tubos perforados [R1 C.S.1 3, p. 233].
- Fondo con pendiente o tolvas y válvula de descarga accesible; con alta tasa, extracción continua por
  múltiples perforados sobre superficies inclinadas de 45° a 60° [R1 C.S.3 8, p. 240; C.S.5, p. 244].
- Escaleras o escalones para bajar al fondo y barandas [R1 C.3.5.1 c, p. 83].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo, ancho, altura útil y tirante | `largo`, `ancho`, `altura_util`, `tirante` | sí | sin pieza |
| DN de la purga | `diametro_purga` | sí | sin pieza |
| Espesor de muros y material | `espesor_pared`, `material` | sí | sin pieza |
| Placas: número, separación y ángulo | `numero_placas`, `separacion_placas`, `angulo_placas` | sí, cuando haya receta de alta tasa | — |
| Carga superficial, tiempo | `carga_superficial`, `tiempo_retencion` | no | `—`; la app no los calcula |

## 7. Medidas de la receta: clase y origen

**`build_plant_sedimentator`** (convencional):

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `length_m`, `width_m`, `height_m`, `water_depth_m`, `drain_dn_mm`, `wall_thickness_m`, `body_material`, `connections` | atributo, conexiones | dato del diseño | — | — | — |
| `diffuser_offset_m` | forma con `fuente` | adaptable al sitio | 1,0 m | sí: 0,7 a 1,00 m | [R1 C.S.1 12, p. 234] |
| `hopper_length_m`, `hopper_depth_m`, `hopper_bottom_m` | forma | adaptable al sitio | 2,0 / 1,0 / 0,6 m | las paredes salen a ≈ 55°, dentro de 30–60° (RAS) y 45–60° (INAA); las medidas, sin fuente | [R1 C.S.5]; [R2 §9.2.4.4 4] |
| `diffuser_thickness_m`, `diffuser_slat_m`, `diffuser_slot_m`, `diffuser_bottom_gap_m` | forma | forma de catálogo | 0,10 / 0,25 / 0,10 / 0,40 m | sin fuente (las normas dan los orificios en fracciones de la altura del agua, no en metros) | — |
| `launder_count`, `launder_spacing_m`, `launder_width_m`, `launder_depth_m`, `launder_plate_m` | forma | adaptable al sitio | 2 / 1,2 / 0,4 / 0,4 / 0,06 m | sin fuente; además el RAS pide canaletas dentadas y la receta las dibuja lisas (P2) | [R1 C.3.5.1 b] |
| `diffuser_material`, `launder_material`, `drain_material` | `sin_dato` (F20-06; antes polietileno, fibra de vidrio y PVC) | forma de catálogo | `—` | ninguna fuente leída da esos materiales | — |
| `floor_thickness_m` | forma | adaptable al sitio | 0,25 m | sin fuente | — |
| `segments` | forma | resolución de la malla | 24 | — | — |

**Despiece** (D24): `losa_fondo`, `tolva`, `muros` (volumen); `pantalla_difusora`, `canaletas`,
`purga` (piezas, material `—`).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Materiales de pantalla, canaletas y purga no constan | — | atributos opcionales del diseño o catálogo del fabricante (D22); mientras, `—` |
| P2 | Canaletas dentadas o con orificios, nunca lisas | [R1 C.3.5.1 b] | dibujar dientes en V o una fila de orificios |
| P3 | Pendiente del fondo hacia la entrada (limpieza manual) | [R1 C.S.1 11]; [R2 §9.2.4.4 D] | atributo opcional `pendiente_fondo`; la tolva actual queda como alternativa |
| P4 | `alta_tasa_placas` y `lamela_tubular` sin receta (son lo que se construye hoy en plantas pequeñas y medianas; ticket del consejo del 01/12) | [R1 C.S.3]; [R2 §9.2.4.4 3] | receta con placas inclinadas (`angulo_placas`, `separacion_placas`, `numero_placas`), canal de entrada bajo las placas y tolvas con múltiple |
| P5 | Escaleras o escalones de acceso y barandas | [R1 C.3.5.1 c] | dibujarlos (forma de catálogo) |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Reglamento Técnico del Sector de Agua Potable y Saneamiento Básico, Título C «Sistemas de potabilización» | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 2010 (PDF de diciembre de 2013) | C.3.5 (pp. 82–84) y fichas C.S.1–C.S.3 y C.S.5 (pp. 232–249) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulo-c-dic-4-2013.pdf |
| R2 | Normas técnicas para el diseño de abastecimiento y potabilización del agua | INAA, Nicaragua | sin fecha en la copia leída | §9.2.4.4 (páginas 37–40 del PDF, OCR) | https://faolex.fao.org/docs/pdf/nic23129.pdf |

**Fuentes pendientes:** las de [agua.floculador](agua.floculador.md) §9 (OS.020, CPE INEN 5 Parte
9-1, OPS/CEPIS 2004, MAPAS, Resolución 0330 de 2017) y fichas de fabricantes de módulos de
sedimentación de placas o tubos.
