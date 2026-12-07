# CLAUDE.md — Redes (visor 3D de redes de agua potable y alcantarillado)

## Qué es
- App de escritorio Rust + Rune (`redes-app`) y CLI `redes` (sobre JSON `redes.envelope/1`, pensada para agentes) para **ver, revisar y aprobar en 3D** redes ya diseñadas en otras apps (Civil 3D, EPANET, SWMM, Excel, SIG) y devolverlas al CAD en DXF.
- Entrada: `redes.plan/1` (lo escribe un agente con la skill `skills/redes-ingesta`, D5), el DXF propio de ida y vuelta (capa `REDES_INFO`), la topografía `redes.topografia/1` o una nube LAS ya clasificada (D18, F21-06d; varias superficies con nombre, una de referencia: `importar topografia --superficie`, `redes superficie`, F21-07), el catálogo del fabricante `redes.catalogo/1` (D22) y la ortofoto (PNG/JPEG + world file o GeoTIFF, que se guarda en teselas `redes.ortofoto/1` junto al `.redes`, F21-03), en cualquier CRS proyectado que se declare (se reproyecta al del proyecto, que nunca se supone: D25). Salida: DXF, GeoJSON, glTF, CSV de cantidades y lista de materiales (D24). Inventario de funciones por área: `docs/02-features.md` (mapa al inicio).
- Windows 10/11 x64 con DX12. Idioma del producto, del código y de los docs: español.

## Límites duros (no los cruces ni "ayudando")
- NO calcula hidráulica, hidrología, movimiento de tierras ni presupuesto. NO verifica normativa. NO edita el diseño.
- Todo número es `Dato{valor,unidad,fuente}` con procedencia. Si falta, se muestra `—`; nunca se inventa. Lo que no cuadra se marca como discrepancia, no se corrige.
- Sin DWG (D1: solo DXF). La revisión no identifica a nadie (D2). La app no valora cantidades (D3).
- Antes de proponer una función, revisa docs/01-arquitectura.md §1 y docs/22-decisiones.md.

## Mapa del repo
- `crates/redes-core`: motor headless, SIN UI y SIN cálculo de ingeniería.
  - `api`: la fachada única (F15-13, D48), la capa de arriba y la única puerta de la CLI y la app: el documento, el sobre, los errores y `abrir`/`guardar` en la raíz, y un submódulo por área (`validar`, `perfil`, `cantidades`, `acta`, `exportar`, `escena`, `terreno`, `ortofoto`, `importar`, `catalogo`, `biblioteca`, `familias`, `demos`…).
  - `base` (capa baja: versión del esquema, `ReglasValidacion`, `Observacion`, `TerrainLook`, `Comando` con la lista cerrada de cambios; F15-15, F15-14a, F15-14c), `session` (`aplicar`, `Efecto`, `Sesion`: el canal de cambios, que se usa por `api`; F15-14a), `model` (objetos, `Dato`; `model::indice`), `family_schema`/`families`/`family_key`/`parts`/`parts_cadena` (esquema y registro de familias y subtipos, la tabla `Family` de claves (F15-04) + geometría paramétrica, una fila de `GEOMETRY` en `view` por familia; el registro es dato: `crates/redes-core/data/familias.json`, `redes.familias/1`, lo lee y valida `families::registry_file`, F15-03, D52), `topology`, `terrain` (TIN), `surfaces` (varias superficies y la de referencia, F21-07), `geom`, `view` (vista, pintor, corte, etiquetas), `ingest` (plan/DXF propio/terreno; GeoJSON solo se exporta), `orthophoto`/`ortho_file`/`ortho_lod` (ortofoto: importación, archivo de teselas y selección por distancia), `export` (DXF, GeoJSON), `gltf`, `biblioteca` (modelos .glb), `cantidades`, `catalogue` (`redes.catalogo/1`, D22), `crs` (reproyección, D25), `validar`, `perfil`, `project_io` (`*.redes`), `envelope`, `error` (`RedesError` y la tabla `ErrorCode`: código, salida y catálogo de `redes esquema`, D41), `city`, `demo*` (proyectos de demostración, solo con la feature `demos`: la activan la CLI y la app, F15-07).
