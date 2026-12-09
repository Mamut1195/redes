# Juntas de tubería (`agua.tuberia` y `saneamiento.tuberia` · junta del catálogo)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.tuberia` y `saneamiento.tuberia` (la junta es parte del tubo; no es una familia del registro: la declara la fila del catálogo en `juntas`, D22) | valores de `Joint` en `crates/redes-core/src/catalogue.rs`: `elastomerica`, `cementada`, `termofusion`, `electrofusion`, `brida`, `mecanica`, `roscada` | `tools/blender/build_pipe.receta.json` (dibuja campana con anillo solo en la junta elastomérica declarada, campana sin anillo, cordón de termofusión, manguito y bridas) | aprobada por el usuario el 09/12, tras el consejo del 30/11 (F20-03) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Las medidas de una
> junta salen del catálogo del fabricante (D22). Método: [LEEME](LEEME.md). Fuentes leídas el
> 30/11/2026; referencias [R#] en §9. Materiales: [tuberia.materiales](tuberia.materiales.md).

## 1. Qué es

La junta une dos tubos (o un tubo y un accesorio) y fija cómo se ve la red en obra: dónde engorda
(campana, manguito, brida) y cada cuánto (una por tubo comercial). Tipos:

| Junta (`Joint`) | Qué es | Materiales con que se usa | Fuente |
|---|---|---|---|
| `elastomerica` (campana y espiga con anillo) | el espigo entra en la campana de fábrica del tubo siguiente y comprime un anillo de caucho; en PVC corrugado el anillo va en un valle del espigo | PVC presión (C-900, grandes diámetros), PVC corrugado (Novafort, Corruval), hormigón armado, hierro dúctil (junta automática Standard), acero (campana con empaque) | [R3 p. 3]; [R4 p. 3]; [R6 p. 2]; [R8]; [R11 p. 1]; [R12 p. 7]; [R15 p. 9] |
| `cementada` (campana con cemento solvente) | espiga y campana unidas con soldadura líquida; sin anillo | PVC presión E/C (Ecuador); PVC presión NTC 382 con accesorios de campana (Colombia) | [R1 p. 2]; [R2 p. 3] |
| `mecanica` | la estanqueidad la da un anillo comprimido por una pieza apretada con pernos: contrabrida y bulones (junta Express del hierro dúctil), manguito con collar de goma (acople, «Gibault»), o unión con anillo y elemento de agarre (PEAD) | hierro dúctil (accesorios), acero, PRFV, PEAD; uniones entre materiales distintos | [R12 p. 7]; [R14 pp. 19–20]; [R17 p. 18]; [R10 p. 2]; [R13 p. 9] |
| manguito con anillos (sin clave propia hoy) | pieza aparte que recibe los dos extremos lisos, con anillos de fábrica | PRFV (manguito de PRFV con doble anillo REKA); PVC Novaloc (unión del mismo material con hidrosellos) | [R17 p. 17]; [R5 p. 6] |
| `termofusion` (a tope) | los extremos se calientan y se unen por presión; queda un cordón interior y exterior | PEAD | [R9 p. 4]; [R10 p. 2] |
| `electrofusion` | manguito de PE con resistencia embebida; un equipo hace pasar la corriente y funde tubo y manguito | PEAD | [R10 p. 2]; [R20 pp. 8–10]; [R19 p. 7] |
| `brida` | dos bridas apretadas con pernos sobre una junta plana; no admite desviación | hierro dúctil (accesorios, válvulas), acero, PRFV, PEAD (con portabrida) | [R14 p. 17]; [R15 p. 9]; [R17 p. 18] |
| soldada (acero; sin clave propia hoy) | a tope o de traslape en campana y espiga (AWWA C206) | acero | [R15 p. 9]; [R16 p. 1] |
| `roscada` | sin fuente leída en esta ronda (en Colombia el PVC presión «no debe roscarse» [R2 p. 5]) | — | — |

## 2. Cuándo se usa y cuándo no

- **Se usa:** la junta la elige el diseño con la línea de producto; el catálogo la declara en
  `juntas` (D22). En hierro dúctil, EMCALI pide por defecto junta campana–espigo de tipo enchufe, y
  acerrojada o bridada cuando la empresa lo requiera [R15 p. 12]. En acero acepta uniones rígidas
  (soldadas a tope, con manguito o niple, bridas) y flexibles (campana y empaque) [R15 p. 9].
- **No se usa / es otra cosa:** la brida no admite desviaciones angulares [R14 p. 17]; la junta
  Express no tiene versión para aguas residuales [R14 p. 20]; en Novafort la campana no debe
  deflectarse al instalar (0°) [R5 p. 41].
- **Cómo lo distingue el agente de ingesta:** la junta casi nunca viene en la entrega hidráulica; la
  da el catálogo elegido. Si la línea admite varias (p. ej. PEAD: termofusión, electrofusión, brida,
  mecánica), el agente **pregunta** cuál usa el proyecto; no elige.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Junta | Material | Variantes | Fuente |
|---|---|---|---|---|
| Campana de fábrica (`campana`) | elastomérica, cementada | la del tubo | campana perfilada (pared exterior corrugada) en Novafort | [R6 p. 2] |
| Anillo (`junta`) | elastomérica | SBR con alma de acero, 50±5 IRHD, NTP ISO 4633 / EN 681-1 (Perú, PVC grande); 1/3 SBR + 2/3 caucho natural (Novafort, Colombia); tipo Rieber con anillo de acero, ASTM F477 (C-900); EPDM (hierro dúctil) | anillo sin alma «3S» | [R4 p. 3]; [R5 p. 6]; [R3 p. 3]; [R12 p. 6] |
| Cemento solvente y limpiador | cementada | «Polipega» hasta 110 mm, «Kalipega» hasta 160 mm y grandes diámetros; «Polilimpia» | — | [R1 p. 2] |
| Cordón (`cordon`) | termofusión | el PE del tubo | — | [R9 p. 4] (sin medida) |
| Manguito electrosoldable | electrofusión | PE 100, resistencia embebida, indicador de soldadura | manguito largo, reductor | [R20 pp. 8–12]; [R19 pp. 7–8] |
| Manguito / unión de reparación | mecánica o manguito | PVC con anillos (Perú; Novaloc); PRFV con anillos REKA; acero con collar de goma; fundición (unión universal de gran tolerancia) | — | [R4 p. 3]; [R5 p. 10]; [R17 pp. 17–18]; [R13 p. 9] |
| Contrabrida y bulones | mecánica (Express) | fundición | — | [R12 p. 7]; [R14 p. 19] |
| Brida, junta plana, tornillos | brida | fundición, acero; brida fija o loca (PRFV) | junta tórica en brida de PRFV | [R13 pp. 33–34]; [R17 p. 18] |

## 4. Rangos habituales

Cada cifra es de un catálogo concreto; la ficha no la generaliza.

**Campana y anillo (elastomérica, cementada)**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Longitud de campana PVC presión grande | «mayor que la de los diámetros debajo de 4"»; se marca en el espigo (sin cifra) | [R2 p. 10] |
| PVC C-900: Lc (longitud de campana), Mt (marca tope) | definidas en el dibujo, **sin valores** en la tabla | [R3 p. 5] |
| PVC alcantarillado DN 450 / 500 / 630 (Perú): columna «Cmáx» | 170 / 190 / 220 mm (la ficha no define Cmáx; no se toma como profundidad de campana) | [R4 p. 2] |
| Curvas PVC DN 450 / 500 / 630 (Perú): «longitud campana» L | 300 / 310 / 380 mm | [R4 p. 3] |
| Hormigón ASTM C76M DN 400 / 600 / 1000: cotas A, B, C, E | A 641 / 819 / 1391 mm; B 114 / 133 / 171; C 114 / 133 / 149; E 105 / 89 / 152 (letras de un dibujo no legible en el texto: sin definir) | [R11 p. 2] |
| Anillo SBR (Perú) | dureza 50±5 IRHD; NTP ISO 4633 / EN 681-1 | [R4 p. 3] |
| Deflexión admitida | PVC C-900: 2°; hormigón: hasta 7°; hierro dúctil Standard: 4° (DN 300), 3° (DN 350–600), juego axial ≥ 30 mm | [R3 p. 22]; [R11 p. 4]; [R12 p. 7] |

**Manguito (PVC, PRFV, fundición)**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Unión de reparación PVC DN 450 / 500 / 630 (Perú): Lt, Lu | Lt 721 / 755 / 917 mm; Lu 121 / 135 / 157 mm | [R4 p. 3] |
| Unión Novaloc 45" a 60" | longitud 430 mm | [R5 p. 10] |
| Manguito PRFV: desviación angular | 3,0° (DN ≤ 500, PN ≤ 16) a 0,5° (DN > 1800) | [R17 p. 18, tabla 8-1] |
| Unión universal de gran tolerancia (fundición) | rangos de diámetro exterior de tubo por referencia (p. ej. 57–72 / 68–85 mm) | [R13 p. 9] |

**Electrofusión (manguito)**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Plasson, enlace recto 490104: d / L / L1 / D / A (mm) | d 63: 117 / 57 / 82 / 57; d 110: 162 / 78 / 140 / 81; d 160: 195 / 93 / 194 / 105; d 315: 282 / 139 / 387 / 184 (L, L1, D, A son cotas del dibujo; el texto no las define) | [R19 p. 7] |
| Cepex, manguito electrosoldable SDR 11 PN 16: D / Z (mm) | D 63: Z 88; D 110: Z 140; D 160: Z 200; D 225: Z 266 (Z sin definir en el texto) | [R20 p. 12] |
| Norma de soldadura citada | DVS 2207 parte 1; PE según EN 12201 y EN 1555 | [R20 p. 8] |

**Bridas**

Decisión del consejo (30/11, Q4): la tabla de R13 es una **tabla de distribuidor**, solo orientación;
nunca se presenta como la norma. ISO 7005-2 y EN 1092-2 siguen pendientes (§9).

| Medida | Según la fuente | Fuente |
|---|---|---|
| Bridas PN 16, DN 100 / 150 / 200 / 300 / 600 (fundición): A (Ø exterior), B (Ø de taladros), C (Ø de agujero), n.º y métrica de tornillos — **tabla de distribuidor** | A 220 / 285 / 340 / 460 / 840 mm; B 180 / 240 / 295 / 410 / 770; C 19 / 23 / 23 / 28 / 37; 8×M16 / 8×M20 / 12×M20 / 12×M24 / 20×M33 | [R13 p. 34] |
| **Discrepancia** en el agujero de DN 100 PN 16 | R13 dice 19 mm; una ficha de producto que cita EN 1092-1 PN 16 (brida plana de acero para tubo de 114,3 mm) dice 18 mm, con Ø 220 mm, 8 agujeros y círculo de 180 mm. La ficha no elige: EN 1092-1 es para bridas de acero y R13 es fundición (EN 1092-2), que no se ha leído | [R13 p. 34]; [R23] |
| Ídem, grosor | dos columnas (F y O) cuyo encabezado el texto extraído no distingue: DN 100 → 19 y 23 mm; DN 600 → 36 y 55 mm | [R13 p. 34] |
| Norma de bridas citada | ISO 7005:2011 y EN 1092:2018; número de agujeros, métrica y dimensiones por DN y PN | [R14 p. 17] |

**Termofusión (cordón):** ningún documento leído publica ancho ni alto del cordón: **sin fuente**.

## 5. Cómo se construye

- **Cementada:** prueba en seco, lija, limpiador, cemento en espiga y campana, inserción hasta el
  fondo con ¼ de vuelta, limpiar el exceso dejando el cordón; prueba hidráulica a las 24 h [R1 p. 2].
- **Elastomérica:** limpiar la campana, lubricar la mitad de la espiga y empujar [R3 p. 19]; en
  Novafort, el anillo va en un valle del espigo y el tubo se puede cortar en cualquier punto [R6 p. 2].
- **Mecánica Express:** la contrabrida, fijada con bulones a la campana, comprime el anillo; respetar
  pares de apriete [R14 pp. 19–20].
- **Electrofusión:** mecanizar la superficie, deslizar el manguito, cargar parámetros con lápiz o
  código de barras, soldar; el indicador muestra que soldó [R20 pp. 9–11].
- **Brida:** compresión de la junta por la brida; requiere tornillería [R14 p. 17].
- **Acero:** uniones no restringidas con espiga ranurada a rodillo (AWWA C200); restringidas con
  soldadura de traslape (AWWA C206); juntas recubiertas según AWWA C216 o C205 [R16 p. 1].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Junta | ninguno: `juntas` de la fila del catálogo (D22) | no | forma de la receta (`pead` → termofusión, resto → campana-espiga **sin anillo**, porque puede ser cementada) y el inspector lo dice |
| Material del anillo | no hay atributo ni campo de catálogo | no | `sin_dato`: el despiece lo muestra `—` (consejo 30/11) |
| Catálogo elegido | `redes.catalogo/1` | no | «sin especificación de fabricante» |
| Clase de presión de las bridas (PN) | no hay atributo; `pn_bar` del catálogo | no | `—` |

Un dato que la obra necesita y el registro no tiene (la junta elegida cuando la línea admite varias)
se apunta como ticket (P1), no se añade desde la ficha.

## 7. Medidas de la receta: clase y origen

Fórmulas de `build_pipe.py`: profundidad de campana = máx(`socket_depth_min_m`,
`socket_depth_ratio` × DE); radio de la campana = DE/2 + holgura + `bell_wall_ratio` × espesor.

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `joint_type` | catálogo `junta`; si no, forma | forma de catálogo | `pead` → `termofusion`; resto → `campana_espiga`, que desde el consejo del 30/11 se dibuja **sin anillo** (solo `elastomerica` lleva anillo) | PEAD: sí, una de cuatro; PRFV/Novaloc: no (llevan manguito); PVC E/C: sí, y ya no se le dibuja un anillo que no tiene | [R9 p. 4]; [R17 p. 17]; [R5 p. 6]; [R1 p. 2] |
| Valores que dibuja la receta | — | — | `campana_espiga`, `elastomerica`, `cementada`, `termofusion` y, desde F20-03, `electrofusion`, `mecanica` (manguito) y `brida` (dos bridas); `roscada` sigue sin dibujarse (hueco con su motivo) | sí: son las juntas que el catálogo admite | `catalogue.rs` |
| `socket_depth_ratio` | forma | forma de catálogo | 0,5 × DE | sin fuente (ningún catálogo leído publica la profundidad de campana de forma legible) | — |
| `socket_depth_min_m` | forma | forma de catálogo | 0,08 m | sin fuente | — |
| `socket_clearance_m` | forma | forma de catálogo | 0,002 m | sin fuente | — |
| `bell_wall_ratio` | forma | forma de catálogo | 1,0 × espesor | sin fuente | — |
| `bell_taper_ratio` | forma | forma de catálogo | 3,0 | sin fuente | — |
| `spigot_chamfer_ratio` | forma | forma de catálogo | 1,5 × espesor | sin fuente (C-900 muestra «ángulo del chaflán» sin cifra [R3 p. 5]) | [R3 p. 5] |
| `gasket_span` | forma | forma de catálogo | 0,55–0,80 de la campana | sin fuente | — |
| `gasket_material` | `sin_dato` (consejo 30/11) | forma de catálogo | sin dato: el anillo sale en el despiece con material `—` | el material es dato del producto (SBR, caucho natural, EPDM según la línea), no de la receta | [R4 p. 3]; [R5 p. 6]; [R12 p. 6] |
| `bead_width_ratio` | forma | forma de catálogo | 1,5 × espesor | sin fuente | — |
| `bead_height_ratio` | forma | forma de catálogo | 0,6 × espesor | sin fuente | — |
| `coupler_length_ratio` | forma (F20-03) | forma de catálogo | manguito de 1,5 × DE de largo, centrado en la junta | sin fuente; los manguitos de electrofusión leídos no son proporcionales al DE (L = 117 mm en d63 y 162 mm en d110) | [R19 p. 7] |
| `coupler_wall_ratio` | forma (F20-03) | forma de catálogo | pared del manguito 1,5 × espesor del tubo | sin fuente | — |
| `flange_diameter_ratio` | forma (F20-03) | forma de catálogo | Ø de la brida 1,6 × DE | sin fuente; las bridas PN16 leídas tampoco son proporcionales (Ø 220 mm en DN 100, 840 mm en DN 600) | [R13 p. 34] |
| `flange_thickness_ratio` | forma (F20-03) | forma de catálogo | espesor de la brida 2,0 × espesor del tubo | sin fuente (columnas de espesor ambiguas en [R13]) | [R13 p. 34] |

Decidido en F20-03 con la regla del consejo (30/11): todas las formas de la junta llevan
`sin_fuente: true` en la receta y el inspector las muestra en ámbar («forma de la receta, sin
fuente»). Sus medidas solo pueden salir del catálogo del fabricante (D22): los campos de P4 y P5
quedan propuestos. El consejo del 30/11 (Q6) confirma que la geometría de junta sin fuente se sigue
dibujando, en ámbar.

**Despiece** (D24): `campana` (va con el tubo), `cordon` (termofusión), `junta` (anillo, solo en la
junta elastomérica declarada, con material `—`) y, desde
F20-03, `manguito` (electrofusión: del material del tubo; unión mecánica: material `—`, es dato del
producto) y `bridas` (2 por tubo). Pernos, empaque de brida y contrabrida no se dibujan ni se cuentan.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | El catálogo admite `electrofusion`, `brida`, `mecanica`, `roscada`; la receta solo dibuja campana y cordón | `catalogue.rs`; [R19]; [R20]; [R13 p. 34] | **hecho en F20-03** para `manguito` y `bridas`, con forma sin fuente en ámbar; quedan pernos, contrabrida, `roscada` y las medidas del catálogo (P4, P5) |
| P2 | PVC corrugado: el anillo va en el valle del espigo y la campana es perfilada; la receta pone la ranura en la campana | [R6 p. 2]; [R5 p. 39] | variante de la junta elastomérica para pared estructural |
| P3 | La forma de junta «resto → campana_espiga» dibuja anillo también donde la línea es cementada (PVC E/C) | [R1 p. 2] | **hecho (consejo 30/11):** sin catálogo, `campana_espiga` se dibuja sin anillo; solo `elastomerica` lleva anillo |
| P4 | Ninguna medida de la campana tiene fuente | — | campos de catálogo `profundidad_campana_mm` (inserción), `diametro_exterior_campana_mm` y `longitud_campana_mm`; el skill `redes-catalogo` los lee cuando el fabricante los publica; sin ellos, la forma se rotula «sin fuente» |
| P5 | Manguitos y bridas tienen medidas publicadas | [R4 p. 3]; [R5 p. 10]; [R19 p. 7]; [R13 p. 34] | campos `longitud_manguito_mm`, `diametro_exterior_manguito_mm`; `brida_diametro_exterior_mm`, `brida_espesor_mm`, `brida_pernos` (número y métrica), `brida_diametro_taladros_mm` |
| P6 | El cordón de termofusión no tiene medida publicada | — | dejar la forma rotulada «sin fuente» o no dibujarlo (solo despiece) |
| P7 | La deflexión admitida por junta está publicada en varios catálogos | [R3 p. 22]; [R11 p. 4]; [R12 p. 7]; [R17 p. 18] | ya existe `deflexion_junta_grados` en el catálogo: que el skill la lea de estas tablas |

## 9. Fuentes citadas

Las referencias R1–R18 son las mismas de [tuberia.materiales](tuberia.materiales.md) §9 (mismas
partes leídas salvo lo que se indica).

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Ficha técnica «Presión Espigo Campana (E/C)» | Plastigama Wavin, Ecuador | Rev. 2021-11-07 | p. 2 | https://mediahub.wavin.com/m/ae8fd19c04227a29/original/Ficha-Tecnica-Presion-Espigo-Campana.pdf |
| R2 | Manual técnico Tubosistemas PVC Presión | Pavco Wavin, Colombia | diciembre de 2023 | pp. 3, 5, 10 | https://pavcowavin.com.co/download/10 |
| R3 | Manual técnico Tubería PVC C-900 | Wavin, México | sin fecha impresa leída | pp. 3, 5, 19, 22 | https://mediahub.wavin.com/m/7485f59311c956cc/original/Manual-Tecnico-C900.pdf |
| R4 | Ficha técnica Grandes Diámetros | Pavco Wavin, Perú | 3.ª edición, mayo de 2023 | pp. 2–3 | https://mediahub.wavin.com/m/b81b05984b218cd1/original/Ficha_Tecnica_Grandes_Diametros_Pavco_Wavin-pdf.pdf |
| R5 | Manual técnico Novafort y Novaloc | Pavco Wavin, Colombia | marzo de 2020 (copia de distribuidor) | pp. 6, 10, 39–41 | https://todovalvulas.com/wp-content/uploads/2024/02/Manual-Tecnico-Pvc-Alcantarillado-1.pdf |
| R6 | Ficha técnica Tubo Novafort | Wavin, Centroamérica | sin fecha | p. 2 | https://mediahub.wavin.com/m/1f684feffbf84e8f/original/Ficha-tecnica-Novafort-CA.pdf |
| R8 | Ficha «Tubería Corruval tipo B» | catálogo Construex, Ecuador | revisado 2015-08-02 | p. 1 | https://construex.com.ec/uploads/CexCatalog/pdf/15444802515c0ee5fb6ffbb6.99463141.pdf |
| R9 | Hoja de especificaciones técnicas Tubería PEAD | Amanco Wavin, México | © 2024 | p. 4 | https://mediahub.wavin.com/m/df09a674e6085a09/original/Ficha-Te-cnica-PEAD.pdf |
| R10 | Ficha técnica Tuberías PEAD | Tigre | agosto de 2021 | p. 2 | https://tigresite.s3.amazonaws.com/2022/01/ht9MK8DK-Ficha-Tecnica-Tuberias-PEAD-08_2021.pdf |
| R11 | Ficha ES-CC-1032 «Tubos vibro-centrifugados» | Concretec | Rev. 5.0, 15/09/2016 | pp. 1–2, 4 | https://connectamericas.com/sites/default/files/company_files/Tubos%20vibro-centrifugados.pdf |
| R12 | Catálogo IRRIGAL | Saint-Gobain Canalización, España | sin fecha | pp. 6–7 | https://www.construmatica.com/archivos/27612/catalogo_irrigal.pdf |
| R13 | Catálogo de abastecimiento | Sertubi, España | sin fecha | pp. 6, 9, 33–34 | https://construnews.com/archivos/27567/catalogo_de_abastecimiento_sertubi.pdf |
| R14 | Webinar «Sistemas de unión. Canalizaciones de fundición dúctil» | aguasresiduales.info | sin fecha | pp. 15–23 | https://www.aguasresiduales.info/media/images/ckfinder/userfiles/files/aguasresiduales-uniones-en-fd.pdf |
| R15 | NDC-PM-DA-046 Tuberías para acueducto | EMCALI, Colombia | V2.0, 9/03/2021 | pp. 9, 12 | https://www.emcali.com.co/documents/107516/125074/NDC-PM-DA-046.pdf |
| R16 | Folleto de tubería de acero para agua | Northwest Pipe Company, EE. UU. | septiembre de 2019 | p. 1 | https://www.nwpipe.com/app/uploads/2020/08/NWP-Engineered-Steel-Water-Pipe-Brochure-Sept-2019_SPANISH.pdf |
| R17 | Flowtite: características técnicas | Flowtite Technology / Amiantit | archivo «1901» | pp. 17–18 | https://www.flowtite.com/wp-content/uploads/1901_Flowtite_TechCharacteristics_ES.pdf |
| R19 | ElectroFusion Fittings, Product List and Technical Catalogue (EN/ES) | Plasson (distribuidor NKI Neede, Países Bajos) | 2015 | pp. 1–2, 7–8 | https://repository.officiele-overheidspublicaties.nl/externebijlagen/exb-2016-29254/currentItem |
| R20 | PE100 Fittings (catálogo multilingüe) | Cepex, España | sin fecha | pp. 4, 8–12 | https://gestor-doc-s3.s3.eu-west-1.amazonaws.com/documents/genuxSku/Cepex%20PE100-3765.pdf |
| R23 | Ficha de producto «brida plana para soldar, EN 1092-1 PN 16», tubo de 114,3 mm | Ahlsell (distribuidor), Suecia | página web, consultada el 01/12/2026 | Ø exterior, agujeros, círculo, espesor | https://www.ahlsell.se/en/products/heating-and-sanitation/steel-pipes-and-parts/steel-pipe-sections/weld-flanges-flat/1427210v-9f727bd6 |

**Fuentes pendientes:**

- **ISO 7005-2, EN 1092-2, AWWA C110/C111/C115** (bridas y junta mecánica de hierro dúctil): de pago;
  la tabla de bridas es la de un distribuidor (R13), que no cita la norma en la página. Siguen
  pendientes por decisión del consejo (30/11, Q4); EN 1092-1 tampoco se leyó (se cita por R23).
- **Saint-Gobain PAM** (fichas de junta Standard con la cota P de enchufe): 403 en pamline.com.
- **EN 681-1**: de pago; se cita a través de R4.
- Profundidad de campana de PVC (NTE INEN 1373/2059, NTC 382/3722, NTP ISO 1452/4435): las normas
  la tabulan, pero no se pudo abrir ninguna; los catálogos leídos no la publican de forma legible.
- Medida del cordón de termofusión (ISO 21307, DVS 2207): no leída.
- Unión «U/Z» de Plastigama y «Unión Platino» de Pavco (PVC presión con anillo): manuales no abiertos.
