# Progreso: Paridad CLI–app

Rama de integración: — (se crea al aprobar el plan)
Estación actual: plan (spec aprobada en la puerta 1 el 17/12: D-1 (a), D-2 (a))
Siguiente paso: plan y tickets · lanza: agente · puerta pendiente: 2
Ronda de revisión: —

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|

## Notas
- Entrada: inventario `docs/audits/2026-12-15-paridad-cli-app/auditoria.md` (102 filas) más lo que
  añadió «Vista de cerca» (notas de colocación del elemento y discrepancia de apoyo en el inspector,
  `cinta-halo`, `btn-acercar`, preferencia D152).
- Decisiones abiertas en la spec: D-1 (nombres de `red`) y D-2 (enmienda de D148 para leer el rescate).
- Para el plan: hoy `writes_files_while_running` (CLI) trata toda suborden de `proyecto` salvo
  `info` y `aprobar` como escritora; `historial` y `rescate` deben entrar como de solo lectura (CA-27).
- Para el plan: varias filas del inspector (Este, Norte, Desde, Hasta, cotas…) se arman con
  `value_row` sin clave; la guardia PARIDAD necesita claves nuevas (CA-24, CA-25).
- Para el plan: `piece_lines`/`adaptable_lines` (app, `piece_labels.rs`), `weight_row`,
  `flume_function_text`, `survey_density_row` y `history_rows` viven en la app; bajan al núcleo
  detrás de `api` para que la CLI los use.
- La auditoría dice que el árbol pone `comun.*` en la red de sus tramos; el código de hoy
  (`NetworkLayer::of`) clasifica solo por el prefijo de la familia. La spec sigue el código (D-1).

## Bitácora
### 2026-12-17
- Hecho: spec en borrador (CA-01…CA-29, dos decisiones abiertas con recomendación).
- Verificado: `python tools/fabrica/documentos.py spec docs/changes/2026-12-17-paridad-cli-app/spec.md`.
- Siguiente: puerta 1.
- Bloqueos: ninguno.
