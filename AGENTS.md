# AGENTS.md

Guía para agentes de código (Codex, Cursor, Claude Code y otros) que trabajan en este repo.

**La guía completa y vigente es [`CLAUDE.md`](CLAUDE.md).** Léela entera antes de tocar nada: alcance,
límites duros, mapa del repo, comandos del CI, convenciones y reglas técnicas. Este archivo solo
resume lo imprescindible y no la sustituye; si se contradicen, manda `CLAUDE.md`.

## Lo imprescindible

- Redes es un visor y revisor 3D de redes de agua y alcantarillado. **No calcula, no verifica
  normativa y no edita el diseño** (docs/01 §1, docs/22 D4 y D12).
- Qué hace y qué no: `docs/02-features.md` (mapa de features por área al inicio, con estado, límites,
  tickets y decisiones). Nada se supone: ni datos ni el CRS (`redes proyecto nuevo` exige `--crs`, D25).
- Código nuevo en inglés y que se explique solo; interfaz, CLI y docs en español (D13).
- Las piezas se dibujan con familias paramétricas de Blender (D14). Se hornean sin ventana con un
  script versionado en `tools/blender/`, no por un MCP (D15):
  `blender -b --factory-startup --python-exit-code 1 --python tools/blender/<script>.py -- <params.json>`.
  En un proyecto: `redes biblioteca hornear --receta tools/blender/X.receta.json` (pozo piloto versionado en `tools/blender/piloto/`: rehornéalo si tocas la receta; lote, caché por clave;
  un dato que falta no se rellena, D16).
- Skills guiadas, sin guiones (D5): `skills/redes-ingesta` (entregas → `redes.plan/1`; también
  topografía con varias superficies, `importar topografia --superficie`, F21-07, y ortofoto,
  `references/ortofoto.md`, F21-03),
  `skills/redes-catalogo` (fichas del fabricante → `redes.catalogo/1`, D22) y `skills/redes-modelado`
  (pieza propia del usuario en Blender con su `<pieza>.despiece.json`, que `redes biblioteca importar`
  comprueba; F20-15). Se mejoran sus referencias, no se les añaden adaptadores.
- Orden de fases y frentes transversales: `docs/18-backlog.md` §Orden de fases vigente. Estado y
  traspaso: `docs/23-estado-y-pendientes.md`. Decisiones: `docs/22-decisiones.md`.
- Antes de leer código, usa **Codegraph** (`codegraph explore|callers|impact <símbolo> .`; si falta el
  índice, `codegraph init .`). Para diagramas y acoplamiento, **Archify** (salidas en `out/auditoria/`).
- Un ticket está terminado cuando tiene una prueba que falla sin el cambio, `cargo test --workspace`,
  clippy, fmt, el build release y las mutaciones del código tocado (`scripts/mutar.ps1 -Solo`) en verde,
  y los docs actualizados en el mismo commit. La pasada completa de `mutar.ps1` se hace por bloque de
  tickets, antes de subir; `mutar.ps1 -Comprobar` mira sin compilar que todos los patrones aplican, y
  el script lleva BOM UTF-8 que hay que conservar (Windows PowerShell 5.1 lo exige). Capturas: plantilla de docs/18 §Definición de terminado.
- Nunca `cargo fmt --all` ni editar `vendor/rune`.
- Fuera de las pruebas no hay `unwrap`, `expect`, `panic!` ni `unreachable!` (clippy los niega en
  core, CLI y app, también en los `demo*`): una entrada mala da un error, nunca un pánico, y un caso
  imposible se hace irrepresentable con tipos o da un `RedesError` (F15-10, F15-07, F15-10b).
- Las demos (`demo*`) viven tras la feature `demos` de `redes-core`, que activan la CLI, la app y las
  pruebas del núcleo; el motor compila sin ellas (F15-07, paso «Núcleo sin demos» del CI).
