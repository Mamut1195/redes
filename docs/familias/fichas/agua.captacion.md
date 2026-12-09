# Captación (`agua.captacion` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.captacion` | `manantial_ladera`, `manantial_fondo` | **sin receta** (ticket P1) | aprobada por el usuario el 09/12, tras el consejo del 01/12 (F20-05) |
| `agua.captacion` | `galeria_filtrante` | sin receta | ídem |
| `agua.captacion` | `pozo_somero`, `pozo_profundo` | sin receta | ídem |
| `agua.captacion` | `toma_directa`, `toma_flotante` | sin receta | ídem |
| `agua.captacion` | `pozo_radial` | sin receta | sin fuente leída en esta ronda |

> Orientación, no verificación (D20, D4). La app no calcula orificios, pantallas, drenes ni pozos: lo
> declara el diseñador. Los rangos son lo que se construye según las fuentes; nunca son valores por
> defecto ni reglas. Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026; referencias [R#] en §9.
>
> **Fuentes:** regionales de Perú (guías OPS/CEPIS de Lima, leídas en su texto; RM 192-2018 **[R2*]
> leída por resumen automático de la copia en SlideShare, no literal**: comprobar antes de aprobar).
> **Faltan** Ecuador (CPE INEN 5 Parte 9-2), Colombia, México y **cualquier fabricante** (tapas
> sanitarias, canastillas, tubería ranurada). **Ninguna fuente leída da** el f'c, el tamaño interior,
> el espesor de muros ni el tamaño de tapa de la cámara de un manantial.

## 1. Qué es

| Subtipo | Qué es, según la fuente | Fuente |
|---|---|---|
| `manantial_ladera` | agua subterránea que aflora en horizontal por gravedad, concentrada o difusa; se capta con protección del afloramiento (losa que lo sella), cámara húmeda (canastilla y cono de rebose) y cámara seca (válvula de control) | [R1 pp. 4, 6, 10, 20] |
| `manantial_fondo` | agua que aflora en ascenso por la presión de un acuífero confinado; cámara sin fondo sobre el afloramiento, con cámara húmeda y cámara seca | [R1 p. 4; §4.2, pp. 22–23] |
| `galeria_filtrante` | dren perforado en zanja con forro filtrante y sello impermeable, con cámaras de inspección | [R3 §5, pp. 11–16] |
| `pozo_somero` / `pozo_profundo` | la RM 192 los separaría en 30 m de profundidad: cifra **sin verificar** (leída por resumen automático; el 01/12 no se pudo abrir el anexo oficial) | [R2* §2.8, pp. 71–72] |
| `toma_directa` | toma en el río, sin barraje con canal (la RM 192 la trata dentro del barraje fijo) | [R2* §2.1–2.2] |
| `toma_flotante` | la RM 192 la llama «balsa flotante»: plataforma que sostiene la bomba sobre el lago o el río | [R2* §2.3, pp. 53–55] |
| `pozo_radial` | sin fuente leída; el «caisson» de la RM 192 es otra cosa y no se asimila | — |

## 2. Cuándo se usa y cuándo no

- **Manantial:** de ladera si aflora en horizontal, de fondo si brota hacia arriba [R1 p. 4].
- **Galería filtrante:** caudales importantes cerca de ríos o lagos, o cuando no conviene bajar el
  acuífero [R2* p. 67]; a 15 m como mínimo de la zona de recarga, perpendicular al flujo subterráneo
  [R3 §5.1, p. 11].
- **Pozos:** a 20 m como mínimo de un sistema de percolación y a cota superior [R2*]; la ubicación
  tiene en cuenta letrinas, basurales y aguas residuales [R4 pp. 33–35].
- **Río con barraje o rejilla:** es `agua.bocatoma` ([agua.bocatoma](agua.bocatoma.md)).
- **Cómo lo distingue el agente de ingesta:** «manantial», «ojo de agua» y la dirección del afloramiento;
  «galería» o «dren»; «pozo» con su profundidad. Si no se sabe si el manantial es de ladera o de fondo,
  pregunta.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Cámara húmeda y cámara seca (manantial) | concreto, sección rectangular (ladera) o cuadrada (fondo), «especificaciones de estructuras de concreto para almacenar líquidos» | — | [R1 pp. 20–23] |
| Muro entre cámaras | 0,60 m de alto y 0,15 m de espesor | — | [R1 §4.1, p. 21; §4.2, p. 22] |
| Aleros, sellado | aleros como barrera impermeable; sellado de concreto 1:4:8 de 5 cm como mínimo | — | [R1 p. 4; §4.1, p. 21] |
| Filtro (ladera) | 2 capas: piedra de 2" como mínimo hasta 5 cm sobre el orificio superior; grava de ¾" a 1" | — | [R1 §4.1, p. 21] |
| Tapa de inspección | «preferentemente tapa metálica sanitaria»; tamaño no dado | — | [R1 p. 20] |
| Canastilla | diámetro 2 veces el de la conducción; longitud de 3 a 6 veces; ranuras con el doble del área del tubo | — | [R1 p. 14] |
| Dren de galería | diámetro mínimo 150 mm, perforado o ranurado; PVC, asbesto-cemento, cerámica vitrificada, fierro fundido, acero o concreto | — | [R3 §5.3, pp. 12–13] |
| Forro filtrante | tres capas de grava: exterior 5 cm, media 5 cm, interior 10 cm (OPS); 0,10, 0,10 y 0,20 m (RM 192). La ficha no elige | geotextil | [R3 §5.4, p. 13]; [R2* tabla 03.16] |
| Sello de la galería | arcilla de 0,30 m como mínimo sobre geomembrana, ancho ≥ 2 veces la zanja | — | [R3 §5.5, p. 14] |
| Pozo excavado | anillos de concreto, diámetro ≥ 1,00 m | — | [R2*] |
| Pozo perforado manual | entubado de PVC | — | [R4 pp. 33–35] |
| Balsa flotante | flotadores de madera o barriles, lastre, templadores de cable de acero ≥ 3/8" | — | [R2* §2.3] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Altura de la cámara húmeda (ladera) | Ht = A + B + H + D + E: A ≥ 10 cm, D ≥ 5 cm, E (borde libre) ≥ 30 cm; B y H del diseño | canastilla, caudal | [R1 pp. 13–14] |
| Altura (fondo) | A ≈ 10 cm (filtro), H ≥ 5 cm (OPS) o 0,30 m (RM 192), E ≥ 0,30 m. La ficha no elige | — | [R1 §3.3, pp. 18–19]; [R2* p. 66] |
| Fondo entre afloramiento y cámara | pendiente mínima de 2 % | — | [R1 §4.1, p. 20] |
| Rebose y limpia | pendiente de 1 a 1,5 % | — | [R1 p. 14] |
| Excavación de cimientos | 0,80 m como mínimo | — | [R1 §4.1, p. 22] |
| Zanja de galería por diámetro de dren | 150–200 mm → 500 mm; 300 → 600; 400 → 800; 500 → 900; 700 → 1300; 800 → 1400 | DN | [R3 §5.2, p. 12] |
| Cámara de inspección de galería | 1,20 m de lado o diámetro; abertura de 0,60 m con tapa sanitaria; fondo 0,60 m bajo el dren; fuste 0,50 m sobre el terreno; escalines de fierro galvanizado si pasa de 1,50 m; separación ≤ 100–150 m | DN | [R3 §5.6, pp. 14–15] |
| Pozo | paredes impermeables hasta 3 m; sello y tapa 0,50 m sobre el piso o la inundación; excavado al menos 2 m bajo el freático de estiaje | — | [R2*] |
| Pozo perforado manual | penetrar 5 m en el acuífero como mínimo | — | [R4 pp. 33–35] |

**El diseñador lo declara; la app no lo usa:** distancia afloramiento–cámara, ancho de pantalla,
número y diámetro de orificios, velocidad de entrada (≤ 0,6 m/s), diámetro de rebose y limpia [R1 pp.
11–16]; velocidad por las aberturas del dren y carga [R3 §5.3]; aforo y pruebas de bombeo [R2*].

## 5. Cómo se construye

- Manantial: excavación sin explosivos hasta descubrir el afloramiento; muros en ala como pantalla;
  fondo impermeable; filtro en dos capas; sellado; cámaras; **prueba hidráulica de 24 h** con la cámara
  llena [R1 §4.1, pp. 20–22].
- Galería: zanja con entibado en suelo inestable, dren, forro, sello y relleno desde 0,30 m bajo el
  terreno; una válvula por tramo al final del dren [R3 §5.2–5.7].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Medidas de la cámara (manantial de ladera) | `largo`, `ancho`, `altura` | sí (receta futura) | sin receta hoy |
| Diámetro y profundidad (fondo, pozos) | `diametro`, `profundidad`, `diametro_entubado` | sí | ídem |
| Galería | `longitud_galeria`, `diametro_galeria` | sí | ídem |
| Toma directa | `cota_umbral`, `ancho_ventana`, `altura_ventana`, `ancho_reja`, `abertura_reja` | sí | ídem |
| Toma flotante | `diametro_succion`, `longitud_flexible`, `volumen_flotador` | sí | ídem |
| Espesor de muros y material | **no existen** en `agua.captacion` | — | ticket P2 |

## 7. Medidas de la receta: clase y origen

No hay receta de captación. Las captaciones se ven con la pieza de respaldo del registro.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | No hay receta del manantial (primera de las recetas que faltan, consejo del 01/12, Q4) | [R1 pp. 10–23] | receta `build_spring_box`: cámara húmeda y seca con muro de 0,15 m, aleros, losa de sellado y canastilla, con sus medidas como dato del diseño |
| P2 | El registro no tiene espesor de muro ni material en `agua.captacion` | — | atributos `espesor_muro` y `material` |
| P3 | Receta de la galería filtrante | [R3 §5] | dren, forro y cámaras de inspección |
| P4 | Las cifras de la RM 192 se leyeron por resumen automático | [R2*] | comprobarlas en el PDF oficial |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Guía para el diseño y construcción de captación de manantiales (OPS/CEPIS/04.107), R. Agüero | OPS/CEPIS-UNATSABAR, Lima | 2004 | glosario p. 4; §3.1–3.3, pp. 10–19; cap. IV, pp. 20–23 | https://sswm.info/sites/default/files/reference_attachments/AGUERO%202004.%20Gu%C3%ADa%20dise%C3%B1o%20y%20construcci%C3%B3n%20de%20captaci%C3%B3n%20de%20manantiales.pdf |
| R2* | Norma Técnica de Diseño: Opciones Tecnológicas para Sistemas de Saneamiento en el Ámbito Rural (RM 192-2018-VIVIENDA) | MVCS, Perú | 2018 (copia no oficial en SlideShare) | cap. III §2.1–2.8, pp. 36–74, **leídas por resumen automático, no literal** | https://www.slideshare.net/slideshow/rm-1922018vivienda-final/102535227 |
| R3 | Guía de diseño para galerías filtrantes para pequeñas localidades (OPS/CEPIS/03.78) | OPS/CEPIS-UNATSABAR, Lima | 2003 | §5.1–5.7, pp. 11–16 | https://sswm.info/sites/default/files/reference_attachments/OPS%202003.%20Galeria%20filtrante.pdf |
| R4 | Manual de perforación manual de pozos y equipamiento con bombas manuales (OPS/CEPIS/04.120) | OPS/CEPIS, Lima | 2004 | pp. 33–35 | https://sswm.info/sites/default/files/reference_attachments/BELLIDO%202004.%20Manual%20de%20perforaci%C3%B3n%20manual%20de%20pozos.pdf |

**Fuentes pendientes:**

- **Texto oficial de la RM 192-2018**; **CPE INEN 5 Parte 9-2** (Ecuador): sin copia abierta.
- «Especificaciones técnicas para el diseño de captaciones de ladera» (CEPIS 2003, citada por R1) y el
  manual de galerías OPS/CEPIS/02.61: no abiertos.
- **Pozo radial (tipo Ranney)**: sin fuente.
