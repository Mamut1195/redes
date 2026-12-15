# Progreso: Cerrar la app sin perder la revisión

Rama de integración: `auditoria/p1` (C4 ya construido y revisado en ella; tickets en serie en este checkout, una compilación a la vez)
Estación actual: entregado el 15/12 (puerta 3 aceptada; fusión local en main)
Siguiente paso: ninguno; sigue la épica 14 del ROADMAP (C7–C15) · lanza: agente · puerta pendiente: 1
Ronda de revisión: 2

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido | `auditoria/p1` | `ce0cc3c` |
| 02 | construido | `auditoria/p1` | `1e11b5b` |
| 03 | construido | `auditoria/p1` | `7ca7a32` |
| 04 | construido | `auditoria/p1` | `a0d949d` |
| 05 | construido | `auditoria/p1` | `a0d949d` |
| 06 | construido | `auditoria/p1` | `a0d949d` |
| 07 | construido | `auditoria/p1` | `6ab1530` |

## Notas
- Spec aprobada por Jonnathan el 15/12 (puerta 1); desglose aprobado (puerta 2).
- Paso 0 (C3-R1, commit `c3894f7`): las mutaciones `ifc-etapa-en-blanco`, `ifc-etapa-inventada` e
  `ifc-etapa-decimal-entera-ignorada` reapuntadas a `stage_of` de `ifc_scene.rs`; `-Comprobar` (1050
  patrones aplican) y `-Solo` de cada una: detectadas.
- Cierre hoy: `on_close`/`on_quit` en `main()` de la app llaman a `State::finish_saving`, que solo
  espera `Saver::wait`; `dirty` y `edits` viven en `State`; `apply_save` limpia `dirty` solo si
  `edit == edits`.
- `Saver::finish_running` hace `resume_unwind` del pánico del escritor; `Saver::with_writer` permite
  un escritor de prueba.
- La revisión del proyecto sube en cada `commit` (`Project::revision`); número de cambios del rescate =
  revisión del proyecto del rescate − `revision_base`.
- La poda de sidecars está en `terrain_file::remove_stale` y `ortho_file::remove_stale`, llamadas al
  final de `project_io::save_in`; el nombre `x.redes.rescate` no lo confunden con un sidecar.
- Las teclas: `keyboard::on_key`; `search::is_search_chord` muestra cómo reconocer `Ctrl`+letra
  (`Key::Command` o `Key::Text` con `ctrl`/`cmd`). Rune deja las teclas de un campo con foco al campo.
- Etiquetas de mutación reservadas: `rescate-nucleo` (01), `guardado-panico` (02), `atajos` (03),
  `rescate-cierre` (04), `rescate-abrir` (05), `rescate-viejo` (06). `scripts/mutar.ps1` lleva BOM.
- UX-04 de C4 (`2026-12-15-un-solo-escritor-r1-UX-04`): la spec no lo cubre. C5 lo deja sin pérdida
  (tras el rechazo la barra dice que al cerrar los cambios quedan en el rescate; al reabrir se ofrece
  como de otra revisión: Conservar o Descartar), pero cada Guardar sigue rechazándose hasta cerrar:
  propuesta abierta A47 en docs/22. El hallazgo queda abierto.
- Choque STANDARDS/spec: STANDARDS (FIA) decía que un pánico de hilo se propaga con `resume_unwind`;
  la spec (FIA-06) pide `E_INTERNO` con la ventana viva. Manda la spec aprobada (decisión D148):
  STANDARDS dice ahora la excepción del guardado de la app.
- Pruebas en rojo: para 01 la salida sin el arreglo está en la primera corrida de mutación (una
  sobreviviente que llevó al caso nuevo de esquema); para 02–06 el código y la prueba se escribieron
  juntos y la prueba sin el arreglo es cada mutación de `evidencia/NN-mutar-*.txt` (quita el arreglo
  y la prueba falla). Los tickets se comprobaron juntos con un `check` y se commitearon por separado:
  los commits intermedios no se compilaron uno a uno.
- Tras Recuperar la vista (cámara, selección, capas, cinta) sigue como estaba: `recover_rescue`
  intercambia esos campos con la ventana nueva.
