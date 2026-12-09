# Tubería por material (`agua.tuberia` y `saneamiento.tuberia` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.tuberia` y `saneamiento.tuberia` (una ficha para las dos: el tubo es el mismo; cambia el sistema y la norma de producto) | todos (`colector_sanitario`, `impulsion`, `conduccion_forzada`…): el material no depende del subtipo | `tools/blender/build_pipe.receta.json` | aprobada por el usuario el 09/12, tras el consejo del 30/11 (F20-03) |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Las medidas de un tubo
> salen solo del catálogo del fabricante que elige el ingeniero (D22). Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Juntas: [tuberia.juntas](tuberia.juntas.md).
> Unión con el pozo: [tuberia.union-pozo](tuberia.union-pozo.md).

## 1. Qué es

Tramo de conducción entre dos nodos (pozo, válvula, accesorio), formado por **tubos de longitud
comercial** unidos por juntas. En agua potable trabaja a presión; en alcantarillado, normalmente por
gravedad. En obra se reconoce por el material y la junta: el tubo llega en barras (o en rollos los PEAD
pequeños) y la red se arma tubo a tubo.

| Material (clave del catálogo, D22) | Líneas que existen | Nombres regionales |
|---|---|---|
| `pvc` presión | pared compacta, junta cementada o con anillo; serie métrica (INEN 1373, NTP ISO 1452) o en pulgadas (NTC 382, AWWA C900) [R1] [R2] [R3] [R4] | «PVC presión», «E/C» (espiga-campana), «U/Z», «C-900» |
| `pvc` alcantarillado | pared compacta (NTP ISO 4435) [R4]; pared estructural corrugada exterior y lisa interior (NTC 3722-3, NTE INEN 2059, ASTM F949) [R5] [R6] [R8]; perfil cerrado helicoidal (NTC 5070) [R5] | «Novafort», «Novaloc», «Corruval», «tubería estructurada» |
| `pead` presión | PE 100, serie SDR (ISO 4427, NTE INEN 1744, NMX-E-018) [R9] [R10] | «polietileno», «HDPE», «PEAD» |
| `pead` alcantarillado corrugado | sin fuente leída en esta ronda (ver Fuentes pendientes) | «PEAD corrugado», «doble pared» |
| `hormigon` (simple o armado) | tubo armado de campana con junta de anillo, ASTM C76M [R11]. Decisión del consejo (30/11, Q5): el material es `hormigon`; «armado» es la **clase** del tubo (clases I–V al estilo ASTM C76, en `clase_tuberia`), no otro material | «tubo de concreto», «tubo de hormigón», «TCR» |
| `hierro_ductil` | junta automática de enchufe, mecánica o con bridas (EN 545, ISO 2531) [R12] [R13] [R14] | «hierro dúctil», «fundición dúctil», «HD» |
| `acero` | AWWA C200, uniones soldadas, con bridas o con campana y empaque [R15] [R16] | «acero», «HA» (EMCALI) |
| `prfv` | poliéster reforzado con fibra de vidrio, manguito de PRFV con anillos (AWWA C950, ISO 10639, EN 1796) [R17] [R18] | «PRFV», «GRP», «fibra de vidrio» |

## 2. Cuándo se usa y cuándo no

- **Se usa:** el material y la línea los decide el diseño y llegan con la entrega; la ficha no los
  elige. Usos que declaran los fabricantes: PVC E/C para agua potable, riego y aguas servidas a
  presión [R1 p. 2]; Novafort/Novaloc para alcantarillado sanitario, pluvial e industrial [R5 p. 5];
  PEAD para agua potable, riego, aguas residuales e instalaciones sin zanja [R9 pp. 1, 4]; PRFV en
  DN 300 a DN 4000 (DN 100–250 en tubos de 6 m) [R17 p. 4]; acero en redes de EMCALI según AWWA C200
  [R15 p. 9].
