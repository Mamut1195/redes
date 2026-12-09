# Estación de bombeo de agua potable (`agua.bombeo`, todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.bombeo` | `camara_humeda` (pozo húmedo, bombas sumergidas o verticales) | sin receta (P1) | borrador, aprobado por el usuario el 09/12, tras el consejo del 01/12 (F20-08) |
| `agua.bombeo` | `camara_seca` (sala de bombas junto al pozo de succión) | sin receta (P1) | ídem |
| `agua.bombeo` | `paquete_compacto` (estación prefabricada) | sin receta (P2) | ídem; sin fuente de producto |
| `agua.bombeo` | `camara_succion` (pozo o cisterna de succión) | sin receta (P1) | ídem |
| `agua.bombeo` | `booster_en_linea` | sin receta | ídem; ninguna fuente leída lo trata |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas. **La app no dimensiona bombas ni pozos** (D4): caudal, altura
> dinámica, potencia, NPSH y volumen del pozo son del diseño. Método: [LEEME](LEEME.md). Fuentes
> leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** Colombia (RAS 2010 Título B, B.8, **edición anterior; Res. 0330/2017 no leída**) y la
> guía OPS/CEPIS/05.161 (Lima, 2005, para poblaciones rurales de hasta 2000 habitantes). **Faltan
> Perú** (RNE OS.040: ninguna copia legible), **Ecuador** (CPE INEN 5), **México** (los libros de MAPAS
> de estaciones de bombeo no se encontraron) y **las guías de instalación de los fabricantes de
> bombas** (Grundfos, KSB, Pedrollo, Barnes no se consultaron; la de Flygt es de aguas residuales y
> está en [saneamiento.bombeo](saneamiento.bombeo.md)).

## 1. Qué es

Conjunto de pozo de succión, bombas, tuberías y válvulas que eleva el agua a un tanque o a la red.
La guía OPS/CEPIS la describe con caseta de bombeo, cisterna o pozo de succión, equipo de bombeo y
tuberías de succión e impulsión [R2 §3]; el RAS trata el pozo de succión, la sala de bombas y sus
equipos [R1 B.8.4–B.8.5, pp. 350–366].

| Subtipo | Qué es | Fuente |
|---|---|---|
| `camara_humeda` | las bombas están dentro del pozo, sumergidas o con eje vertical | [R1 B.8.4.7]; [R2 §3.9] |
| `camara_seca` | las bombas están en una sala seca junto al pozo; la succión cruza el muro | [R1 B.8.5.5.2, p. 359]; [R2 §3.10] |
| `camara_succion` | el pozo o cisterna de donde aspiran las bombas | [R2 §3.9]; [R1 B.8.4.7] |
| `paquete_compacto` | estación prefabricada en un solo cuerpo | sin fuente leída |
| `booster_en_linea` | bomba que eleva la presión de una línea sin pozo | sin fuente leída |

## 2. Cuándo se usa y cuándo no

- **Reserva:** el RAS dice que «el número mínimo de bombas es dos, cada una con una capacidad igual
  al caudal de diseño» y, con tres o más, una adicional de reserva por cada tres [R1 B.8.4.5,
  p. 351]; OPS/CEPIS, con una bomba, otra idéntica de reserva (200 %) y si no hasta 150 % [R2 §3.6,
  p. 12].
- **Cámara seca bajo la succión:** el RAS pide una válvula en la succión cuando la sala está por
  debajo del nivel de succión [R1 B.8.5.5.2, p. 359].
- **No es esta familia:** el bombeo de aguas residuales (`saneamiento.bombeo`); el tanque al que
  bombea (`agua.tanque`).
- **Cómo lo distingue el agente de ingesta:** «bombas sumergibles en el pozo», «cárcamo» →
  `camara_humeda`; «sala de bombas», «bombas horizontales», «pozo seco» → `camara_seca`; «estación
  compacta», «prefabricada» → `paquete_compacto`; «cisterna de succión» → `camara_succion`. Si no se
  puede decidir, **pregunta**.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Bombas | el RAS dice «hierro fundido, acero inoxidable, acero al carbón, acero fundido y hierro dúctil» | sumergible, centrífuga horizontal, vertical | [R1 B.8.4.4, pp. 350–351] |
