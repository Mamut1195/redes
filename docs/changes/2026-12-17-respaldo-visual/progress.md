# Progreso: Respaldo visual (VR-04, VR-05, VR-06, VR-07)

Rama de integración: `cambio/respaldo-visual`
Estación actual: construir (puerta 2 aprobada el 17/12: desglose tal cual, dudas 1–5 según la recomendación)
Siguiente paso: adversario corto de la segunda pasada del 03; después ticket 04 y luego el 09 · lanza: agente · puerta pendiente: ninguna hasta revisar
Ronda de revisión: 0

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido | cambio/respaldo-visual | e8b66b01 |
| 02 | construido | cambio/respaldo-visual | 50a415f6 |
| 03 | construido (falta adversario de la segunda pasada) | cambio/respaldo-visual | ee2908be |
| 04 | listo | — | — |
| 05 | listo | — | — |
| 06 | listo | — | — |
| 07 | listo | — | — |
| 08 | listo | — | — |
| 09 | listo | — | — |

## Notas
- Entrada: `out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2b, 3 y 4) y docs/18 §VR.
- La cadena versionada de `demo/` está horneada (VR-03): las pruebas y capturas de los respaldos
  usan la cadena de `redes proyecto cadena` sin hornear (en el núcleo, la cadena sin biblioteca).
- Puntos del código vistos al escribir la spec: los tubos estáticos de la GPU tienen dos niveles
  (seis caras y tres), el pintor ya tiene el de 12 caras con junta; el recorte en accesorios,
  válvulas, llaves e hidrantes es 0 y en la reja el de un pozo redondo; el respaldo de accesorio es
  más delgado que el diámetro exterior del tubo; `cambio_direccion` da `no_evaluable` en una válvula
  sin catálogo; el respaldo de la reja es un marco sin canal.
- Las notas de dibujo de accesorios tienen pruebas con igualdad exacta: la spec no añade notas a
  los accesorios, solo a la válvula en un quiebre y a la reja.

## Bitácora
### 2026-12-17
- Hecho: spec en borrador con 20 CA y dos decisiones abiertas (D-1 umbral del aviso, D-2 largo del
  canal de la reja).
- Verificado: `python tools/fabrica/documentos.py spec docs/changes/2026-12-17-respaldo-visual/spec.md` → «documentos en orden», salida 0.
- Siguiente: puerta 1.
- Bloqueos: ninguno.
- Puerta 1 aprobada (D-1 (a), D-2 (a); la marca ámbar se ve siempre).
- Hecho (plan): `plan.md` y 8 tickets en serie (01 tubo cercano GPU · 02 normales lisas · 03 accesorio
  con bocas · 04 rótula · 05 aviso de la válvula · 06 marca ámbar y PARIDAD · 07 reja en su canal ·
  08 cierre); zonas sensibles marcadas para un adversario corto por ticket; 5 dudas para la puerta 2.
- Verificado: `python tools/fabrica/documentos.py spec … --tickets …/tickets/` → «documentos en orden», salida 0.
- Siguiente: puerta 2.
- 17/12, decisión de Jonnathan: los tickets que tocan zonas sensibles (los marca el plan) llevan un adversario corto con el binario real al terminar, antes del siguiente ticket (skill `construir`, paso 3).
- 17/12, TRASPASO (contexto lleno): ticket 01 a medias, en commit de traspaso (NO pasa check: el banco de 20k supera el tope de bytes por objeto y el del primer cuadro; cifras en `evidencia/01-antes.md` y `evidencia/01-despues.md`). Pendiente decisión de Jonnathan. Recomendación del orquestador: (1) malla cercana solo con tubos (no repetir calles/manzanas) y medir; (2) si no alcanza, malla cercana solo en celdas cerca de la cámara (cargar al acercarse); corregir CA-01 «a 200 m seis caras» a «~40 m» sin tocar umbrales F21-12. Faltan en el 01: mutar -Solo de 4 mutaciones nuevas, check, captura --snap, adversario corto. Huella del .glb distinta en debug y release: una constante por perfil.
- 17/12, RETOMA (sesión nueva): el orquestador lanza el paso (1) de la recomendación, que no toca ningún umbral ni la spec: la malla cercana lleva solo los tubos (lo que no es tubo se guarda una vez por celda) y se vuelve a medir. El paso (2) y la corrección de CA-01 (200 m → ~40 m) siguen pendientes de Jonnathan.
- 17/12, resultado del paso (1), commit `418562cf`: NO alcanza. El banco no trae calles ni manzanas, así que lo repetido no pesaba nada; todo el exceso son los tubos cercanos (pared de 12 caras y juntas). Siguen sin cumplirse el tope de bytes por objeto y el del primer cuadro; armar y memoria cumplen. Cifras en `evidencia/01-despues.md`, segunda versión. Niveles reales de la celda de TB-110/TB-111: cercano ↔ seis caras a ~27 m, seis ↔ tres a ~71 m (a 200 m ya dibuja tres caras). Verde: `respaldo_visual` (CA-01 a 40 m, CA-05) y `scene3d`. Sin correr: check, mutar -Solo, captura, adversario corto.
- 17/12, DECISIÓN de Jonnathan: (a) la malla cercana se arma solo en las celdas cerca de la cámara; CA-01 pasa de «200 m» a «40 m» en la spec y en el ticket 01 (los umbrales de F21-12 no se tocan). Avisa que quizá los topes no sean alcanzables: si (a) tampoco los cumple, se vuelve a preguntar con cifras.
- (Resuelto) Bloqueo anterior: decisión de Jonnathan (plan, Dudas 5): (a) malla cercana solo en celdas cerca de la cámara, o (b) junta instanciada y pared con vértices compartidos (estimado, sin verificar); y corregir CA-01 de 200 m a ~40 m.
- 17/12, tercera versión (opción a), commit `02c690d9`: la malla cercana se arma por celda cuando el plan la pide y se suelta después, con tope por plan y de memoria. El banco en release pasa (bytes por objeto y memoria como en `main`); el primer cuadro, medido lado a lado con `main`, queda dentro del tope, pero contra la cifra absoluta de `01-antes.md` está en el filo según la serie (la máquina medía más lento): cifras en `evidencia/01-despues.md`, tercera versión. 16 mutaciones con `-Solo` detectadas; captura `out/respaldo-visual/01-vl110-cerca-gpu.png` con su `.commit`. `check` del implementador en verde salvo el lint de mediciones de este archivo, corregido aquí. Falta: `check` entero y adversario corto (remide `main` y rama juntos; el binario de `main` usado venía de la sesión anterior, sin verificar su procedencia). Solo una prueba nueva se vio en rojo antes del código; el resto lo acreditan las mutaciones.
- 17/12, adversario corto del 01 sobre `688d7b94`: no lo rompió. `check` rápido verde, banco en release dentro de los topes, primer cuadro lado a lado con `main` recompilado dentro del tope en dos series, salidas de CA-05 idénticas byte a byte, capturas de cerca deterministas, juntas a la separación del material (cifras en su informe, pendientes de pasar a `evidencia/01-despues.md`). Hallazgo H1 (reproducido en el núcleo, no alcanzable hoy desde la app): `LodMemory` distingue escenas por la dirección de `scene.vertices`, y una escena nueva suele nacer en la dirección de la anterior; la prueba `the_near_pipes_of_another_scene_are_not_drawn` pasa solo porque las dos escenas viven a la vez. Vuelve al implementador dentro del ticket 01 junto con: la cifra de juntas por tramo de la evidencia, y el orden del tope de memoria frente a «la primera celda siempre se arma» (sospechado). Sin comprobar: ventana interactiva y `--video` con celdas en espera.
- 17/12, commit `e8b66b01`: arreglados los tres puntos del adversario (H1: la memoria distingue escenas por un contador de generación y no por su dirección; la celda de mayor prioridad se arma aunque pase el tope de memoria; la evidencia corrige las juntas y recoge el informe del adversario). `check` en verde y 4 mutaciones con `-Solo` detectadas, según el informe del implementador (no están en `evidencia/`). Sin correr: `check -Completo`, el primer cuadro después de `e8b66b01`, la ventana interactiva y `--video` con celdas en espera; quedan para `revisar`.

### 2026-12-18
- Decisión de Jonnathan: el ticket 01 queda construido en `e8b66b01` sin otra pasada del adversario; se lanza el ticket 02 (normales lisas).
- Siguiente: ticket 02, implementador nuevo en la rama, sin worktree; al terminar, adversario corto si toca zona sensible.
- Bloqueos: ninguno.
- Ticket 02, commits `2648786e` (código) y `df4230e7` (evidencia): `parts::Tri` lleva normal y color por esquina (`round`) solo en paredes redondas y en el tubo cercano; tapas, discos, cajas y caras de bridas y losas conservan la de su cara. `.glb` y huellas sin cambios. Dos pruebas de CA-02 vistas en rojo antes del código; 3 mutaciones nuevas con `-Solo`, cero sobrevivientes; `check` rápido en verde, según el informe del implementador. Banco en release dentro de los topes del 01 (cifras en `evidencia/02-despues.md`). Capturas `out/respaldo-visual/02-vl110-cerca-gpu.png` y `02-vl110-cerca-cpu.png`: GPU lisa, CPU por cara. Sin correr: huella del `.glb` en release, primer cuadro `--snap --scene iso` con 20 000 tramos, costo de armar la malla cercana al acercarse.
- Dudas del 02 para Jonnathan: (1) TQ-001 en la cadena sin hornear es cámara rectangular, no tiene pared redonda (la prueba usa TQ-002); (2) el pintor solo rellena polígonos de un color, así que «la GPU y el pintor sombrean igual» no se cumple: la CPU sigue por cara; (3) a 2,5 m de VL-110 no cae ninguna junta (cada 6 m en PVC), y el CA-03 pide «tubos redondos con su junta»; (4) toda pared redonda de las piezas de respaldo sale lisa (bordes de bridas, solera, cono del pozo, barras), como en `shade_round` de las recetas horneadas.
- Adversario corto del 02 sobre `7ea2b521`: sin bloqueantes. `check` rápido en verde y las 3 mutaciones del ticket detectadas, según su informe. Sonda de normales sobre primitivas extremas, las 21 familias de la cadena y la escena GPU completa: 0 NaN, 0 sin normalizar, 0 hacia dentro. Hallazgo H2 (no bloquea, hueco de prueba): las pruebas del CA-02 miden el ángulo sin sentido (`.abs()`), así que sobrevive la mutación que quita el volteo de la normal en `round_tri` (`if false && towards_face < 0.0`); con ella, 11 448 esquinas de la cadena quedan hacia dentro (paredes interiores de pozos, filtro, `tubo`, `tronco_excentrico`). Arreglo propuesto: exigir que la normal de cada esquina mire al lado de su cara y añadir la mutación a `mutar.ps1`. Sin correr por el adversario: banco en release, huella del `.glb` en release, primer cuadro iso, capturas, `check -Completo`. La cadena no trae hidrante: sin probar.
- 18/12, decisiones de Jonnathan (acepta las recomendaciones): capturas `02-vl110-cerca-gpu.png` y `02-vl110-cerca-cpu.png` aprobadas; (1) CA-02 nombra TQ-002; (2) la vista lisa es solo de la GPU, el pintor sigue por cara; (3) la junta se comprueba en una captura GPU a 12 m; (4) toda pared redonda de las piezas de respaldo sale lisa. Spec, plan y ticket 02 corregidos. Pasada corta del 02: prueba del sentido de la normal y su mutación (H2), y la captura a 12 m.
- Pasada corta del 02, commits `327f3ac0` y `50a415f6`: las pruebas del CA-02 exigen que la normal de cada esquina mire al lado de su cara, incluida la pared interior de PZ-301; rojo visto con la mutación de H2 (falla en PZ-301); mutación `pared-interior-iluminada-por-dentro` detectada con `-Solo`; `check` rápido en verde, según el informe del implementador. Captura `out/respaldo-visual/02-vl110-junta-12m-gpu.png` (binario de `2648786e`; desde ese commit solo cambió `tests/respaldo_visual.rs`): tres juntas y el tubo liso entre ellas, pendiente del visto de Jonnathan. Ticket 02 construido; sin correr: `check -Completo` y la captura a 12 m con `--cpu`.
- Siguiente: ticket 03 (accesorio con bocas), implementador nuevo en la rama; al terminar, adversario corto (zona sensible `pipe_layout`).
- Ticket 03, commits `20f11667` (código, pruebas, mutaciones, GLOSSARY) y `839ed7a9` (evidencia): codo, tee, cruz, reducción y unión de respaldo con una boca por pata (`parts::fitting_leg_m`, largo de pata sin cambio) y el tubo recortado en ella; pata 1,15 veces el tubo más ancho dibujado (`ConnectedPipes::widest_drawn_pipe_mm`), proporción de dibujo. Válvulas, llaves, hidrantes, símbolo «sin dato», bridas y tapón siguen al centro; accesorio horneado con su ancla. `piece_inputs` toma `drawing_bore_m` de `port_frame` para no cerrar un ciclo. Pruebas de CA-06, D45 y nodos cercanos vistas en rojo; ninguna prueba existente cambiada; 8 mutaciones con `-Solo`, cero sobrevivientes; `check` rápido en verde; solo cambia la huella del `.glb` (resembrada en depuración y release). Todo según el informe del implementador; banco en `evidencia/03-despues.md` (la red del banco no trae accesorios). Capturas `03-ax002-iso.png`, `03-ax002-planta.png`, `03-ax001-iso.png`, pendientes de Jonnathan. Sin medir: costo del recorte en una red con muchos accesorios.
- 18/12, pregunta de Jonnathan sobre los cuadros del tubo a 12 m: son las juntas del nivel cercano, `caja` alineada a los ejes del mundo en `parts::tuberia_de_material` (la misma del pintor, que la spec deja fuera de alcance). Pendiente su decisión.
- Adversario corto del 03 sobre `448ecb97` (sonda en release sobre `drawn_axis` y `pieza_con_detalle`, cifras en `evidencia/03-adversario.md`): `check` rápido en verde, sin NaN, paridad GPU/pintor/selección/glTF por `drawn_axis`, sin ciclo. Lo rompió en tres casos, que vuelven al implementador dentro del ticket 03: H1 (FIA) codo con ángulo declarado distinto del de sus tubos: el tubo se recorta hacia su propia dirección y queda a unos 4 cm del cuerpo, suelto (`fallback_wall_offset`); también una tee con ramal a 60°. H2 un tubo con primer tramo vertical en un accesorio se recorta en planta y queda a 0,38 m del cuerpo (`trim_ends`). H3 (REN) el recorte llama a `connected_pipes` por cada extremo y crece O(n²): con 8 000 accesorios la escena pasa de 393 a 1 276 ms (tope 1 000) y la rejilla de selección de 4 a 294 ms (cifras en `evidencia/03-adversario.md`). Menor: la guarda `axis_lift_mm(n, pipes)?` de `fallback_fitting_mouth_m` sin mutación.
- Segunda pasada del 03, commit `ee2908be`: H1 (el tubo se recorta en la boca solo si en planta va por una pata, tolerancia 4°; si no, llega al centro), H2 (primer tramo sin largo en planta: sin recorte) y H3 (índice nodo → tramos `p.tramos_de`). Rojo visto en los tres; 8 mutaciones nuevas y la guarda `axis_lift_mm` cubierta, cero sobrevivientes; `check` rápido en verde; huellas y capturas sin cambio, según el informe del implementador. Escala con 8 000 accesorios en `evidencia/03-despues.md`. La prueba `a_bend_whose_pipes_turn_another_angle_still_trims_them_at_its_mouth` (de este ticket) pasa a `a_pipe_along_no_leg_of_its_fitting_runs_into_its_body`. Sin correr: `check -Completo`.
- Hallazgo ajeno al cambio: en HEAD, `mutar.ps1 -Comprobar` falla porque el patrón de `tubo-sin-inclinar` aparece dos veces en `scene3d.rs`; `check` no lo comprueba. Va al registro de hallazgos.
- 18/12, decisiones de Jonnathan («hazlo», «apruebo»): (1) la FIA de spec, plan y ticket 03 se alinea con H1 y H2; (2) ticket nuevo 09, formas del respaldo (codo curvo con `radio_curvatura` y junta en anillo coaxial), CA-21 a CA-23, después del 04 y antes del 08; la spec saca la forma de la junta de «fuera de alcance». Las capturas `03-ax001-iso.png` y `02-vl110-junta-12m-gpu.png` se rehacen en el 09. Adversario corto de la segunda pasada del 03 lanzado.