- **No es este registro:** el accesorio (codo, tee, reducción) es un objeto propio y sale del catálogo
  (`accesorios` de `redes.catalogo/1`); la acometida domiciliaria tiene su familia. La conducción
  forzada, la impulsión o el colector son **subtipos** del mismo tubo, no otro material.
- **Cómo lo distingue el agente de ingesta:** el material, la norma, la clase (SDR, PN, SN, clase
  ASTM) y el DN vienen en la tabla de tramos (SWMM/EPANET/Civil 3D/Excel). Si la entrega no dice el
  material, el agente **pregunta**; no lo deduce de la rugosidad ni del coeficiente C. Si dice el
  material pero no el fabricante, pregunta qué catálogo eligió el ingeniero (D22): sin catálogo, el
  tubo se dibuja con el DN y el espesor del diseño y el inspector lo dice.

## 3. Partes y materiales reales

Un tubo comercial tiene **cuerpo** (barril) y, según la junta, **campana** de fábrica, **anillo** o
**manguito** aparte (detalle por junta en [tuberia.juntas](tuberia.juntas.md)).

| Material | Cuerpo | Junta habitual de la línea | Fuente |
|---|---|---|---|
| PVC presión E/C (Ecuador) | PVC, pared compacta | espiga-campana cementada (soldadura líquida); la campana va en el tubo | [R1 pp. 1–2] |
| PVC presión (Colombia, NTC 382) | PVC, pared compacta | tubo de extremos lisos, cementado a accesorios con campana | [R2 p. 3] |
| PVC presión C-900 (México) | PVC, pared compacta | espiga-campana con anillo elastomérico tipo Rieber con anillo de acero (ASTM F477, ASTM D3139) | [R3 p. 3] |
| PVC grandes diámetros (Perú) | PVC-U | unión flexible con anillo de SBR con alma de acero (NTP ISO 4633 / EN 681-1) | [R4 p. 3] |
| PVC estructural corrugado (Novafort) | pared interior lisa, exterior corrugada | campana-espigo con hidrosello de caucho (1/3 SBR + 2/3 caucho natural) | [R5 pp. 5–6]; [R6 p. 2] |
| PVC perfil cerrado (Novaloc) | perfil extruido acoplado en hélice | extremos lisos y unión del mismo material con hidrosellos de fábrica | [R5 p. 6] |
| PVC corrugado tipo B (Corruval, Ecuador) | PVC | unión mecánica con sello elastomérico | [R8] |
| PEAD PE 100 | polietileno | termofusión, electrofusión o unión mecánica | [R9 p. 4]; [R10 p. 2] |
| Hormigón armado | hormigón centrifugado con canastillo de acero | campana con junta elástica de anillo («O-ring»); también tubo recto de junta rígida | [R11 pp. 1–4] |
| Hierro dúctil | fundición dúctil, mortero de cemento interior, zinc y barniz exterior | junta automática Standard en el tubo; Express (mecánica) y bridas en accesorios; anillos de EPDM | [R12 pp. 6–7]; [R13 p. 3]; [R14 p. 15] |
| Acero | acero, AWWA C200; revestimiento AWWA C205/C210/C222 | soldadas a tope o con manguito, bridas; o campana y empaque elastomérico | [R15 p. 9]; [R16 p. 1] |
| PRFV | resina, fibra de vidrio y arena | manguito de PRFV con doble anillo elastomérico (REKA) | [R17 p. 17]; [R18 pp. 7–8] |

## 4. Rangos habituales

**Longitud comercial del tubo** (la que importa a la receta: es el paso de las juntas). Lo que publica
cada fuente, tal cual; la ficha no elige.