- `crates/redes-cli`: binario `redes`. `src/main.rs` declara todos los comandos (clap) y despacha; los más grandes viven en su módulo (`hornear`, `validar`, `perfil`, `acta`, `diff`, `reimportar`, `superficie`, `observaciones`, `ficha`); `src/svg.rs` genera la vista SVG.
- `crates/redes-app`: visor Rune. `main.rs` (ventana, inspector, revisión), `gpu3d.rs` (pase 3D con profundidad, la vista por omisión; `gpu_choice.rs` y `detail.rs`: adaptador, aviso sin GPU y detalle adaptativo, F21-11), `modelos.rs` (caché de mallas, proxy), `ortho_gpu.rs` (teselas de la ortofoto en la GPU, F21-03), `surface_gpu.rs` y `surfaces_panel.rs` (otras superficies translúcidas y su panel, F21-07).
- `skills/redes-ingesta/`: skill guiada (D5): `SKILL.md` + `references/` por formato (plan, SWMM, EPANET, DXF Civil 3D, SIG, tablas) y por tema (topografía, curvas, CRS, ortofoto, fichas de familia). Sin scripts: NO añadas adaptadores por programa ni en Python ni en Rust; mejora las referencias y el contrato del plan.
- `skills/redes-catalogo/`: skill guiada (D22) para leer fichas técnicas del fabricante y escribir `redes.catalogo/1` (`redes importar catalogo`). Sin scripts, igual que la de ingesta.
- `skills/redes-modelado/`: skill guiada (F20-15, D24) para modelar en Blender una pieza propia del usuario: un objeto con `redes_parte` y material por componente, anclas, medidas con fuente y `<pieza>.despiece.json` junto al `.glb`, que `redes biblioteca importar` comprueba (`W_DESPIECE_*`). Sin scripts; el guion de `crates/redes-cli/tests/fixtures/pieza_propia/` es solo la fixture de su prueba.
- `docs/`: documentación numerada `NN-nombre.md`. `docs/consejo/` es contexto histórico (el alcance con cálculos quedó descartado), NO el alcance vigente.
- `scripts/`: `mutar.ps1`, `empaquetar.ps1`, `traer-rune.ps1`.
- `tools/blender/`: recetas `bpy` de las familias (D14, D15). Se hornean sin ventana: `blender -b --factory-startup --python-exit-code 1 --python tools/blender/<script>.py -- <params.json>` (sin `--python-exit-code 1` un error sale con 0). Nada de operadores `bmesh` que fusionen o reordenen: rompen el determinismo. Cada receta `X.py` lleva su contrato `X.receta.json` y usa `redes_bake.py`, sin valores por defecto; en un proyecto se hornea con `redes biblioteca hornear --receta tools/blender/X.receta.json` (lote y caché por clave, D16). `tools/blender/piloto/` versiona un pozo horneado: si tocas `build_manhole.py`, su `.receta.json` o `redes_bake.py`, rehornéalo (la prueba `pozo_horneado` dice cómo).
- `vendor/rune`: copia fijada de Rune. `demo/`: proyectos de ejemplo. `out/`: salida generada (ignorada).

## Comandos (PowerShell; los mismos que usa el CI)
- Formato: `cargo fmt -p redes-core -p redes-cli -p redes-app --check` (NUNCA `cargo fmt --all`: alcanza vendor/rune).
- Clippy: `cargo clippy -p redes-core -p redes-cli -p redes-app --all-targets -- -D clippy::correctness`
- Pruebas: `cargo test --workspace`
- Release: `cargo build --release -p redes-app -p redes-cli`
- Mutación: `powershell -NoProfile -File scripts/mutar.ps1` (≈1 h). Debe salir con 0: si sobrevive una mutación, la suite está floja. En cada ticket solo las del código tocado (`-Solo <etiqueta>`); la pasada completa, una vez al cerrar un bloque de tickets, antes de subir. `-Comprobar` mira en segundos, sin compilar, que todos los patrones aplican. El script lleva BOM UTF-8 (sin él, Windows PowerShell 5.1 lee mal sus patrones y se niega a correr): consérvalo al editarlo.
- Paquete portable: `powershell -File scripts/empaquetar.ps1` (`-SinCompilar` para no recompilar).
- Proyecto demo: `cargo run -p redes-cli -- proyecto demo --salida out\la-esperanza.redes` (también `ciudad`, `catalogo`, `cadena`).
- Abrir la app: `$env:REDES_PROJECT = "out\x.redes"; cargo run -p redes-app --release` (vista GPU por omisión; `--cpu` fuerza el pintor).
- Verificar la UI sin ventana: `cargo run -p redes-app -- --snap out\vista.png --scene iso`; `--tree out\arbol.json`.
- CLI: `redes esquema` lista los comandos y los códigos de error. Opciones globales: `-p/--project`, `--pretty`, `--dry-run`, `--quiet`.
- Variables de entorno: `REDES_PROJECT`, `REDES_GPU3D` (=0 equivale a `--cpu`), `REDES_DETALLE` (automatico/bajo/medio/alto), `REDES_JOURNAL_USUARIO`, `REDES_BLENDER`, `REDES_RECETAS`, `REDES_BIBLIOTECA` (biblioteca compartida, F20-13), `REDES_OBJETO` (escenas `unidad` de `--snap`). `REDES_INFO` no es una variable: es la capa de datos del DXF.

