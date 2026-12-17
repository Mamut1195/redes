# Redes

Visor y revisor 3D (app Rune + CLI `redes`) de redes de agua potable y alcantarillado ya diseñadas en
otras apps; para el ingeniero revisor y para agentes. Español en interfaz, CLI y docs; código nuevo en inglés (D13).

Enrutador: siempre está cargado, así que solo lleva lo que dispara una acción. Presupuesto: 80 líneas.

## Límites duros (no los cruces ni «ayudando»)
- NO calcula hidráulica, hidrología, movimiento de tierras ni presupuesto; NO verifica normativa; NO edita el diseño.
- Todo número es `Dato{valor,unidad,fuente}`; si falta, «—». Lo que no cuadra es discrepancia, no se corrige.
- Sin DWG (D1). La revisión no identifica a nadie (D2). No se valoran cantidades (D3). Ninguna norma incrustada (D40).
- Formatos ajenos: se mejoran las referencias de `skills/redes-*`, nunca adaptadores en código (D5).
- Un `op` nuevo de `Comando` exige decisión de Jonnathan. Antes de proponer una función: docs/01 §1 y docs/22.

## Antes de dar algo por terminado
`scripts/check.ps1` en verde (y `-Completo` antes de `revisar` o de un PR). Si falla, arréglalo; no lo
saltes ni lo desactives. No borres, apagues ni cambies tests de otra feature para que pase: si hace
falta, va en la spec ("Tests existentes que cambian"). Una feature terminada tiene su prueba de feature,
su demo (`scripts/demo.ps1 <feature>`), las mutaciones del código tocado (`scripts/mutar.ps1 -Solo`) y, si toca la
UI, su captura `--snap`. Docs y decisiones (docs/22) en el mismo commit; al cerrar trabajo, al día
docs/02 (features), docs/18 (backlog), docs/21 (cifras) y docs/23 (estado y traspaso).

## Arquitectura (obligatoria)
Estilo: puertos y adaptadores con un núcleo sin E/S (docs/adr/0002-estilo-de-arquitectura.md).
Reglas, cada una con su prueba guardia:
- `fachada-unica`: la CLI y la app solo importan de `redes_core::api` (`facade_only.rs`).
- `capas-sin-ciclos`: el núcleo depende hacia abajo, sin ciclos (`module_layers.rs`).
- `io-por-puertos`: el núcleo no toca disco, reloj ni entorno fuera de `sources`/`storage`/`atomic_file` (`io_ports.rs`).
- `canal-unico-de-cambios`: todo cambio es un `Comando` por `api::aplicar`/`aplicar_con`; la CLI guarda en un solo `save` (`canal.rs`).
- `claves-de-familia-en-tabla`: las claves de familia solo en `family_key` (`family_keys.rs`).
Código nuevo: dónde va cada cosa en docs/architecture/ARCHITECTURE.md.
Si una regla estorba, para y propone un ADR. No la rompas ni edites ARCHITECTURE.md para que pase.

## Cuándo leer qué
| Si vas a... | Lee |
|---|---|
| entender para qué existe el producto | docs/product/VISION.md |
| saber qué hace hoy cada área | docs/02-features.md |
| tocar una norma, unidad, CRS o pieza | docs/DOMINIO.md |
| nombrar algo del dominio | GLOSSARY.md |
| crear un módulo o cruzar un límite | docs/architecture/ARCHITECTURE.md |
| buscar o tomar una decisión | docs/22-decisiones.md |
| usar la CLI o la app (`--snap`, `--script`, variables `REDES_*`) | docs/04-guia.md |
| familias, recetas, biblioteca | docs/20 (grep), docs/17, docs/28 |
| revisar un cambio | REVIEW.md |
| anotar un hallazgo y su clase | docs/fabrica/clases.md, docs/fabrica/hallazgos.jsonl |
| añadir una regla, herramienta o prueba | docs/fabrica/determinismo.md |
| aplicar una regla que ninguna herramienta comprueba | docs/STANDARDS.md |
| seguir un cambio en curso | docs/changes/<carpeta>/progress.md |
| saber qué épica sigue | docs/product/ROADMAP.md (detalle en docs/18 y docs/23) |

No leas `docs/changes/archive/` ni `docs/consejo/` (contexto histórico) salvo que se pida.

## Trampas
- Nunca `cargo fmt --all` ni tocar `vendor/rune` (fuera del workspace; cambios upstream, ver `vendor/LEEME.md`).
- UTM en `f64` con `origin`: resta el origen antes de bajar a `f32` (rompió los tubos, docs/15).
- No reintroducir: NaN al guardar, guardado no atómico, pánico del TIN.
- Una compilación a la vez en esta máquina. Agente solo: `CARGO_TARGET_DIR=<raíz>\target`, `CARGO_INCREMENTAL=1`,
  `CARGO_BUILD_JOBS=2`. Agentes en paralelo: `target/` propio en su worktree (uno compartido corre código ajeno), y lo borran al terminar (llenó el disco: 46 GB).
  Un worktree nace del commit subido: su primer paso es `git rebase main`.
- `scripts/mutar.ps1` lleva BOM UTF-8: consérvalo al editarlo.
- Recetas de Blender: `blender -b --factory-startup --python-exit-code 1 --python …` (sin el flag un error sale con 0);
  sin `bmesh` que fusione o reordene. Si tocas `build_manhole.py`, su receta o `redes_bake.py`, rehornea el piloto.
  Si tocas cualquier receta, rehornea la cadena demo versionada (`scripts/hornear-cadena.ps1`): si no, `check` falla (CA-13).
- Codegraph antes de grep (`codegraph_explore`); `codegraph impact <símbolo> .` antes de cambiar una función pública del núcleo.
- Commits en español, una línea, con el código de fase (`… (F25-06)`); los de cierre de sesión empiezan con `Traspaso:`.

## Avance
Modo: automático
Estado: `progress.md` del cambio activo (campos "Estación actual" y "Siguiente paso") y ROADMAP.md.
Al cerrar cada turno de trabajo, la última línea es el siguiente paso.
Reglas del modo y formato de la línea: skill `fabrica`.