| Material / línea | Longitud según la fuente | Qué longitud es | Fuente |
|---|---|---|---|
| PVC presión E/C, Ecuador | 6 m «más la campana» | de fabricación, sin la campana | [R1 p. 2] |
| PVC presión, Colombia | 6 m («longitud normal de los tramos») | sin detalle | [R2 p. 5] |
| PVC C-900, México | Lu = 6,10 m (20 ft) | longitud útil | [R3 p. 5] |
| PVC DN 450–630 presión y alcantarillado, Perú | total 6,0 m; útil 5,62–5,73 m según DN | total y útil | [R4 p. 2] |
| PVC Novafort, Colombia | 6 m (DE 110 a 500); 6,5 m (DI 1127 y 1203) | longitud total | [R5 p. 6] |
| PVC Novaloc, Colombia | 6,0 m (45" a 60"); corte a medida | estándar | [R5 p. 10] |
| PVC Novafort, Centroamérica y México | 6,0 m; otras a pedido | longitud útil (CA); estándar (MX) | [R6 p. 1]; [R7 p. 6] |
| PVC Corruval tipo B, Ecuador | 6 m (DN 110 a 900) | longitud útil | [R8] |
| PEAD, México | ½" a 4" en bobinas de 100 y 150 m; 2" a 24" en tramos de 6 o 12 m | — | [R9 p. 1] |
| PEAD, Tigre (ISO 4427) | DN 20: 200 m; 25–63: 100 m; 75–110: 50 m (rollos); ≥ 125: 6 o 12 m | estándar | [R10 p. 1] |
| PEAD, Pavco Perú (NTP ISO 4427-2) | no publicada en la ficha | — | `demo/catalogos/pead-pavco-ntp-iso-4427.catalogo.json` (`longitud_m: no_publicado`) |
| Hormigón armado con campana, ASTM C76M | L = 2,44 m (útil); F = 2,529–2,597 m según DN | útil y total | [R11 p. 2] |
| Hormigón recto (junta rígida) | 1,00 y 1,21 m | — | [R11 p. 3] |
| Hierro dúctil K9 | tubo de 6 m (masa por tubo de 6 m) | — | [R13 p. 4] |
| Hierro dúctil, riego DN 300–600 | 6 m | — | [R12 p. 11] |
| Acero (EMCALI) | 6, 9 y 12 m «dependiendo de las condiciones del proyecto» | — | [R15 p. 9] |
| PRFV Flowtite | 6 o 12 m; hasta 18 m a pedido; < DN 300 solo 6 m | estándar | [R17 p. 17] |
| PRFV Amiblu | 12, 6 y 3 m (tecnología Flowtite); 6 y 3 m (tecnología Hobas) | estándar | [R18 pp. 7–8] |

**Otras medidas que publican los catálogos leídos:**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Deflexión en la campana, PVC C-900 | 2° | [R3 p. 22] |
| Deflexión en la campana, Novafort | 0° al instalar en colectores y conexiones domiciliarias | [R5 p. 41] |
| Desvío en la junta, hormigón centrifugado | hasta 7° | [R11 p. 4] |
| Desviación en la junta Standard, hierro dúctil | 4° en DN 300; 3° en DN 350–600; juego axial ≥ 30 mm (texto extraído de la tabla) | [R12 p. 7] |
| Desviación en el manguito, PRFV | 3,0° (DN ≤ 500, PN ≤ 16) a 0,5° (DN > 1800) | [R17 p. 18, tabla 8-1] |
| DE de hierro dúctil DN 300–600 | 326, 378, 429, 480, 532, 635 mm | [R12 p. 11] |
| Hormigón ASTM C76M, pared T | 50 mm (DN 400) a 125 mm (DN 1200 clase IV) | [R11 p. 2] |

## 5. Cómo se construye

Fuera del alcance de la app (D4: no calcula zanja, cama ni relleno). Lo que dicen las fuentes, como
contexto para el revisor:

- PVC cementado: ajuste en seco, lijado, limpiador, cemento en espiga y campana, inserción hasta el
  fondo con ¼ de vuelta; pruebas hidráulicas 24 h después de la última soldadura [R1 p. 2].
- PVC grande con campana: marcar en el espigo la longitud de la campana e insertar hasta la marca
  [R2 p. 10].
