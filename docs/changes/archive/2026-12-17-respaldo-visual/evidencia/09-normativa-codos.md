# Ticket 09 · normativa de codos y deflexión en juntas

Fecha: 18/12/2026. Investigación de solo lectura (sin compilar ni tocar código), pedida por Jonnathan
sobre ADV-09-01 y ADV-09-04 (`09-adversario.md`) y las dudas 2–4 de `09-despues.md`. Orientación, no
verificación (D20, D40): nada de esto entra en la app como regla; dice qué publican las normas y los
fabricantes para que Jonnathan decida cómo dibujar.

Fuentes leídas en esta sesión (URL consultadas el 18/12/2026; libros de `Vaults\Biblioteca\texto\`):

| Ref. | Documento | Edición | Qué se leyó |
|---|---|---|---|
| [B169] | ASME B16.9, extracto de tablas publicado por un distribuidor (SSM Alloys), <https://ssmalloys.com/wp-content/uploads/2024/09/asme-b16.9-dimensions.pdf> | B16.9-2018 (pie de página «ASME B16.9-2018») | Tabla 6.1-1 (codos de radio largo) y 6.1-6 (codos de radio 3D). La tabla 6.1-4 (radio corto) **no** está en el extracto |
| [AM-C110] | American Cast Iron Pipe Co., «Flanged Fittings · Bends», <https://american-usa.com/products/ductile-iron-pipe-and-fittings/fittings/flanged-fittings/bends> | página web | Codos bridados de hierro dúctil 90° (corto y largo), 45°, 22½°, 11¼°: centro a cara y radio R |
| [AM-MJ] | American, «Mechanical Joint Pipe · Deflection and Offset», <https://american-usa.com/products/ductile-iron-pipe-and-fittings/unrestrained-joint-pipe/mechanical-joint-pipe/deflection-and-offset> | página web | Deflexión máxima de la junta mecánica por DN |
| [DIPRA] | R. W. Bonds, «Ductile Iron Pipe Joints and Their Uses», DIPRA, <https://pe.mcwane.com/upl/downloads/dipra/dip-joints-14ceb78e.pdf> | revisado 7-07 (© 2007) | Tabla 1 (enchufe automático) y Tabla 2 (junta mecánica), p. 3 |
| [SG] | Saint-Gobain PAM, «Instalación y particularidades de las tuberías de fundición dúctil» (presentación alojada por el MAPA de España), <https://www.mapa.gob.es/images/gl/fundicion_tcm37-446546.pdf> | sin fecha | Junta STANDARD p. 11; junta EXPRESS p. 19 |
| [FUC] | Fucoli-Somepal, ficha 10.1001 «Double flanged 45º bend», <https://www.fucoli-somepal.pt/ArquivoFicheiros/Anexos/Noticias/e9b36752-6093-431d-b4d2-f26537945f95-10.1001-Ed8-2_EN.pdf> | Ed. 8 Rev. 2, 02-2024 | Codo 45° de dos bridas «designed according to EN 545»: columna L, p. 2 |
| [PGD] | Pavco Wavin Perú, «Ficha técnica Grandes Diámetros», <https://mediahub.wavin.com/m/b81b05984b218cd1/original/Ficha_Tecnica_Grandes_Diametros_Pavco_Wavin-pdf.pdf> | 3.ª edición, mayo 2023 | «Características dimensionales de las curvas», p. 3 (NTP ISO 1452-2 presión, NTP ISO 4435 alcantarillado) |
| [DURA] | Dura-Line, Info Brief 19-4.1 «Recommended Minimum Bend Radius», <https://www.duraline.com/globalassets/general/product/ngd/infobrief/ib-19-4.1-minimum-bend-radius.pdf> | 1/21/19 (pie DL_PP_IB 19-4.1_12.2019) | Factor de radio por DR, que remite a PPI *Handbook of PE Pipe*, 2.ª ed., cap. 7, pp. 291–292 |
| [MAYS] | Mays, *Hydraulic Design Handbook* (McGraw-Hill, 2004), cap. 11 | 2004 | §11.4.1.3 y §11.4.1.5 (p. 475–476 del PDF), §11.4.2.3 y §11.4.2.5 (p. 481), §11.4.3.5 y Tabla 11.15 (pp. 484–485), §11.4.5.5 (p. 492) |
| [WALSKI] | Walski, *Computer Applications in Hydraulic Engineering*, cap. 6, Tabla 6-1 | EPUB sin paginar | Coeficiente K del codo liso según radio/D = 1, 2, 4 |
| fichas | `docs/familias/fichas/comun.accesorio.md` y `tuberia.juntas.md` (fuentes leídas el 01/12/2026) | — | Lo que el repo ya tenía: PVC C-900, Novafort, Plastigama E/C, Pavco PVC-U, Sertubi, PRFV, hormigón |
| skill | `skills/redes-catalogo/references/ejemplo-pvc.md`, `ejemplo-pead.md`, `contrato.md` | — | Plastigama E/C (Ecuador) y PEAD Pavco (Perú, NTP ISO 4427-2) |

No se pudieron leer (403 o 404 al pedirlas): fichas de codos de `pamline.com` (Saint-Gobain PAM,
EN 545 / ISO 2531), el catálogo ISO/EN de McWane, el cap. 7 del PPI en `plasticpipe.org` y el catálogo
de Plásticos Rival (Ecuador). Ninguna norma (ASME, AWWA, ISO, EN, INEN) se leyó en su texto oficial:
todas las cifras salen de extractos o de fichas de fabricantes que dicen cumplirlas.

## 1. Codos por material y norma: qué medida se publica

### 1.1 Acero soldado a tope (ASME B16.9)

- **Radio largo (LR):** tabla 6.1-1 [B169]. El 90° se acota por **centro a extremo A** y el 45° por
  **centro a extremo B**. Ejemplos: NPS 4 (DE 114,3 mm) A = 152 mm, B = 64 mm; NPS 6 (DE 168,3 mm)
  A = 229 mm, B = 95 mm; NPS 12 (DE 323,8 mm) A = 457 mm, B = 190 mm; NPS 24 (DE 610 mm) A = 914 mm,
  B = 381 mm. Desde NPS 1, A = 1,5 × NPS en pulgadas (NPS 4 → 6,00 in); por debajo, A se queda en
  38 mm (NPS ½ y ¾).
- **Relación entre las dos cotas:** B = A × tan(22,5°) dentro del redondeo (152 × 0,414 = 63 mm, tabla
  64 mm; 457 × 0,414 = 189 mm, tabla 190 mm). Es decir, el codo B16.9 es un arco puro sin tramo recto:
  el centro a extremo es la **tangente** del arco y el radio de eje es A del 90°. Cálculo propio sobre
  la tabla, no texto de la norma.
- **Radio 3D:** tabla 6.1-6 [B169], NPS 4 A = 305 mm (3 × NPS), NPS 12 A = 914 mm. La norma trae
  codos cuyo brazo es exactamente 3 NPS.
- **Radio corto (SR, 1,0 D):** la norma tiene la tabla 6.1-4 y Mays la lista («90° elbows, short
  radius», Tabla 11.15, p. 484 [MAYS]), pero **sin verificar** su cota: no está en el extracto leído.
- **Codos a inglete** (AWWA C208): «The radius of a mitered elbow can range from 1 to 4 pipe
  diameters» [MAYS §11.4.3.5, p. 485]; de 2 a 4 piezas según el ángulo (Tabla 11.15, p. 484).

### 1.2 Hierro dúctil, norma AWWA (C110 bridado y junta mecánica; C153 compacto)

- AWWA C110 define configuraciones estándar; los accesorios se nombran por DN y **ángulo de
  deflexión** («a 250 mm 90° bend») [MAYS §11.4.1.5, p. 476]. Coincide con D45 (el ángulo es la
  desviación del flujo).
- American publica para sus codos bridados (la página dice que la mayoría de sus bridados son C110;
  el 90° de radio largo sigue ANSI B16.1 clase 125) **dos cotas: centro a cara (A o C) y radio R**
  [AM-C110]:

| DN (in) | 90° corto A / R | 90° largo B / R | 45° C / R | 22½° C / R | 11¼° C / R |
|---|---|---|---|---|---|
| 4 | 6,5 / 4,5 | 9 / 7 | 4 / 4,81 | 4 / 10,06 | 4 / 20,31 |
| 6 | 8 / 6 | 11,5 / 9,5 | 5 / 7,25 | 5 / 15,06 | 5 / 30,5 |
| 12 | 12 / 10 | 19 / 17 | 7,5 / 13,25 | 7,5 / 27,62 | 7,5 / 55,81 |
| 24 | 22 / 18,5 | 34 / 30,5 | 11 / 18,12 | 11 / 37,69 | 11 / 76,12 |

  (pulgadas). Dos rasgos que importan para el dibujo: (1) en 45°, 22½° y 11¼° el **centro a cara es
  el mismo** y el radio crece al bajar el ángulo; (2) R × tan(θ/2) da 2,0 in en DN 4 para los tres
  ángulos y para el 90° corto (6,5 − 4,5), es decir, el codo C110 es **arco + un tramo recto en cada
  extremo**. Cálculo propio sobre la tabla. El radio solo no define la pieza; centro a cara + radio sí.
- En radios relativos al DN: el 90° corto va de 1,1 DN (DN 4) a 0,8 DN (DN 12 y 24); el 11¼° de DN 4
  tiene R ≈ 5 DN, pero su brazo es 1 DN.
- **AWWA C153 (compacto):** **sin verificar**. Las fichas encontradas (McWane, Sigma) no se pudieron
  leer de forma fiable.

### 1.3 Hierro dúctil, norma europea e ISO (EN 545 / ISO 2531)

- Fucoli-Somepal, codo 45° de dos bridas «designed according to EN 545», publica **solo L** (DN 100:
  L = 140 mm; DN 200: L = 180 mm) y ningún radio [FUC, p. 2]. Qué mide L (centro a cara) es **sin
  verificar**: está en el dibujo, no en el texto extraído.
- Codos de dos enchufes EN 545 / ISO 2531 (¼, ⅛, 1/16, 1/32 = 90°, 45°, 22½°, 11¼°): el repo ya cita
  la gama de Sertubi (90°, 45°, 22°, 11°, DN 60–600) sin cotas (`comun.accesorio.md`, R7 p. 6). Las
  cotas L/Lu de Saint-Gobain PAM quedan **sin verificar** (pamline.com rechazó las descargas).

### 1.4 PVC a presión y alcantarillado

- **Inyectado (codo E/C):** Plastigama Ecuador vende «Codo E/C 45°», «Codo E/C 90°» y «Codo L/R E/C»
  de 11,25° a 90°, «conforme NTE INEN 1373», **sin cotas** de radio, longitud ni inserción
  (`skills/redes-catalogo/references/ejemplo-pvc.md`, ficha Rev. 2021-11-07, p. 1). Pavco Colombia,
  codos 90° y 45° de ½" a 4", también sin cotas (`comun.accesorio.md`, R6 p. 6). Mays: PVC C900/C905
  usa accesorios de hierro dúctil C110 por compartir DE; los de PVC (AWWA C907) existen de 100 a 200 mm
  [MAYS §11.4.2.5, p. 481].
- **Termoformado (curva):** Pavco Perú, «Características dimensionales de las curvas» [PGD, p. 3],
  DN 450 / 500 / 630, ángulos 90°, 45°, 22,5°, 11,25°:

| DN (mm) | Longitud campana L (mm) | Radio de curvatura R (mm) | Cota de montaje Z (mm) | X a 90° / 45° / 22,5° / 11,25° (mm) |
|---|---|---|---|---|
| 450 | 300 | 1575 | 2170 | 2470 / 1757 / 945 / 482 |
| 500 | 310 | 1750 | 2400 | 2710 / 1916 / 1037 / 529 |
| 630 | 380 | 2205 | 2998 | 3378 / 2389 / 1293 / 659 |

  R = 3,5 × DN exacto en las tres filas (cálculo propio). Qué miden Z y X exactamente es **sin
  verificar** (las define el dibujo); el texto sí separa radio, campana y cota de montaje. La misma
  ficha cubre presión (NTP ISO 1452-2) y alcantarillado (NTP ISO 4435). Pavco Perú PVC-U presión
  (DN 63–315) publica la gama de curvas 90°, 45°, 22°, 30° sin cotas (`comun.accesorio.md`, R5 p. 2).
- **PVC alcantarillado inyectado** (Novafort y similares): codos sin cotas en lo leído; **sin
  verificar**.
- **Normas INEN de accesorios:** NTE INEN 1373 la citan los fabricantes para tubo y accesorios de
  presión; ninguna norma INEN específica de codos (inyectados o termoformados) se pudo confirmar:
  **sin verificar**. CPE INEN 5 no se leyó.

### 1.5 PEAD

- **Tubo curvado en campo** (D22 `trazado: flexible`): radio mínimo = factor × DE. Pavco Perú: 25 DE
  (SDR 11 y 13,6), 27 (SDR 17), 30 (SDR 21) a 20 °C; 52 a 10 °C; 75 a 0 °C
  (`ejemplo-pead.md`, ficha sept. 2025, p. 2). Dura-Line, citando PPI cap. 7: factor 20 (DR 7–9),
  25 (DR 11–13,5), 27 (DR 17–21), y «if a fitting or mechanical connection is present in the bend,
  the minimum bend radius is 100 times the pipe's OD for a distance of about 5 times the pipe
  diameter on either side of the fitting» [DURA]. El PPI original queda **sin verificar** (404).
- **Codos de PEAD** (inyectados, segmentados soldados o curvas moldeadas): AWWA C906 cubre accesorios
  de PEAD y se usan también los de hierro dúctil C110 [MAYS §11.4.5.5, p. 492]. Radios y longitudes
  de codos segmentados o moldeados de PEAD: **sin verificar** (ningún catálogo leído con cotas; el
  repo cita Plasson y Cepex solo para electrofusión).

### 1.6 Ángulos estándar

90°, 45°, 22½° y 11¼° en hierro dúctil [AM-C110] y en curvas de PVC grande [PGD]; 90°, 45°, 22°, 11°
en Sertubi; 90°, 45°, 22°, 30° en Pavco Perú PVC-U; 90° y 45° (más 180° de retorno) en B16.9. Ningún
catálogo leído publica codos de ángulo arbitrario.

## 2. Deflexión admisible en juntas

| Material y junta | Valor publicado | Fuente |
|---|---|---|
| Hierro dúctil, enchufe automático (push-on), AWWA | 5° DN 3–12 in; 3° DN 14–64 in («may be larger» desde 14 in) | [DIPRA, Tabla 1, p. 3] |
| Hierro dúctil, junta mecánica (AWWA C111) | 8° DN 3–4; 7° DN 6; 5° DN 8–12; 3,5° DN 14–16; 3° DN 18–20; 2° DN 24 (redondeado a ½° hacia abajo) | [DIPRA, Tabla 2, p. 3]; American da 8°18′ (4 in), 7°07′ (6), 5°21′ (8–12), 3°35′ (14–16), 3°00′ (18–20), 2°23′ (24) [AM-MJ] |
| Hierro dúctil, junta automática flexible STANDARD (Saint-Gobain, EN 545) | 5° DN 60–300; 4° DN 350–1200; 3° DN 1400–1600; 2,5° DN 1800; 2° DN 2000 | [SG, p. 11] |
| Hierro dúctil, junta mecánica EXPRESS (Saint-Gobain) | 5° DN 60–150; 4° DN 200–300; 3° DN 350–600; 2° DN 700–800; 1,5° DN 900–1200 | [SG, p. 19] |
| Hierro dúctil Standard (catálogo IRRIGAL) | 4° (DN 300), 3° (DN 350–600) | `tuberia.juntas.md`, R12 p. 7 |
| Hierro dúctil, rango general | «about 2–5° depending on pipe size» | [MAYS §11.4.1.3, p. 475] |
| PVC C-900 anillo elastomérico | 2° | `tuberia.juntas.md`, R3 p. 22 |
| PVC alcantarillado Novafort | la campana no se deflecta al instalar (0°) | `tuberia.juntas.md`, R5 p. 41 |
| PVC E/C cementado (Plastigama) | «permiten deflexiones», sin valor | `ejemplo-pvc.md` |
| Hormigón | hasta 7° | `tuberia.juntas.md`, R11 p. 4 |
| PRFV, manguito | 3,0° (DN ≤ 500) a 0,5° (DN > 1800) | `tuberia.juntas.md`, R17 p. 18 |
| Brida | no admite desviación | `tuberia.juntas.md`, R14 p. 17 |
| PEAD termofusión / electrofusión | sin deflexión de junta (`no_aplica`): el tubo se curva con su radio | `ejemplo-pead.md`; [MAYS p. 492] |

Observaciones: (1) dos fabricantes con la misma norma dan valores distintos para el mismo DN (DN 300:
5° Saint-Gobain STANDARD, 4° IRRIGAL), así que la deflexión es **dato del catálogo**, no de la norma
(D22 ya lo dice). (2) DIPRA pide montar recto y deflectar después; ninguna fuente leída da la
deflexión de la boca de un **accesorio** distinta de la del tubo, salvo que el accesorio C110 lleva
junta mecánica C111 (misma tabla) [DIPRA p. 3]. (3) La AWWA C600 se cita como procedimiento; su
tabla propia queda **sin verificar**.

## 3. Implicaciones para el dibujo (opciones, no decisiones)

Recordatorio de límites: Redes no calcula, no verifica normativa incrustada (D40) ni corrige el diseño;
lo que no cuadra es discrepancia (D83). Hoy el contrato `redes.catalogo/1` de un **accesorio** solo
trae `tipo`, `angulo_grados` y por boca `dn`, `junta`, `insercion_mm` (`catalogue.rs`,
`REQUIRED_FITTING`/`REQUIRED_PORT`): **no tiene radio ni centro a boca**. El radio que dibuja el codo
sale de `radio_curvatura` del nodo del plan, no del catálogo; y `radio_curvatura_min` del catálogo es
el del **tubo** (PEAD), no el del codo.

### (a) ¿Radio o longitud centro a boca?

- Lo que publican las fuentes no es uniforme: B16.9 publica **solo centro a extremo** (el radio se
  deduce porque el codo es arco puro); C110 publica **centro a cara y radio** (arco + recto); EN 545
  (Fucoli) publica **solo L**; PVC grande (Pavco Perú) publica **radio, campana y cota de montaje**;
  PVC inyectado de Ecuador y Colombia, **nada**.
- Lo que más se publica y lo que fija dónde termina el tubo es el **centro a boca** (L, A, C, Z). Con
  solo el radio no se sabe dónde está la boca (C110 añade ~2 in de recto). Con solo L se puede dibujar
  la pieza (arco de radio L/tan(δ/2) o L con codo de radio corto), pero el radio sería forma.
- Opción que respeta D22: dos campos opcionales del codo en el catálogo, `centro_a_boca` y `radio`,
  copiados como los publique la ficha («no_publicado» si no); la receta usa los que haya y rotula
  «sin especificación de fabricante» solo el que falte. Es un cambio del contrato `redes.catalogo/1`:
  decisión de Jonnathan (y docs/22).

### (b) El tope de 3 DN por brazo y el «1 DN si falta»

- **Tope de 3 DN: sin respaldo normativo**, y choca con piezas reales. Es `max_arm_dn` de
  `build_elbow.receta.json`, marcado «forma, sin fuente», pensado para el radio de forma de la receta,
  no para un radio declarado (ADV-09-04). Contraejemplos publicados: curva PVC 90° Pavco Perú con
  R = 3,5 DN, así que su brazo (tangente) es 3,5 DN y el tope la aplastaría [PGD p. 3]; codo B16.9 de
  radio 3D, brazo exacto 3 NPS, en el límite [B169 tabla 6.1-6]; codos a inglete de hasta 4 D [MAYS
  p. 485]. Si un radio declarado o de catálogo se aprieta, el dibujo ya no es la pieza del fabricante.
- **1 DN si falta: es forma, no norma**, pero cae dentro de lo que se fabrica en radio corto: C110 90°
  corto de 0,8 a 1,1 DN [AM-C110]; B16.9 SR 1,0 D (cota **sin verificar**); a inglete desde 1 D
  [MAYS]. Es defendible como proporción genérica **solo si sigue rotulada** «sin especificación de
  fabricante» (D22), como hace hoy la nota de `fallback_drawing_notes`.
- Para el radio enorme o la casi vuelta en U (la razón del tope), alternativa sin tocar el dato:
  dibujar el radio declarado tal cual y, si la pieza no cabe entre sus tramos (brazo mayor que el tramo
  dibujado), que lo diga el inspector o `validar` como discrepancia, no el dibujo recortándolo.

### (c) ¿La tolerancia de 4° debería ser la deflexión de junta del catálogo?

- El 4° de hoy (`MOUTH_ALIGNMENT_DEG`, `piece_inputs.rs`) **no es una deflexión**: es un umbral
  geométrico de dibujo (hasta 4,86° el extremo del tubo recortado sigue dentro de la pata más fina, DN
  20, según su comentario). No tiene fuente normativa ni pretende tenerla.
- La deflexión publicada varía de 0° (Novafort, brida, termofusión) a 8° (junta mecánica DN 3–4 in)
  según material, junta y DN (tabla §2). Un 4° fijo no corresponde a ningún producto en general.
- Usar `deflexion_junta_grados` mezcla dos preguntas: «¿este tubo entra por esta boca?» (dibujo) y
  «¿la junta admite este giro?» (verificación). Opciones:
  1. Mantener el umbral geométrico como dibujo, rotulado, y dejar la admisibilidad a `validar`
     (`cambio_direccion` ya compara el giro con la deflexión del catálogo, D22; `angulo_codo` el ángulo
     declarado con los tramos, D83).
  2. Usar la deflexión del catálogo cuando la hay como tolerancia de la boca; dos cuidados: con
     `no_aplica` (0°) ningún tubo con un mínimo error numérico entraría (haría falta un épsilon de
     dibujo), y con 5°–8° el extremo puede salir de la pata fina, que es lo que el 4,86° evita.
  En las dos, lo que pase de la deflexión publicada es discrepancia, no algo que el dibujo absorba.

### (d) Radio declarado físicamente imposible (menor que el radio exterior)

- Ningún codo de las fuentes leídas tiene radio de eje menor que 0,77 DN (C110 90° corto DN 24 [AM-
  C110]); B16.9 LR es 1,5 D y a inglete desde 1 D [MAYS]. Un radio de eje menor que DE/2 hace que la
  pared interior del codo se corte consigo misma: no es una pieza fabricable sino un dato erróneo o
  mal unitado (p. ej. metros leídos como DN).
- Opciones dentro de los límites: (1) dibujar el radio de forma rotulado «el declarado (x m) es menor
  que el radio exterior y no se puede dibujar» (como D22 hace con un valor que la receta no dibuja,
  valor por valor), y que `validar` lo informe; (2) dibujar el símbolo «sin dato» del codo (D45 d).
  En ningún caso se reescribe el dato. Hoy (Duda 2 de `09-despues.md`) se dibuja un toro que se cruza
  consigo mismo: ni respeta la pieza ni avisa.

## Sin verificar

- Texto oficial de ASME B16.9, AWWA C110, C111, C153, C600, C906, ISO 2531, EN 545, NTE INEN 1373 y
  cualquier INEN de accesorios: no leídos; las cifras salen de extractos y fichas de fabricantes.
- Cotas del codo de radio corto B16.9 (tabla 6.1-4).
- Cotas de codos EN 545 / ISO 2531 de dos enchufes (Saint-Gobain PAM bloqueó la descarga) y el
  significado exacto de L en [FUC] y de Z y X en [PGD].
- Cotas de codos AWWA C153 compactos, de PVC inyectado (presión y alcantarillado) y de codos de PEAD
  segmentados o moldeados.
- Tabla original del PPI cap. 7 (se leyó la cita de Dura-Line).
