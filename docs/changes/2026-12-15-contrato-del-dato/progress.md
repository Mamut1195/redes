# Progreso: Contrato del `dato`: sin unidad o sin fuente no entra

Rama de integración: por definir al lanzar `construir` (hoy el trabajo de la auditoría va en `auditoria/p1`)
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

## Notas
- Spec aprobada por Jonnathan el 15/12 (puerta 1). D146 se registra en docs/22 con el commit de 01.
- Embudo único del plan: `ingest::import_plan_into` → `read_plan` (versión → campos → serde). La
  comprobación nueva va tras serde y antes de `check_plan_implantation` (que es el modelo a copiar:
  junta todas las faltas y da `E_FMT_CAMPO`). Reimportar y `--dry-run` pasan por ahí.
- GeoJSON: `export::node_feature`/`link_feature`; `valor_a_texto` se queda para el DXF y `REDES_INFO`.
  Unidad: `families::family(f)?.attr(k)?.unit` y `Unit::symbol()`; `Unit::None` → número.
- IFC: `ifc_scene::stage_of`/`stage_groups`; catálogo de avisos por `WARNING_CODES` del núcleo,
  reexportado en `api::ifc` y encadenado en el catálogo de `redes esquema` (`main.rs`).
- 02 puede ir en paralelo con 01; 03 y 04 tras 01 (golden de esquema y `main.rs` compartidos).
- Compartidos con C4/C5: `error.rs`, golden de esquema, `main.rs`, `api.rs`, `mutar.ps1` (BOM), docs/22,
  02, 18, 21, 23, 04 y `hallazgos.jsonl`. El que integra segundo regenera el golden de esquema sobre
  `main`; no se resuelve a mano.
- Una compilación a la vez; agentes en paralelo con `target/` propio en su worktree.

## Bitácora
### 2026-12-15
- Hecho: plan.md y tickets 01–05 (estación `plan`).
- Verificado: `python tools/fabrica/documentos.py spec spec.md --tickets tickets/ --cobertura` → «documentos en orden», salida 0 (12/12 CA cubiertos).
- Siguiente: puerta 2 con Jonnathan; preguntas abiertas en plan.md (CA-10 con Blender, forma del aviso).
- Bloqueos: ninguno.