- Novafort: espigo dentro de la campana sin tensiones, deflexión de 0° en la campana [R5 p. 41];
  instalación según ASTM D2321 [R6 p. 4].
- Hormigón: tubo con insertos de izaje y cadena; anillo de goma en la embocadura [R11 p. 4].
- Hierro dúctil: la junta Standard se monta introduciendo el extremo liso en el enchufe [R12 p. 7].
- Acero: uniones no restringidas con espiga ranurada a rodillo (AWWA C200), restringidas con
  soldadura de traslape (AWWA C206); prueba según AWWA C604 [R16 p. 1].

## 6. Qué datos debe traer el diseño

Nombres del registro (`agua.tuberia` y `saneamiento.tuberia`).

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Diámetro nominal | `diametro_nominal` (DN) | sí | sin DN no se hornea |
| Material | `material` | sí (elige la fila de catálogo y el color) | `—`; el agente pregunta |
| Clase / rigidez (SDR, PN, SN, clase ASTM) | `clase_tuberia`, `sdr` | no, pero sin ella no hay fila única de catálogo | `—`; el inspector dice «sin fila de catálogo» |
| Diámetro interior | `diametro_interior` | no (lo da el catálogo) | del catálogo; si no, DN (regla actual de la receta) y el inspector lo dice |
| Espesor de pared | `espesor_pared` | no (lo da el catálogo) | del catálogo; si no, el atributo; si tampoco, `—` |
| Diámetro exterior | `diametro_exterior` (derivado) | no | del catálogo; nunca se supone |
| Longitud de tubo comercial | (no hay atributo: sale de `longitud_m` del catálogo) | no | `forma` de la receta por material (§7) y el inspector lo dice |
| Junta | (no hay atributo: sale de `juntas` del catálogo) | no | `forma` de la receta (§7) |
| Catálogo elegido | `redes.catalogo/1` del proyecto (D22) | no | sin catálogo, «sin especificación de fabricante» |

