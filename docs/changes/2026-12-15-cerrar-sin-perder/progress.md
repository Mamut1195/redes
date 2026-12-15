# Progreso: Cerrar la app sin perder la revisión

Rama de integración: por decidir en `construir` (hoy se trabaja en `auditoria/p1`; ver dependencia con C4)
Estación actual: plan
Siguiente paso: puerta 2 (aprobar el desglose) · lanza: Jonnathan · puerta pendiente: 2
Ronda de revisión: 0

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | listo | — | — |
| 02 | listo | — | — |
| 03 | listo | — | — |
| 04 | listo | — | — |
| 05 | listo | — | — |
| 06 | listo | — | — |
| 07 | listo | — | — |

## Notas
- Spec aprobada por Jonnathan el 15/12 (puerta 1).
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
- Archivos compartidos con C3/C4: `saving.rs` (C4), `project_io.rs` (C4), `api.rs` (C3, C4). C5 no
  toca `error.rs` ni el golden de `redes esquema`.

## Bitácora
### 2026-12-14
- Hecho: plan.md y tickets 01–07 desde la spec aprobada; diseño contra el código con codegraph.
- Verificado: `python tools/fabrica/documentos.py spec spec.md --tickets tickets --cobertura`.
- Siguiente: puerta 2.
- Bloqueos: orden respecto de C4 (pregunta en la puerta 2).
