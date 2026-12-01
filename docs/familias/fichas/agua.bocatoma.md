# Bocatoma (`agua.bocatoma` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.bocatoma` | `barraje_fijo` (azud con ventana de captación lateral) | `tools/blender/build_intake_weir.receta.json` | pendiente de verificar RM 192 (F20-05) |
| `agua.bocatoma` | `bocatoma_lateral` | sin receta | ídem |
| `agua.bocatoma` | `toma_tirolesa` (toma de rejilla, de fondo) | sin receta (ticket P4) | pendiente de verificar RM 192 |
| `agua.bocatoma` | `toma_sumergida` | sin receta | ídem |
| `agua.bocatoma` | `barraje_movil`, `bocatoma_frontal` | sin receta | sin fuente de diseño leída en esta ronda (solo operación del barraje móvil) |

> Orientación, no verificación (D20, D4). La app no calcula el barraje, el colchón ni la ventana: el
> perfil Creager, la longitud y el espesor del colchón y la carga sobre la ventana los declara el
> diseñador. Los rangos son lo que se construye según las fuentes; nunca son valores por defecto ni
> reglas. Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Colombia (RAS Título B) y Perú (RM 192-2018, guía OPS/CEPIS de
> operación). **Las cifras de la RM 192 marcadas [R2*] se leyeron a través del resumen automático de
> la copia en SlideShare, no del texto literal**: hay que comprobarlas en el PDF oficial antes de
> aprobar. **Consejo del 01/12:** el 01/12 se buscó el PDF oficial (gob.pe, FAOLEX) y solo se encontró
> la resolución de dos páginas, sin el anexo; las cifras [R2*] quedan **sin verificar** y ninguna entra
> en la receta. Dos parecen mal leídas: «muros ≥ 1,0 m de largo y ≥ 0,30 m de alto» parece el tamaño de
> la piedra del enrocado, y «rejilla fina de 3–5 mm a 70–80°» parece la malla de un tamiz. **Faltan** Ecuador (CPE INEN 5), México (MAPAS), el manual de obras hidráulicas de la ANA
> (Perú) y **cualquier fabricante** de rejillas o compuertas. **Ninguna fuente leída da** el umbral de
> la ventana sobre el lecho en una bocatoma con barraje, el talud aguas abajo, el dentellón, el borde
> libre de los muros ni el desfase de la ventana.

## 1. Qué es

Obra que toma agua de un río. El RAS distingue toma lateral, sumergida, flotante, móvil, mixta, de
rejilla y presa de derivación [R1 §4.3.1, pp. 62–63].

| Subtipo | Qué es, según la fuente | Fuente |
|---|---|---|
| `barraje_fijo` | la RM 192 lo describe como una presa sólida que eleva el tirante frente a las compuertas de captación; el exceso vierte sobre la presa sin regulación. El RAS llama «presa de derivación» a la que eleva el nivel para dar una altura adecuada y constante sobre la bocatoma | [R2* §2.1, pp. 36–43]; [R1 §4.3.1.7, p. 63] |
| `bocatoma_lateral` | el RAS dice: un muro normal o inclinado respecto a la corriente que asegura un nivel mínimo en la rejilla, y un muro lateral que protege la entrada al conducto de aducción y aloja los controles | [R1 §4.5.1, p. 72] |
| `toma_tirolesa` | el RAS la llama «captación de rejilla»: un pequeño muro transversal con rejilla superior, canal de captación, conducción, compuerta de regulación y cámara desarenadora | [R1 §4.5.4, pp. 74–76] |
| `toma_sumergida` | el RAS dice: uno o más conductos enterrados en el lecho, transversales a la corriente, que terminan en un tubo filtro o cámara sumergida | [R1 §4.5.2, pp. 72–73] |
| `barraje_movil` | la guía OPS de operación habla de la «compuerta de represamiento», que se abre del todo solo en avenidas o para desarenar el lecho | [R3 §1, p. 4] |
| `bocatoma_frontal` | sin fuente leída | — |

## 2. Cuándo se usa y cuándo no

- **`bocatoma_lateral`:** el RAS dice que es aconsejable en ríos caudalosos de gran pendiente y poca
  variación de nivel, «a una altura conveniente sobre el fondo» [R1 §4.3.1.1, p. 62].
- **`barraje_fijo`:** la RM 192, con régimen uniforme y captación menor que la descarga media [R2*
  §2.1, p. 36]; el RAS, en cursos angostos con estiajes prolongados, y con camino para peces si la
  presa es artificial [R1 §4.3.1.7, p. 63].
- **`toma_tirolesa`:** el RAS, en ríos de montaña con buena cimentación o roca y pequeños cursos con
  variaciones de caudal [R1 §4.3.1.6, p. 63].