| Tuberías de la estación | el RAS da hierro dúctil, PVC RDE 13,5, GRP y CCP | — | [R1 B.8.4.4] |
| Pozo de succión | cubierto | con vertedero de excesos, desagüe y rejilla a la entrada | [R2 §3.9.4]; [R1 B.8.4.7.5] |
| Válvulas de impulsión | OPS/CEPIS: «una válvula de retención y una de compuerta» a la salida de cada bomba, con uniones flexibles; RAS: válvula de corte o esférica con cheque | válvula de pie con succión negativa | [R2 §3.10.2, p. 38]; [R1 B.8.5.5.2, p. 359] |
| Reducción en la succión | excéntrica, con su parte superior horizontal | — | [R2 p. 36] |
| Múltiple | conexiones por Y, evitando tes | — | [R2 p. 36] |
| Escaleras | metálicas con barandilla | — | [R1 B.8.5.10.1] |
| Izaje | puentes grúa, rieles o poleas diferenciales (complejidad media alta y alta) | — | [R1 B.8.5.10.6] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Sumergencia de la succión | el RAS dice más de 2 veces su diámetro y nunca menos de 0,50 m; OPS/CEPIS, más de 1,5 D sobre el rodete en bombas axiales verticales, más de 2 D en centrífugas y no menos de 0,50 m en bombas pequeñas | [R1 B.8.4.7.2, p. 352]; [R2 §3.9.3, p. 30] |
| Distancia de la boca de succión al fondo y a las paredes | el RAS dice entre 0,5 y 1,5 veces el diámetro, nunca menos de 0,25 m; OPS/CEPIS, 0,5 D a 0,75 D al fondo, ≥ 1,5 D a las paredes, 1,1–1,2 D a la pared de atrás y cortinas a más de 3 D | [R1 B.8.4.7.3, p. 353]; [R2 p. 30] |
| Área del pozo | OPS/CEPIS: al menos 12,5 veces el área de la boca de succión | [R2 p. 30] |
| Velocidad de entrada al pozo | el RAS dice ≤ 0,7 m/s (recomendada 0,5); OPS/CEPIS, < 0,90 m/s y aproximación ≤ 0,6 m/s | [R1 B.8.4.7.4]; [R2 §3.9.1, p. 30] |
| Espacio alrededor de cada bomba | OPS/CEPIS: «mayor a 1,50 m pero no menor a 1,0 m»; accesos a 1,0 m sobre el nivel máximo del pozo | [R2 §3.10, p. 33] |
| Colador | área libre de 2 a 4 veces la sección del tubo | [R2 p. 36] |
| Ventilación de la sala bajo el terreno | el RAS dice 6 renovaciones por hora continuas o 30 intermitentes | [R1 B.8.5.10.4, p. 366] |

**El diseñador lo declara; la app no lo usa:** caudal de bombeo (Qb = Qmd·24/N, con 8 h de bombeo y
máximo 12 h), altura dinámica, NPSH, potencia (Pb = Qb·Hb/(76 η)), diámetros de succión e impulsión
(Bresse; succión al menos 50 mm mayor que la impulsión), velocidades (tabla B.8.2), tiempo de
retención del pozo (3 a 5 min) [R1 B.8.4.8, B.8.5.3]; [R2 §3, tablas 4–7]. La app no los calcula.

## 5. Cómo se construye

- Bombas horizontales «en zig-zag o en diagonal»; drenaje con bombas si el piso de la sala está bajo
  el nivel del pozo [R2 §3.10, p. 33].
- Válvulas de más de 300 mm con actuador; fuerza manual menor de 200 N [R1 B.8.5.5.2, p. 359].
- Sumideros de drenaje del piso [R1 B.8.5.10.7].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Pozo: diámetro, profundidad | `diametro_interior`, `profundidad` | sí, cuando haya receta | — |
| Sala: largo, ancho, altura | `largo`, `ancho`, `altura` | ídem | — |
| Bombas y su tipo | `numero_bombas`, `tipo_bomba` | ídem | — |
| Succión e impulsión | `diametro_succion`, `diametro_impulsion` | ídem | — |
| Niveles | `cota_fondo`, `cota_tapa`, `cota_nivel_min`, `nivel_arranque`, `nivel_parada` | ídem | — |
| Caudal, altura, potencia | `caudal_bombeo`, `altura_manometrica`, `potencia_unitaria` | no | `—`; la app no los calcula |

## 7. Medidas de la receta: clase y origen

No hay receta de estación de bombeo, y la cadena demo no tiene ningún objeto `agua.bombeo` ni
`saneamiento.bombeo`: ninguna pieza existente se queda sin dibujar (F20-08). Se propone como ticket
(P1, P2).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Sin receta de cámara húmeda, cámara seca ni pozo de succión | [R1 B.8.4.7]; [R2 §3.9–3.10] | receta con pozo, sala, bombas genéricas en ámbar (forma de catálogo hasta tener ficha de fabricante), succión con su sumergencia como dato del diseño y válvulas de retención y compuerta por bomba |
| P2 | Sin receta de estación compacta | — | forma de catálogo del fabricante (D22) |
| P3 | Faltan OS.040, CPE INEN 5, MAPAS y guías de fabricantes de bombas | — | leerlas antes de aprobar |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS, Título B «Sistemas de acueducto» | MinVivienda, Colombia | 2.ª ed., 2010; **edición anterior, reemplazada por la Res. 0330/2017 (no leída)** | B.8 (pp. 350–366) | https://www.minvivienda.gov.co/sites/default/files/documentos/titulob-030714.pdf |
| R2 | OPS/CEPIS/05.161 «Guías para el diseño de estaciones de bombeo de agua potable» | OPS/CEPIS (UNATSABAR), Lima | 2005; copia alojada por SSWM | §3.6–§3.10 (pp. 8–38) | https://sswm.info/sites/default/files/reference_attachments/OPS%202005b%20Guia%20dise%C3%B1o%20de%20bombeo.pdf |

**Fuentes pendientes:** RNE OS.040 (Perú; construccion.org da 404, gob.pe pide captcha, la copia de
Scribd no tiene texto); CPE INEN 5 Parte 9-1 (Ecuador); MAPAS de estaciones de bombeo (México);
guías de instalación de Grundfos, KSB, Pedrollo y Barnes; fichas de estaciones prefabricadas.
