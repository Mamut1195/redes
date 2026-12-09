# Dado o bloque de anclaje (`agua.dado_anclaje` · todos los subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `agua.dado_anclaje` | `codo`, `tee`, `tapon`, `reduccion` | **sin receta** (ticket P1) | aprobada por el usuario el 09/12, tras el consejo del 01/12 (F20-05) |

> Orientación, no verificación (D20, D4). El empuje y el tamaño del bloque los calcula el diseñador;
> la app no los calcula ni los comprueba (D4). Los rangos son lo que se construye según las fuentes;
> nunca son valores por defecto ni reglas. Método: [LEEME](LEEME.md). Fuentes leídas el 01/12/2026;
> referencias [R#] en §9.
>
> **Fuentes:** regionales de Perú (OPS/CEPIS de Lima) y Colombia (EMCALI, Pavco Wavin); de producto,
> Pavco Wavin, Wavin/Amanco México y Saint-Gobain PAM España. **Ninguna tabla de bloques por DN y
> ángulo se pudo leer**: las de OPS (Anexo 1), EMCALI (Anexos 3.1 y 3.2) y Pavco (p. 28) son imágenes.

## 1. Qué es

EMCALI lo define como «apoyo de una tubería para soportar los empujes hidráulicos o para redistribuir
esfuerzos al terreno» [R3 §4.1, p. 5]. Es un macizo de concreto vaciado contra el terreno inalterado
detrás de un accesorio de una tubería a presión con juntas que no resisten tracción.

| Subtipo | Dónde | Empuje, según la fuente (lo calcula el diseñador) | Fuente |
|---|---|---|---|
| `codo` | cambio de dirección horizontal, vertical o compuesto | T = 2·P·A·sen(θ/2) | [R3 §6.1, p. 5; §6.2.1, pp. 6–7] |
| `tee` | derivación | T = P·A, con A el área de la derivación | ídem |
| `tapon` | extremo ciego | T = P·A | ídem |
| `reduccion` | cambio de diámetro | T = P·(A1 − A2) | ídem |

## 2. Cuándo se usa y cuándo no

- **Se usa:** la especificación OPS dice que «debe proyectarse bloques de anclaje en todos los
  accesorios», con dimensiones según la presión, el diámetro, el terreno y el tipo de accesorio [R1
  §6.6 b, p. 10]. Pavco, tomando el Handbook de Uni-Bell, dice que «debe proveerse empotramiento
  externo en todas las tees, curvas, tapones, válvulas» [R4 p. 28]. Saint-Gobain PAM añade conos,
  derivaciones y desagües, porque las juntas automáticas no resisten tracción [R6].
- **No se usa:** con juntas acerrojadas, bridadas o soldadas y su memoria de cálculo [R3 §6.1, §6.3.3];
  PAM da longitudes acerrojadas por el método de DIPRA [R6].
- **En pendiente:** EMCALI pone los bloques «tras las campanas, que están dirigidas aguas arriba» cuando
  la pendiente supera el ángulo de rozamiento suelo–tubo; no da un espaciamiento fijo [R3 §6.4, p. 14].
  No hay subtipo de registro para este caso (ticket P3).
- **Válvulas:** las fuentes también anclan válvulas e hidrantes [R4 p. 28]; el registro no tiene subtipo
  `valvula` (ticket P3).
- **Cómo lo distingue el agente de ingesta:** «dado», «bloque de anclaje», «atraque» o «macizo» junto a
  un accesorio; el subtipo es el del accesorio. Si la entrega trae el volumen o el largo, los copia; si
  no, no los calcula.

## 3. Partes y materiales reales

| Parte | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Bloque | concreto simple: «anclajes y solados: 100 kg/cm²», «dados: 140 kg/cm²» (OPS); 21 MPa (3000 psi) con armadura mínima si hace falta (EMCALI) | — | [R1 §6.8.1, pp. 13–14]; [R3 §6.3.1.3, p. 12] |
| Separación accesorio–concreto | película de polietileno o geosintético entre la pieza y el concreto | — | [R2 §6.6, p. 15]; [R5 p. 8] |

## 4. Rangos habituales

| Medida | Según la fuente | Depende de | Fuente |
|---|---|---|---|
| Volumen mínimo | EMCALI: volumen del bloque ≥ 0,1·E/D | empuje | [R3 p. 11] |
| Área de apoyo | EMCALI: E/σ' | suelo | [R3 p. 11] |
| Factor de seguridad | deslizamiento y volcamiento ≥ 1,50 | — | [R3 p. 11] |
| Rozamiento concreto–suelo | arcilla húmeda 0,30; arcilla seca 0,50; arena 0,40; grava 0,60 | suelo | [R3 tabla 1, p. 10] |
| Coeficiente K del empuje (PAM) | 1 en válvulas, bridas ciegas, tes y conos; 1,414 en codo de 90°; 0,765 en 45°; 0,390 en 22°30'; 0,196 en 11°15' | ángulo | [R6] |
| Relleno sobre el anclaje | EMCALI: mínimo 1,0 m en sus medidas tipo para DN ≤ 10" y 150 PSI | — | [R3 p. 10] |
| Fraguado o curado antes de la prueba | OPS: 7 días como mínimo; Pavco y Wavin: al menos 3 días. La ficha no elige | — | [R1 §6.7.3, p. 12]; [R4 p. 36]; [R5 p. 8] |

**El diseñador lo declara; la app no lo usa:** presión de prueba, empuje, área y volumen del bloque, y
el empuje dinámico (despreciable para V < 4 m/s según EMCALI) [R3 pp. 6–8].

## 5. Cómo se construye

- Contra suelo inalterado: «la resistencia pasiva del suelo solo se debe considerar en suelos
  inalterados» [R3 §6.1, p. 6].
- La especificación OPS dice que al colocar el anclaje «los extremos del accesorio no queden
  descubiertos» [R1 §6.6 c, p. 10]; Wavin/Amanco pide envolver la mayor parte del accesorio «pero no en
  su totalidad» [R5 p. 8]. Las dos frases se citan tal cual.
- Para la prueba a zanja abierta, accesorios anclados y uniones al descubierto [R1 §6.7.3, p. 12].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| DN | `diametro_nominal` | sí (receta futura) | sin receta hoy |
| Ángulo (codo) | `angulo` | sí (`codo`) | ídem |
| Largo del bloque | `largo` | sí | ídem |
| DN de salida (reducción) | `dn_salida` | sí (`reduccion`) | ídem |
| Volumen de hormigón | `volumen_hormigon` | no | `—`; nunca se calcula |
| Ancho y alto del bloque | **no existen** | — | ticket P2 |

## 7. Medidas de la receta: clase y origen

No hay receta. El dado se ve hoy con la pieza de respaldo del registro.

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia | Fuente | Propuesta |
|---|---|---|---|
| P1 | No hay receta del dado | [R3]; [R4 p. 28] | receta `build_thrust_block`: macizo detrás del accesorio con sus medidas como dato del diseño, alrededor del accesorio horneado |
| P2 | Con `largo` solo no se dibuja el bloque | — | atributos `ancho` y `alto` en `agua.dado_anclaje` |
| P3 | Faltan los anclajes en pendiente y los de válvula | [R3 §6.4, p. 14]; [R4 p. 28] | subtipos `pendiente` y `valvula` (lo decide el usuario) |
| P4 | Las tablas por DN y ángulo son imágenes | [R1 anexo 1]; [R3 anexos 3.1–3.2]; [R4 p. 28] | leerlas a mano y citarlas como referencia, nunca como valor por defecto |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Especificaciones técnicas para líneas de conducción e impulsión de sistemas de abastecimiento de agua rural (OPS/CEPIS/04.106) | OPS/CEPIS-UNATSABAR, Lima | 2004 | §6.6–6.8.1, pp. 10–14 | https://sswm.info/sites/default/files/reference_attachments/TIXE%202004.%20Esp%20tec%20para%20lineas%20de%20conduccion%20e%20impulsion.pdf |
| R2 | Especificaciones técnicas para la implementación de redes de distribución en sistemas rurales (OPS/CEPIS/05.147) | OPS/CEPIS, Lima | 2005 | §6.6, p. 15 | https://sswm.info/sites/default/files/reference_attachments/OPS%202005%20a.%20Especificaciones%20tecnicas.pdf |
| R3 | NDI-SE-AA-017 Criterios de diseño de anclajes, apoyos y soportes en redes de acueducto y alcantarillado | EMCALI EICE ESP, Colombia | v1.0, 30/04/2014 | pp. 2–16 | https://www.emcali.com.co/documents/107516/125162/NDI-SE-AA-017.pdf |
| R4 | Tubosistemas para acueducto PAVCO, manual técnico | Pavco Wavin, Colombia | sin fecha visible | pp. 28, 36 | https://pavcowavin.com.co/download/7 |
| R5 | Recomendaciones de almacenamiento e instalación, tuberías Biaxial (PVC-O) | Wavin/Amanco, México | 2025 | p. 8 | https://mediahub.wavin.com/m/4a485a941f9e0c97/original/Recomendaciones-Biaxial.pdf |
| R6 | «Anclajes para uniones de accesorios en canalizaciones de fundición dúctil» | Saint-Gobain PAM España (en Interempresas) | 21/09/2021 | artículo completo | https://www.interempresas.net/Agua/367468-Anclajes-para-uniones-de-accesorios-en-canalizaciones-de-fundicion-ductil.html |

**Fuentes pendientes:**

- Tablas de bloques por DN y ángulo de OPS (Anexo 1), EMCALI (Anexos 3.1 y 3.2) y Pavco (p. 28): imágenes.
- **RAS Res. 0330 de 2017** sobre anclajes: no se llegó al texto.
- **MAPAS «Conducciones»**: más de 10 MB, no descargado. **CPE INEN 5**, **OS.010**: sin copia abierta.
- Catálogo de **Saint-Gobain PAM** (pamline.com): 403.