- **`toma_sumergida`:** el RAS, en cursos de márgenes muy extendidas y navegables [R1 §4.3.1.2, p. 62].
- **Toma directa sin barraje:** es `agua.captacion` · `toma_directa` ([agua.captacion](agua.captacion.md)).
- **Cómo lo distingue el agente de ingesta:** «barraje», «azud», «presa de derivación» → `barraje_fijo`
  (o `barraje_movil` si tiene compuertas que lo forman); «rejilla de fondo», «tirolesa», «caucasiana» →
  `toma_tirolesa`; «toma lateral» sin barraje → `bocatoma_lateral`. Si no se sabe, pregunta.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Azud o barraje con colchón disipador (`azud`) | concreto; la RM 192 limita la velocidad por resistencia del concreto (140 kg/cm² → 2,0 m/s … 315 → 5,0 m/s) y la mampostería a 3–5 m/s | perfil Creager; bloques amortiguadores | [R2* pp. 38–42] |
| Muros de encauzamiento (`muros`) | enrocado con concreto ciclópeo; las cifras «≥ 1,0 m de largo, ≥ 0,30 m de alto» quedan **sin verificar** (parecen el tamaño de la piedra del enrocado, no del muro) | — | [R2* p. 37] |
| Ventana y caja de toma (`toma`) | concreto | boca de toma sumergida con compuerta | [R2* pp. 37, 42–43] |
| Rejas de la ventana | al menos 2 rejas separadas ≥ 0,8 m con canal de limpieza entre ellas; gruesa de 7,5–15 cm o mediana de 2–4 cm (Perú, **sin verificar**); la «fina de 3–5 mm inclinada 70–80°» queda **sin verificar** (parece la malla de un tamiz, no una reja); barrotes a 20–25 mm (Colombia, toma lateral) | — | [R2* p. 37]; [R1 §4.5.1, p. 72] |
| Rejilla de la tirolesa | hierro fundido, perfiles o barras paralelas a la corriente, secciones removibles, sin mallas | — | [R1 §4.5.4, pp. 74–76] |
| Compuertas | fierro galvanizado (RM 192) | — | [R2* p. 49] |
| Canal de limpia o desarenador | concreto; área = 1/10 del área obstruida por el aliviadero (RM 192) | — | [R2* p. 40] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Ubicación de la toma lateral | bajo el nivel de aguas mínimas y sobre el probable nivel de sedimentación del fondo | — | [R1 §4.5.1, p. 72] |
| Umbral de la toma directa | más de 0,3 m sobre el lecho (toma directa, no con barraje) | — | [R1 §4.5.6, pp. 76–77] |
| Separación de barrotes de la rejilla | ríos con gravas gruesas 75–150 mm; gravas finas 20–40 mm; tirolesa 20–50 mm | sedimento | [R1 §4.4.5, p. 70; §4.5.4, p. 75] |
| Inclinación de la rejilla | ríos de montaña 10–20 % hacia aguas abajo; otras captaciones 70°–80° sobre la horizontal | tipo | [R1 §4.4.5, p. 70] |
| Enrocado de la tirolesa | ancho ≥ 3 m y profundidad media de 0,6 m, aguas arriba y abajo | — | [R1 §4.5.4, p. 76] |
| Toma sumergida | conductos bajo la socavación de la creciente de 20 años; base de concreto ≥ 0,2 m donde haya socavación | — | [R1 §4.5.2, p. 73] |
| Torre de toma (presa derivadora) | toma más baja ≥ 1,5 m sobre el fondo; maniobra sobre la creciente de 20 años | — | [R1 §4.5.5, p. 76] |
| Desarenado del barraje móvil | abrir la compuerta 30 a 60 minutos cuando el sedimento se acerca a la ventana | — | [R3 §1, p. 4] |

**El diseñador lo declara; la app no lo usa:** cresta Creager (μ = 0,75), longitud y espesor del
colchón (Merriam), carga sobre la ventana (C = 0,6, hv 0,10–0,30 m), velocidad de paso por las rejas
(≤ 0,10 m/s RM 192, < 0,15 m/s RAS tirolesa), caudal de la tirolesa H = (Q/2,2·L)^(2/3) [R2* pp.
38–48]; [R1 p. 75].

## 5. Cómo se construye

- Ninguna fuente leída describe la secuencia de obra. El RAS pide que los mecanismos de maniobra queden
  sobre la creciente de 20 años [R1 §4.5.5, p. 76]; la guía OPS de operación, limpieza permanente de
  rejas y rejillas [R3 §1, p. 4].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Largo del barraje | `largo_barraje` | sí (`barraje_fijo`) | no se hornea |
| Cotas de cresta, umbral y fondo | `cota_cresta`, `cota_umbral`, `cota_fondo` | sí | ídem |
| Ventana | `ancho_ventana`, `altura_ventana` | sí | ídem |
| Espesor de muros, material | `espesor_muro`, `material` | sí | ídem |
| Ancho de cresta, colchón, coronación de muros | **no existen** | no | forma sin fuente (ticket P1) |
| Canal de limpia | `ancho_canal_limpia`, `longitud_canal_limpia` | no | no se dibuja (ticket P2) |
| Reja | `longitud_reja`, `ancho_reja`, `abertura_reja`, `inclinacion_reja` | no | no se dibuja (ticket P3) |

