# Progreso: Contrato del `dato`: sin unidad o sin fuente no entra

Rama de integración: `auditoria/p1` (tickets en serie en este checkout, sin worktrees: una compilación a la vez en esta máquina)
Estación actual: entregado el 15/12 (puerta 3 aceptada; fusión local en main)
Siguiente paso: ninguno; sigue la épica 14 del ROADMAP (C7–C15) · lanza: agente · puerta pendiente: 1
Ronda de revisión: 1

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido | auditoria/p1 | fca4878 |
| 02 | construido | auditoria/p1 | aa921be |
| 03 | construido | auditoria/p1 | d3ae26e |
| 04 | construido | auditoria/p1 | a4787da |
| 05 | construido | auditoria/p1 | 90f85d6, 3efdac7 |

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

### 2026-12-15 (construir)
- Puerta 2 aprobada por Jonnathan: CA-10 va `#[ignore]` (su paso en `-Completo` es de C9) y
  `W_IFC_ETAPA_ILEGIBLE` sale uno por objeto. Construcción en serie en `auditoria/p1`, sin worktrees.
- 01: prueba en rojo antes del arreglo (`cargo test -p redes-cli --test contrato_dato`): CA-01…CA-05
  fallan (salida 0 en vez de 7; el plan incompleto entraba), CA-06 pasa (es el «como hoy»).
  Con el arreglo, 6/6. `cargo test --workspace` en verde: ningún fixture en Rust traía un `dato`
  incompleto, no hubo que completar ninguno. Golden de esquema regenerado: cambia solo la
  descripción de `E_FMT_CAMPO`. Mutaciones dato-sin-unidad-entra, dato-sin-fuente-entra,
  dato-unidad-en-blanco-entra, dato-solo-la-primera-falta, dato-falta-ambas-como-una: 5/5 detectadas.
- 01: ingesta 50k sin empeoro medible (cifras en docs/21 §4.41, salida en evidencia/banco-50k.txt). Check rápido
  en verde salvo el lint de documentos, que falla solo por `docs/changes/2026-12-15-un-solo-escritor/verify.md`
  (commit eb85d25 del revisor de C4, dos cifras sin evidencia; carpeta ajena, no se toca): se corrió el mismo
  check filtrando esas dos líneas. Salidas en rojo: evidencia/t01-rojo.txt, evidencia/t02-rojo.txt.
- 02: prueba en rojo antes del arreglo: CA-07 (`diametro` salía `"12000"`) y CA-08 (`numero_valvulas` salía `"2"`)
  fallan; con `export::geojson_attr_value`, 8/8. Golden GeoJSON de La Esperanza regenerado y comparado elemento a
  elemento: geometría, claves, `datos`, texto y booleanos iguales; solo cambian 11 atributos numéricos (texto →
  `{valor, unidad}` o número, mismo valor). DXF y su golden sin cambio. Mutaciones geojson-*: 4/4 detectadas.
- 03: rojo antes del arreglo (evidencia/t03-rojo.txt): CA-09 (ningún aviso; las etapas 3.5 y true se callaban) y CA-11
  (el aviso no estaba en el catálogo) fallan; CA-10 queda `#[ignore]` (Blender con IfcOpenShell; su paso en`
  `-Completo` es de C9). Con el arreglo, 10 ok y 1 ignorada; `exportar_ifc` y las pruebas de `ifc_scene` siguen en
  verde (la etapa 1e20 sigue fuera de grupo, ahora con aviso). Golden de `redes esquema`: solo la fila
  `W_IFC_ETAPA_ILEGIBLE`. Mutaciones etapa-* y esquema-sin-aviso-etapa: 6/6 detectadas. Sin prueba de mutación
  para el aviso en la exportación real: solo la detectaría CA-10, ignorada.
- 04: los ejemplos de la skill ya traían cada `dato` completo, así que la parte de ejemplos de CA-12 pasaba sin
  cambios; el rojo es la referencia del plan, que no decía la regla (evidencia/t04-rojo.txt). La prueba también
  siembra un ejemplo incompleto y lo detecta, e importa en seco los planes enteros de la skill. Mutaciones
  skill-sin-regla-del-dato y skill-ejemplo-sin-fuente: 2/2 detectadas.
- 05: prueba de feature `contrato_dato.rs::feature_contrato_dato_no_number_enters_or_leaves_without_its_unit`
  (CA-01, CA-06, CA-07, CA-09 de punta a punta por la CLI) y demo `demos/contrato-dato.tape`, cuyos pasos se
  probaron a mano antes de grabar. `regresion.py diff --base eb85d25` (el commit anterior a C3): sin regresión
  escondida. Contra `main` marca `canal.rs` y el `#[ignore]` de `banco.rs`, que son de C4 (07e61a9, 49fbbe5),
  no de C3. Pasada de mutación del bloque: las 17 mutaciones de C3 detectadas. docs/02, docs/18 y docs/23 al día.
- Pendiente fuera de C3: el lint de documentos de `check` falla en
  `docs/changes/2026-12-15-un-solo-escritor/verify.md` (líneas 27 y 58, cifras sin evidencia), del revisor de C4.
  Todos los check de C3 corrieron con ese único filtro.
- Demo: `file:///C:/Users/Jonnathan/.fabrica/demos/redes/2026-12-15-contrato-del-dato/contrato-dato.mp4`
  (grabada sobre 3efdac7; ver `contrato-dato.mp4.commit`; el aviso de «cambios sin commit» es la carpeta ajena
  `.archify/`, sin seguimiento). El shell de las demos es Windows PowerShell 5.1: sin `Get-FileHash`, y una orden
  con comillas dobles va entre comillas invertidas en el `.tape`.
