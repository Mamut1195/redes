# Progreso: Un solo escritor por `.redes` y manifiesto de la biblioteca bajo cerrojo

Rama de integración: `auditoria/p1` (tickets en serie en este checkout: una compilación a la vez, sin worktrees)
Estación actual: construir
Siguiente paso: terminar los tickets 01–05 · lanza: agente · puerta pendiente: 3
Ronda de revisión: 0

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido | auditoria/p1 | (ver bitácora) |
| 02 | construido | auditoria/p1 | (ver bitácora) |
| 03 | construido | auditoria/p1 | (ver bitácora) |
| 04 | construido | auditoria/p1 | (ver bitácora) |
| 05 | listo | — | — |

## Notas
- Spec aprobada por Jonnathan el 15/12 (puerta 1); desglose aprobado (puerta 2) con las respuestas:
  archivo de cerrojo vacío aceptado; «no es proyecto» se mira por la cabecera; una orden larga hace
  fallar a otra con `E_IO_BLOQUEADO` y pista; poda fallida tras guardar → error con pista.
- Cerrojo actual: `FileLock` (create_new, no toma el de un muerto) solo para manifiestos; el `.redes`
  lleva cerrojo propio del SO (`File::try_lock`, Rust 1.95 en la máquina). Ver plan.md, Diseño 1.
- `run` de la CLI ya decide guardar por `p.revision != revision_on_disk`; `crear` usa el mismo `save`.
- La app construye `Saver::default()` una sola vez al crear el estado; no reabre proyectos.
- Integración: C4 antes que C5 (C5 usa la revisión base); C3 y C4 regeneran el golden de `esquema`.
- No compilar en paralelo con otro agente (una compilación a la vez).

## Bitácora
### 2026-12-15
- Hecho: plan.md y tickets 01–05.
- Verificado: `python tools/fabrica/documentos.py spec spec.md --tickets tickets --cobertura`.
- Siguiente: puerta 2.
- Bloqueos: preguntas de la puerta 2 en plan.md (Riesgos) y en el informe.
- Hecho 01 (33b3590): `ProcessLock` del SO, `StorageLock`/`lock_project`, `save_held`,
  `save_if_unchanged`, `revision_on_disk` por cabecera, `E_PROJ_CAMBIO_EN_DISCO` (5), D147. Rojo:
  `ca10` en project_io y library_pin. Mutaciones 6/6. check verde.
- Hecho 02 (07e61a9, 8e7b967): la CLI retiene el `.redes` de abrir a guardar salvo `--dry-run`;
  `un_escritor.rs` CA-01/02/07/08/09. Rojo: CA-01 (5 de 6 notas), CA-02 (`E_TIN_INVALIDO`), CA-07.
  Mutaciones 3/3. check verde. `.gitignore` ignora `*.redes.cerrojo*`.
- Hecho 03 (7c5c16c): la app guarda con revisión base (`Saver::opened_at`, `guardar_si_no_cambio`), aviso con
  las dos revisiones. Rojo con el escritor viejo (`guardar` sin base): CA-03, CA-04 y CA-06 fallan;
  CA-05 pasa también sin el arreglo (la base solo sube; lo prueba `saving::ca05`). Mutaciones 3/3.
  check verde. `Held` con campos nombrados (el lint `dead_code` avisaba de campos sin leer).
- Hecho 04: `library_manifest` en el núcleo (`import_piece`, `record_baked_pieces`,
  `prune_stale_pieces`, sobre el puerto, probadas en `MemoryStorage`); la CLI despacha y poda tras
  guardar (`Answer::ReportThenPrune`), con pista si la poda falla. Rojo con la CLI vieja: CA-11
  (ronda 3 pierde una pieza), CA-12 (la pieza citada se podó) y CA-13 (7 líneas de la CLI escriben el
  manifiesto). Mutaciones 4/4 y la de `pieza-propia-despiece-perdido` reapuntada al nuevo campo.
  check verde.
