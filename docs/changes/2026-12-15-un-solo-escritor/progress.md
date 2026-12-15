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
| 03 | listo | — | — |
| 04 | listo | — | — |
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