## Convenciones
- Comandos de la CLI, mensajes y docs en español. Los identificadores en español que ya existen se migran a inglés poco a poco (ver «Idioma del código»).
- Commits en español, en una línea y descriptivos, con el código de fase entre paréntesis cuando aplique (`Proxy de malla por rejilla (F6-05)`). Los de cierre de sesión empiezan con `Traspaso:`.
- Definición de terminado (docs/18):
  - una prueba que falle sin el cambio;
  - mientras se trabaja, `cargo test -p <crate tocado>`; al cerrar el ticket, `cargo test --workspace` y build release en verde;
  - mutaciones del código tocado con `mutar.ps1 -Solo` (la completa, por bloque);
  - doc actualizado en el mismo commit;
  - captura `--snap` si toca la UI, con la plantilla de capturas de docs/18; lo que la captura muestre mal se apunta como ticket, no se arregla en la misma ronda.
- Decisiones en `docs/22-decisiones.md` (D# decididas, A# abiertas): se editan en el mismo commit que el código.
- Orden de fases y frentes transversales (ordenar código, rendimiento, Codegraph/Archify, guía de agentes, flujos deterministas, inventario de features): `docs/18-backlog.md` §Orden de fases vigente. Revísalo al cerrar cada ticket. `AGENTS.md` resume esta guía para otros agentes: mantenlos coherentes.
- Estado y traspaso en `docs/23-estado-y-pendientes.md`; backlog por fase en `docs/18-backlog.md`; cifras vigentes en `docs/21-cifras-medidas.md`. Actualízalos al cerrar trabajo.
- Idioma del código: **inglés** para el código nuevo (identificadores, comentarios, nombres de pruebas), porque el repo es MIT y público. La interfaz, los mensajes, los comandos de la CLI, los códigos `E_*` y los docs siguen en español (contrato con el usuario). Migración gradual: al tocar un módulo, renombra en inglés lo que toques; no hagas renombrados masivos fuera de F15.
- Código que se explica solo: nombres que cuenten la historia (funciones cortas con verbo, tipos con el concepto del dominio) en vez de comentarios que repiten lo que hace el código. Un comentario solo dice el *porqué* que el código no puede decir (una decisión D#, un bug ya corregido, un límite externo). Si necesitas comentar un bloque, extráelo a una función con ese nombre. Al tocar un archivo, borra los comentarios que sobran.
- Contrato de la CLI: `ok:false` ⇔ código de salida ≠ 0. Las pruebas de contrato usan el binario real.

## Reglas técnicas
- El núcleo no lee el entorno (F15-08): la identidad del journal la inyecta quien llama (`Project::set_journal_user` con `model::journal_identity`, D2) y `REDES_BIBLIOTECA` lo lee la CLI. Las importaciones leen sus archivos solo por el puerto `sources::Fuentes` (`abrir`, `existe`), que la CLI y la app llenan con `FuentesDisco` y las pruebas con `FuentesMemoria` (F15-14d, D55); los adaptadores también aceptan texto o bytes (`import_plan_text`, `import_dxf_text`, `import_catalogue_text`, `las::read_cloud_from`). Lo que aún abre rutas en el núcleo (exportadores, persistencia, biblioteca) está en docs/18 (F15-08b).
- Coordenadas UTM en `f64` absoluto con `origin` local. El render resta el origen en `f64` y solo después baja a `f32`. Construir geometría en `f32` con UTM rompió los tubos (docs/15): no lo repitas.
- No reintroducir bugs ya corregidos: NaN al guardar, guardado no atómico, pánico del TIN.
- Sin `unwrap`/`expect`/`panic!`/`unreachable!` fuera de las pruebas: `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable))]` en core, CLI y app (F15-10b: el caso imposible se hace irrepresentable con tipos o da un `RedesError`, `E_INTERNO` si no hay otro), también en los `demo*`, que devuelven `RedesError` (F15-07). Un candado envenenado se recupera con `PoisonError::into_inner`; un hilo que falla se propaga con `resume_unwind` (F15-10).
- Un error del núcleo es un `RedesError` con un `ErrorCode` de la tabla de `redes_core::error` (código, salida y descripción de `redes esquema` en una fila; D41): nada de `Result<_, String>` con el código dentro del texto, y la CLI elige la pista con `match` sobre el código, nunca leyendo el mensaje. Un código nuevo es una fila nueva de esa tabla.
- `vendor/rune`: NO editar ni formatear. No hay parches propios sobre Rune: la tabla `[patch.crates-io]` del `Cargo.toml` raíz apunta a las dependencias que Rune ya trae en `vendor/rune/vendor/*` y se mantiene igual que la suya. Un cambio en Rune se hace upstream y se trae la revisión nueva a `vendor/rune` (ver `vendor/LEEME.md`).
- `vendor/rune` está fuera del workspace: no lo metas en comandos de cargo del producto.
- Un cambio del proyecto es un `Comando` de la lista cerrada (`base::Comando`, D46 P2, D49): el journal guarda el comando completo y se lee de vuelta como `Comando`; un `op` nuevo exige decisión del usuario y ninguno edita el diseño. Lo nuevo entra por `api::aplicar`/`Sesion::aplicar`, que deja el proyecto intacto si falla; las importaciones entran por `api::aplicar_con`/`Sesion::aplicar_con` con sus `Fuentes`, una entrada por importación con la huella (`bytes`, `blake3`) del archivo leído, y la de la ortofoto deja sus teselas al guardado (F15-14d, D55); lo que aún no pasa por el canal (los modelos) anota su `Comando` con `Project::commit` hasta F15-14e. La app cambia el proyecto solo por `State::apply`, que manda el `Comando` a su `Sesion` (deshacer y journal; F15-14c, D53); el modelo asignado usa `Sesion::sustituir` hasta F15-14e.
- La CLI guarda en un solo sitio (F15-14b, D50): al final de `run`, si el sobre es `ok` y la revisión subió (todo cambio hace `commit`), con la única función `save` de `redes-cli/src/main.rs`, que usan también las órdenes que crean proyecto. Ninguna orden llama a `api::guardar` ni hay lista de órdenes que escriben (`redes-cli/tests/canal.rs` lo vigila). `--dry-run` trabaja sobre una copia que `run` nunca guarda.
- Capas sin ciclos (F15-15, D47): las dependencias entre módulos de `redes-core` van hacia abajo. Un tipo que `model` guarda y usa una capa de arriba baja a `base`; `tests/module_layers.rs` falla con un ciclo nuevo y su lista `KNOWN_UPWARD_EDGES` solo encoge (F15-15b).
- Una clave de familia se escribe solo en la tabla de `redes_core::family_key` (F15-04, D56): el código que distingue familias usa `Family` (`Family::of`, `Family::X.is(&n.family)`), nunca un literal `"saneamiento.pozo"`; la pieza paramétrica de una familia nueva es una fila de `GEOMETRY` (`view.rs`). `crates/redes-core/tests/family_keys.rs` falla con una clave literal fuera de la tabla; las demos (`demo*.rs`, que escriben un plan como dato) y las pruebas quedan fuera.
- La CLI y la app solo importan de `redes_core::api` (F15-13, D48): lo que les falte se reexporta en `api`, elemento a elemento, nunca un módulo entero. `crates/redes-core/tests/facade_only.rs` falla con cualquier otra ruta `redes_core::` en `redes-cli/src`, `redes-app/src` o `redes-app/examples` (sin excepciones desde F15-13c). Ningún módulo del núcleo nombra `api`.
- Edition 2024. El CI solo exige clippy `correctness`, pero no añadas avisos nuevos.

## Herramientas para agentes (Codegraph y Archify)
- **Codegraph** indexa `crates/` (sin `vendor/`) en `.codegraph/` (ignorado por git). Si falta: `codegraph init .`; tras cambios grandes: `codegraph sync .`.
  - Úsalo ANTES de grep+Read para entender código: herramienta MCP `codegraph_explore` con `projectPath` = raíz del repo, o CLI `codegraph explore|callers|callees|impact <símbolo> .`.
  - Antes de cambiar una función pública de `redes-core`, mira su radio de impacto con `codegraph impact <símbolo> .`.
- **Archify** (skill `archify`): diagramas de arquitectura/flujo respaldados por el código y "Code Analysis" de acoplamiento. Salidas en `out/auditoria/` (ignorado). Usa `archify-pr` para explicar ramas o PRs con cambios de arquitectura.
- Subagentes: dales en el prompt estas dos herramientas y la ruta del repo; sus worktrees viven en `.claude/worktrees/` y se borran al fusionar.
- Compilación compartida: los agentes trabajan uno tras otro y comparten el `target/` del checkout principal con `CARGO_TARGET_DIR=<raíz del repo>\target`, `CARGO_INCREMENTAL=1` y `CARGO_BUILD_JOBS=2`. Así no recompilan desde cero en cada worktree (eso tardaba ≈110 min; docs/21 §4.11–4.12). Nunca dos procesos de cargo a la vez sobre ese `target/`.

## Antes de cambiar algo, mira
- Alcance: docs/01-arquitectura.md, docs/22-decisiones.md. Qué falta: docs/23 y docs/18.
- Uso de la CLI y la app: docs/04-guia.md. Ingesta: docs/03-skill-ingesta.md.
- Familias: docs/20-familias-captacion-tratamiento.md (muy grande: busca con grep, no lo leas entero) y `families*.rs`.
- Modelos .glb: docs/17. 3D/glTF: docs/16. Modos de inspección: docs/11. Rune: docs/00 y `vendor/LEEME.md`.