## 7. Medidas de la receta: clase y origen

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `weir_length_m` | `largo_barraje` | dato del diseño | — | — | — |
| `crest_rise_m`, `sill_rise_m`, `bed_rise_m` | `cota_cresta`, `cota_umbral`, `cota_fondo` menos solera | dato del diseño | — | — | — |
| `window_width_m`, `window_height_m` | `ancho_ventana`, `altura_ventana` | dato del diseño | — | — | — |
| `wall_thickness_m`, `body_material` | `espesor_muro`, `material` | dato del diseño | — | — | — |
| `connections` | conexiones | dato del diseño | — | — | — |
| `crest_width_m` | forma | adaptable al sitio | 0,6 m, **sin fuente** (ámbar) | sin fuente: la cresta Creager la calcula el diseñador | [R2* pp. 38–40] |
| `downstream_slope_h_per_v` | forma | adaptable al sitio | 0,75 H:1 V, **sin fuente** (ámbar) | sin fuente | — |
| `foundation_depth_m` | forma | adaptable al sitio | 0,6 m bajo el cauce, **sin fuente** (ámbar) | sin fuente (dentellón) | — |
| `apron_length_m`, `apron_thickness_m` | forma | adaptable al sitio | 3,0 × 0,4 m, **sin fuente** (ámbar) | sin fuente: los calcula el diseñador (Merriam) | [R2* pp. 40–41] |
| `wall_freeboard_m` | forma | adaptable al sitio | 0,8 m sobre la cresta, **sin fuente** (ámbar) | sin fuente | — |
| `wall_upstream_m` | forma | adaptable al sitio | 1,5 m aguas arriba de la ventana, **sin fuente** (ámbar) | sin fuente | — |
| `window_offset_m` | forma | adaptable al sitio | 1,0 m del paramento, **sin fuente** (ámbar) | sin fuente | — |
| `intake_box_length_m` | forma | adaptable al sitio | 1,5 m, **sin fuente** (ámbar) | sin fuente | — |
| `origins` | orígenes (F20-05) | (rótulo) | formas sin fuente | — | D20 |

**Despiece** (D24): `azud`, `muros` y `toma` en m³.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Cresta, colchón y coronación de muros los calcula el diseñador; hoy son formas | [R2* pp. 38–42] | atributos opcionales `ancho_cresta`, `longitud_colchon`, `espesor_colchon`, `cota_coronacion_muros` (ya propuestos en F17-06) |
| P2 | Falta el canal de limpia o desarenador junto a la ventana | [R2* p. 40]; [R3 §1, p. 4] | dibujarlo con `ancho_canal_limpia` y `longitud_canal_limpia` |
| P3 | Faltan las rejas de la ventana | [R2* p. 37]; [R1 §4.5.1, p. 72] | componente `reja` con `abertura_reja` e `inclinacion_reja`, material dato del producto |
| P4 | `toma_tirolesa` sin receta | [R1 §4.5.4, pp. 74–76] | receta: muro transversal, rejilla, canal de captación y cámara, con los atributos de reja |
| P5 | La RM 192 se leyó por resumen automático | [R2*] | comprobar sus cifras en el PDF oficial antes de aprobar; el 01/12 no se pudo abrir el anexo: la ficha sigue «pendiente de verificar RM 192» y ninguna cifra [R2*] entra en la receta |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | RAS Título B, Sistemas de acueducto (2.ª ed.) | MinVivienda, Colombia | 2010 (archivo de 2014) | §4.3.1, §4.4.5, §4.5.1–4.5.6, pp. 62–77 | https://www.minvivienda.gov.co/sites/default/files/documentos/titulob-030714.pdf |
| R2* | Norma Técnica de Diseño: Opciones Tecnológicas para Sistemas de Saneamiento en el Ámbito Rural (RM 192-2018-VIVIENDA) | MVCS, Perú | 2018 (copia no oficial en SlideShare) | cap. III §2.1–2.2, pp. 36–52, **leídas por resumen automático, no literal** | https://www.slideshare.net/slideshow/rm-1922018vivienda-final/102535227 |
| R3 | Operación y mantenimiento de obras de captación por gravedad de agua superficial (OPS/CEPIS/04.116) | OPS/CEPIS-UNATSABAR, Lima | 2004 | §1, p. 4 | https://sswm.info/sites/default/files/reference_attachments/MORENO%202004.%20Operaci%C3%B3n%20y%20mantenimiento%20de%20obras%20de%20captaci%C3%B3n%20por%20gravedad%20de%20agua.pdf |

**Fuentes pendientes:**

- **Texto oficial de la RM 192-2018** (el anexo con la norma): FAOLEX solo trae la resolución.
- **Manual de criterios de diseño de obras hidráulicas de la ANA** (Perú, 2010): no hallado en línea.
- **A. Rocha, «La bocatoma»** (UNI): el servidor rechazó la conexión.
- **Guía OPS/CEPIS de diseño de captaciones de agua superficial**, **MAPAS «Obras de toma»**, **CPE
  INEN 5 Parte 9-1/9-2**, **Normas Técnicas Complementarias de obras hidráulicas de la CDMX**: no
  halladas o no abiertas.
- El umbral de 0,60 m sobre el lecho que circula en prácticas académicas: no se abrió ninguna fuente
  que lo diga; no se cita.