## 7. Medidas de la receta: clase y origen

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `dn_mm` | `dn` | dato del diseño | — | — | — |
| `outside_diameter_m` | catálogo `diametro_exterior_mm`; si no, sin dato | forma de catálogo | — | — | [R1]; [R3 p. 5]; [R12 p. 11] |
| `inner_diameter_m` | catálogo `diametro_interior_mm`; sin catálogo, DI o DN | forma de catálogo | — | — | [R1]; [R3 p. 5] |
| `wall_thickness_m` | catálogo `espesor_mm`; si no, atributo `espesor_pared` | forma de catálogo / dato del diseño | — | — | [R1]; [R11 p. 2] |
| `pipe_material`, `system` | atributo `material`, sistema | dato del diseño | — | — | — |
| `segment_length_m` · `pvc` | catálogo `longitud_m`; si no, forma | forma de catálogo | 6,0 m | **sí**: 6 m en Ecuador, Colombia, Centroamérica y México; Perú 6,0 m total / ≈ 5,7 m útil; C-900 6,10 m | [R1 p. 2]; [R2 p. 5]; [R4 p. 2]; [R5 p. 6]; [R6 p. 1]; [R7 p. 6]; [R8]; [R3 p. 5] |
| `segment_length_m` · `pead` | ídem; `sin_fuente_en` (consejo 30/11) | forma de catálogo | 12,0 m, **forma sin fuente** (ámbar) | no es una cifra única: barras de 6 o 12 m (≥ DN 125 / 2") y rollos de 50–200 m en DN pequeños (ticket propuesto P2) | [R9 p. 1]; [R10 p. 1] |
| `segment_length_m` · `hierro_ductil` | ídem | forma de catálogo | 6,0 m | **sí** | [R12 p. 11]; [R13 p. 4] |
| `segment_length_m` · `fundicion` | ídem; `sin_fuente_en` | forma de catálogo | 6,0 m, **forma sin fuente** (ámbar) | sin fuente (fundición gris no se buscó) | — |
| `segment_length_m` · `acero` | ídem | forma de catálogo | 12,0 m | **sí, uno de tres**: 6, 9 y 12 m (EMCALI) | [R15 p. 9] |
| `segment_length_m` · `hormigon` | ídem; `fuente_en` (consejo 01/12, Q2) | forma de catálogo | 2,44 m con su fuente | **sí**: 2,44 m útil con campana (ASTM C76M, un fabricante). `hormigon_armado` se quitó de la tabla (consejo 30/11, Q5) | [R11 p. 2] |
| `segment_length_m` · `prfv` | ídem (en la tabla desde el consejo del 30/11) | forma de catálogo | 6,0 m | **sí, uno de varios**: 6 o 12 m (hasta 18); < DN 300 solo 6 m; 3 m en Amiblu | [R17 p. 17]; [R18 pp. 7–8] |
| `segment_length_m` · `asbesto_cemento` | ídem; `sin_fuente_en` | forma de catálogo | 5,0 m, **forma sin fuente** (ámbar) | sin fuente | — |
| `segment_length_m` · `gres` | ídem; `sin_fuente_en` | forma de catálogo | 2,0 m, **forma sin fuente** (ámbar) | sin fuente | — |
| `segment_length_m` · `otro` | ídem; `sin_fuente_en` | forma de catálogo | 6,0 m, **forma sin fuente** (ámbar) | sin fuente (no es material) | — |
| `joint_type` | catálogo `junta`; si no, forma (`pead` → termofusión, resto → campana-espiga) | forma de catálogo | ver [tuberia.juntas](tuberia.juntas.md) | PEAD: sí (también electrofusión y mecánica); PRFV y Novaloc: no (manguito, no campana); hierro dúctil: sí | [R9 p. 4]; [R17 p. 17]; [R5 p. 6]; [R12 p. 7] |
| `specification` | especificación | (rótulo) | qué salió del catálogo y qué no | — | D22 |
| `socket_*`, `bell_*`, `spigot_*`, `gasket_*`, `bead_*` | forma | forma de catálogo | ver [tuberia.juntas](tuberia.juntas.md) §7 | — | — |
| `segments` | forma | (dibujo) | 24 | — | — |

La tabla de longitudes es una `forma` por material (`tabla_por: material`); `sin_fuente_en` lista las
claves sin fuente y solo los tubos que caen en ellas se muestran en ámbar («forma de la receta, sin
fuente»), sin catálogo o cuando el catálogo no publica la longitud. Desde el consejo del 01/12 (F20-05)
cada clave con fuente la cita con `fuente_en` (PVC [R1 p. 2], hierro dúctil [R13 p. 4], acero [R15 p. 9],
hormigón [R11 p. 2], PRFV [R17 p. 17]) y el inspector la muestra («forma de la receta, según …»); una
clave sin ninguna de las dos no carga.

**Despiece** (D24): `cuerpo` (tubos), `campana`, `cordon`, `junta`; detalle en
[tuberia.juntas](tuberia.juntas.md).

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | Los catálogos dan dos longitudes distintas: **total** (con campana) y **útil** (la que avanza la red). La receta tiene un solo `longitud_m` y no dice cuál es | [R4 p. 2]; [R11 p. 2]; [R1 p. 2] | campo de catálogo `longitud_util_m` (y `longitud_total_m` si se publica); la receta avanza con la útil; el skill `redes-catalogo` dice cuál leyó |
| P2 | PEAD: la forma de 12 m es una de dos barras (6 o 12 m) y los DN pequeños vienen en rollo (sin juntas cada 12 m) | [R9 p. 1]; [R10 p. 1] | la forma ya va en ámbar (consejo 30/11); **ticket propuesto:** valor `rollo` (sin juntas intermedias) en `longitud_m` del catálogo |
| P3 | Hormigón: forma 2,5 m frente a 2,44 m útil del único catálogo leído | [R11 p. 2] | **hecho (consejo 01/12, Q2):** 2,44 m con `fuente_en` de la ficha Concretec; preferir el catálogo del proyecto |
| P4 | `prfv` no está en la tabla de la forma: cae en `otro` (6 m) | [R17 p. 17] | **hecho (consejo 30/11):** `prfv` en la tabla con 6 m y su fuente |
| P5 | `asbesto_cemento`, `gres`, `fundicion`, `otro` sin fuente | — | **hecho:** en `sin_fuente_en`, se ven en ámbar |
| P6 | La receta distinguía `hormigon` y `hormigon_armado`; el catálogo (`Material`) solo tiene `hormigon` | `crates/redes-core/src/catalogue.rs` | **decidido (consejo 30/11, Q5):** el material es `hormigon` y «armado» es la clase; `hormigon_armado` se quitó de la receta del tubo, sin migración |
| P7 | PVC de pared estructural (Novafort) se une con anillo en el valle del corrugado y campana perfilada, distinta de la de pared compacta | [R6 p. 2]; [R5 p. 5] | ver [tuberia.juntas](tuberia.juntas.md) P2 |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Ficha técnica «Presión Espigo Campana (E/C)» (NTE INEN 1373) | Plastigama Wavin, Ecuador | Rev. 2021-11-07 | pp. 1–2 | https://mediahub.wavin.com/m/ae8fd19c04227a29/original/Ficha-Tecnica-Presion-Espigo-Campana.pdf |
| R2 | Manual técnico Tubosistemas PVC Presión | Pavco Wavin, Colombia | diciembre de 2023 (reemplaza 2019) | pp. 3, 5, 10, 19 | https://pavcowavin.com.co/download/10 |
| R3 | Manual técnico Tubería PVC C-900 | Wavin, México (www.wavin.mx) | sin fecha impresa leída | pp. 3, 5, 22 | https://mediahub.wavin.com/m/7485f59311c956cc/original/Manual-Tecnico-C900.pdf |
| R4 | Ficha técnica Grandes Diámetros (NTP ISO 1452-2, NTP ISO 4435) | Pavco Wavin, Perú | 3.ª edición, mayo de 2023 | pp. 2–3 | https://mediahub.wavin.com/m/b81b05984b218cd1/original/Ficha_Tecnica_Grandes_Diametros_Pavco_Wavin-pdf.pdf |
| R5 | Manual técnico Tubosistemas para alcantarillado Novafort y Novaloc | Pavco Wavin, Colombia | marzo de 2020 (reemplaza mayo de 2019); copia alojada por un distribuidor | pp. 5–6, 10, 39–41 | https://todovalvulas.com/wp-content/uploads/2024/02/Manual-Tecnico-Pvc-Alcantarillado-1.pdf |
| R6 | Ficha técnica de producto Tubo Novafort (ASTM F949, AASHTO M304) | Wavin, Centroamérica | sin fecha | pp. 1–4 | https://mediahub.wavin.com/m/1f684feffbf84e8f/original/Ficha-tecnica-Novafort-CA.pdf |
| R7 | Manual técnico Novafort | Wavin, México | sin fecha impresa leída | pp. 6, 9, 38 | https://mediahub.wavin.com/asset/cfed2b1c-df65-4dd9-8633-94563580a3e6/Ficha-tecnica-Novafort.pdf |
| R8 | Ficha «Tubería Corruval tipo B, uso alcantarillado» (NTE INEN 2059:2010) | publicada en el catálogo de Construex, Ecuador (la ficha no nombra al fabricante) | revisado 2015-08-02 | p. 1 | https://construex.com.ec/uploads/CexCatalog/pdf/15444802515c0ee5fb6ffbb6.99463141.pdf |
| R9 | Hoja de especificaciones técnicas Tubería PEAD | Amanco Wavin, México | © 2024 | pp. 1, 4 | https://mediahub.wavin.com/m/df09a674e6085a09/original/Ficha-Te-cnica-PEAD.pdf |
| R10 | Ficha técnica Tuberías Polietileno Alta Densidad (ISO 4427) | Tigre (la ficha no dice el país) | agosto de 2021 | pp. 1–2 | https://tigresite.s3.amazonaws.com/2022/01/ht9MK8DK-Ficha-Tecnica-Tuberias-PEAD-08_2021.pdf |
| R11 | Ficha técnica ES-CC-1032 «Tubos vibro-centrifugados» (ASTM C76M) | Concretec (país no leído en la ficha) | Rev. 5.0, 15/09/2016 | pp. 1–4 | https://connectamericas.com/sites/default/files/company_files/Tubos%20vibro-centrifugados.pdf |
| R12 | Canalizaciones en fundición dúctil para riego IRRIGAL | Saint-Gobain Canalización, España | sin fecha | pp. 1, 6–7, 11 | https://www.construmatica.com/archivos/27612/catalogo_irrigal.pdf |
| R13 | Catálogo de abastecimiento | Sertubi, España | sin fecha | pp. 3–4, 6, 9, 34 | https://construnews.com/archivos/27567/catalogo_de_abastecimiento_sertubi.pdf |
| R14 | Webinar «Sistemas de unión. Canalizaciones de fundición dúctil» | alojado en aguasresiduales.info (autor no leído) | sin fecha (cita EN 1092:2018) | pp. 7, 15–23 | https://www.aguasresiduales.info/media/images/ckfinder/userfiles/files/aguasresiduales-uniones-en-fd.pdf |
| R15 | NDC-PM-DA-046 Tuberías para acueducto | EMCALI EICE ESP, Colombia | versión 2.0, 9/03/2021 | pp. 9, 12–13 | https://www.emcali.com.co/documents/107516/125074/NDC-PM-DA-046.pdf |
| R16 | Folleto de tubería de acero para agua (español) | Northwest Pipe Company, EE. UU. | septiembre de 2019 | pp. 1–2 | https://www.nwpipe.com/app/uploads/2020/08/NWP-Engineered-Steel-Water-Pipe-Brochure-Sept-2019_SPANISH.pdf |
| R17 | Flowtite: características técnicas (ES) | Flowtite Technology / Amiantit | archivo «1901» (sin fecha impresa leída) | pp. 4, 17–18, 22 | https://www.flowtite.com/wp-content/uploads/1901_Flowtite_TechCharacteristics_ES.pdf |
| R18 | Guía de productos Amiblu | Amiblu Holding GmbH | Rev. 6, 07/2023 | pp. 2, 7–8 | https://www.amiblu.com/wp-content/uploads/Guia-de-productos-Amiblu.pdf |

**Fuentes pendientes** (buscadas, no se pudieron abrir o no se encontró el original):

- **Normas INEN** (NTE INEN 1373, 1374, 2059, 2360, 1744), **NTP ISO 4435/4427**, **NTC 1748/3722**,
  **ISO 4427, ISO 1452, ISO 2531, AWWA C900/C906/C950, ISO 10639, EN 1916, ASTM C76**: de pago o sin
  copia abierta; se citan solo a través de los catálogos que las nombran.
- **Plastigama Wavin, alcantarillado** (Novafort Ecuador, PEAD): la ficha de Novafort de Plastigama no
  apareció abierta; su página BIM pide registro.
- **Pavco Wavin Perú, ficha de PEAD** (septiembre 2025): el PDF es imagen; no se pudo leer el texto
  (el catálogo de demo ya la usa y declara la longitud no publicada).
- **Saint-Gobain PAM** (pamline.com): todas las fichas devolvieron 403; tampoco el catálogo del MAPA
  (certificado del servidor no válido).
- **Tubo de hormigón** de un fabricante de Ecuador, Colombia o México; **PEAD corrugado** de
  alcantarillado; **acero** con tabla de longitudes de un fabricante; **Tigre Ecuador** (403).