- Captura del diálogo (`out/c5-rescate/rescate-dialogo.png`, La Esperanza con su rescate, `--script`
  vacío `--at 1.0`): con el detalle **Alto** (la luz de F18-19) la leyenda «Cota del terreno» se pinta
  encima del diálogo y el velo no se ve; con `REDES_DETALLE=bajo`
  (`out/c5-rescate/rescate-dialogo-bajo.png`) el diálogo queda encima, como debe. Es del pase de luz
  (`lighting.rs`: los paneles marcados y el texto se componen después de la interfaz), no de C5, y
  afecta a cualquier modal sobre la leyenda: observación para `revisar`, sin arreglo aquí.
- La cruz y Escape del diálogo no eligen: el rescate sigue esperando y la barra dice «Elija primero…».
- Archivos compartidos con C3/C4: `saving.rs` (C4), `project_io.rs` (C4), `api.rs` (C3, C4). C5 no
  toca `error.rs` ni el golden de `redes esquema`.

## Bitácora
### 2026-12-14
- Hecho: plan.md y tickets 01–07 desde la spec aprobada; diseño contra el código con codegraph.
- Verificado: `python tools/fabrica/documentos.py spec spec.md --tickets tickets --cobertura`.
- Siguiente: puerta 2.
- Bloqueos: orden respecto de C4 (pregunta en la puerta 2).

### 2026-12-15
- Hecho: tickets 01–07 en serie en `auditoria/p1` (Paso 0 en `c3894f7`). 04, 05 y 06 van en un solo
  commit porque comparten `rescue_window.rs` y la integración en `main.rs`.
- Verificado: `scripts/check.ps1 -Completo` en verde (1753 pruebas; duración sin verificar: la salida no se guardó) sobre el árbol de 01–07
  antes de dos retoques de `rescue_window.rs` («1 cambio» en singular; la cruz y Escape dicen
  «Elija primero…»). Sobre el commit final `6ab1530` el `-Completo` se cortó por falta de memoria del
  equipo (lo detuvo el agente, no falló): pasaron formato, documentos, registro, clippy (18 avisos, la
  línea base) y los 16 primeros binarios de prueba (`evidencia/07-check-completo-cortado.txt`); las
  11 pruebas de `rescue_window` y la de la demo pasan aparte. Falta repetir `-Completo` en `revisar`.
- Mutación: `mutar.ps1 -Solo` de las seis etiquetas de C5 sin sobrevivientes
  (`evidencia/01…06-mutar-*.txt`, 31 mutaciones); `mutar.ps1 -Comprobar`: los 1081 patrones aplican;
  banco `banco_rescate` (`evidencia/07-banco-rescate.txt`, docs/21 §4.40).
- Demo: `scripts/demo.ps1 rescate` grabada antes de los commits (árbol con cambios, sin los dos
  retoques): file:///C:/Users/Jonnathan/.fabrica/demos/redes/2026-12-15-cerrar-sin-perder/rescate.mp4
  — regrabada sobre `18ca052` (ver «Cierre de 07»).
- Abierto: A47 (UX-04 de C4) y la luz del detalle Alto sobre los modales (observación).
- Cierre de 07 (tras C4-R3, commit `18ca052`): `scripts/check.ps1 -Completo` en VERDE sobre `18ca052`
  (1754 pruebas en 87 binarios; extracto en `evidencia/07-check-completo.txt`, que trae los tiempos
  por paso). Demo `rescate` regrabada sobre `18ca052` (con los dos retoques de `rescue_window.rs`):
  file:///C:/Users/Jonnathan/.fabrica/demos/redes/2026-12-15-cerrar-sin-perder/rescate.mp4; el árbol
  solo tenía sin commit este progress.md y la evidencia. A 1,5 s se ve el diálogo «Hay una revisión sin
  guardar» con Recuperar y Descartar (`evidencia/07-demo-rescate-dialogo.png`); el último fotograma
  ya es el después: PZ-001 observado y la barra «Guardado» (`evidencia/07-demo-rescate-ultimo.png`).
  Observación para `revisar`: el texto dice «quedaron 1 cambio» (verbo en plural con «1 cambio»).