- El núcleo no lee el entorno: la CLI y la app leen `REDES_JOURNAL_USUARIO` y `REDES_BIBLIOTECA` y se
  lo pasan (D2, F15-08). Las importaciones leen sus archivos por el puerto `Fuentes` (`FuentesDisco` en la CLI
  y la app, `FuentesMemoria` en las pruebas; F15-14d, D55): un adaptador nuevo lee por ese puerto o recibe texto o bytes.
  Lo que el núcleo guarda y relee pasa por `storage::Storage` (`DiskStorage`, `MemoryStorage`) y la hora la da quien
  llama con `Project::set_clock` (F15-08b, D61): fuera de `sources`, `storage` y `atomic_file` nadie nombra `std::fs`.
- Los módulos de `redes-core` dependen hacia abajo (F15-15, D47; F15-15b, D60): el dato que un módulo bajo guarda o lee baja
  de capa (`base`, `screen`, `glb`, `port_frame`, `recipe_params`) y el comportamiento se queda arriba; `tests/module_layers.rs`
  falla con cualquier ciclo nuevo (su lista de aristas conocidas está vacía desde F15-15b).
- Ninguna función de `crates/*/src` pasa de 150 líneas (F15-05): `redes-core/tests/function_length.rs` las mide y falla con una nueva;
  su lista `KNOWN_LONG_FUNCTIONS` está vacía desde F15-05b y no admite entradas. Una función larga se parte en pasos con nombre.
- Un cambio del proyecto es un `Comando` de la lista cerrada (`base::Comando`, D46 P2, D49) y el journal guarda el comando
  completo; un `op` nuevo exige decisión del usuario y su fila en `base::COMMAND_SPECS` (lo publica `redes esquema` y
  comprueba el lote `redes aplicar --comandos`, todo o nada; F15-14f, D58). Lo nuevo entra por `api::aplicar`/`Sesion::aplicar` (F15-14a), que
  deja el proyecto intacto si falla; las importaciones, por `aplicar_con` con sus `Fuentes`, y el journal cita la huella
  del archivo leído (F15-14d, D55); los modelos y las piezas horneadas, también por `aplicar_con` (la biblioteca, relativa
  a la carpeta del proyecto con `FuentesEnCarpeta`; F15-14e, D57), y sus anclas solo cambian el dibujo, nunca un vértice del
  diseño (D46 P1); la app solo por `State::apply` y su `Sesion` (F15-14c, D53). La CLI guarda en un solo sitio, al final de `run` y solo si la revisión subió
  (F15-14b, D50); `--dry-run` trabaja sobre una copia que no se guarda.
- La CLI y la app solo importan de `redes_core::api`, la fachada y capa de arriba del núcleo (F15-13, D48); lo que falte se
  reexporta en `api` elemento a elemento. `tests/facade_only.rs` de `redes-core` lo vigila, sin excepciones.
- Las familias y subtipos son dato, no código: `crates/redes-core/data/familias.json` (`redes.familias/1`, F15-03, D52),
  embebido y validado al leerlo (`E_REGISTRO_FAMILIAS`). Una familia o un atributo nuevo se escribe ahí, una línea por
  atributo y por subtipo; `family_schema` es solo el esquema.
- Una clave de familia (`"saneamiento.pozo"`) se escribe en un solo sitio del código: la tabla de
  `redes_core::family_key` (F15-04, D56). El código que distingue familias usa `Family` (`Family::of`,
  `Family::Manhole.is(&n.family)`), y la pieza paramétrica de una familia es una fila de `GEOMETRY` en `view.rs`.
  `tests/family_keys.rs` falla con una clave literal fuera de la tabla (las demos y las pruebas quedan fuera).
- Un error del núcleo es un `RedesError` con un `ErrorCode` de la tabla de `redes_core::error`, que da
  a la vez el código, la salida y la fila de `redes esquema` (D41); la CLI elige la pista por `match`
  sobre el código, nunca leyendo el texto.
