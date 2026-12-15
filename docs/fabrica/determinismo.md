# Determinismo: Redes

Qué regla hace cumplir qué herramienta. Lo escribe `configurar`, lo aprueba Jonnathan (puerta 0) y
`retro` le añade filas. Una fila en estado `texto` es candidata a subir de nivel.
Decidido con Jonnathan el 2026-12-14 (cinco rondas). Máquina ocupada ese día: lo que exige compilar
quedó `pendiente`.

## Mapa
Niveles, del más fuerte al más débil: arquitectura · tipos · lint · prueba · golden · grabación ·
mutación · texto.
Dónde corre: guardar · pre-commit · check · CI · nocturno · revisor.
Estado: activo · pendiente · línea base (N) · texto.

| Riesgo o regla | Nivel | Herramienta y nombre de la regla | Dónde corre | Estado |
|---|---|---|---|---|
| CLI o app importan el núcleo por fuera de `api` | arquitectura | `facade_only.rs`, regla `fachada-unica` | check, CI | activo |
| Ciclos o aristas hacia arriba entre módulos del núcleo | arquitectura | `module_layers.rs`, regla `capas-sin-ciclos` | check, CI | activo |
| El núcleo toca el disco, el reloj o el entorno | arquitectura | `io_ports.rs`, regla `io-por-puertos` | check, CI | activo |
| Un cambio del proyecto se salta el canal de `Comando`, o se guarda en más de un sitio | arquitectura | `crates/redes-cli/tests/canal.rs`, regla `canal-unico-de-cambios` | check, CI | activo |
| La CLI lee, cambia o escribe un manifiesto de biblioteca en vez de llamar al núcleo (ARQ-03, D147) | arquitectura | `crates/redes-cli/tests/manifiesto_bajo_cerrojo.rs`: `ca13_the_cli_never_writes_a_manifest` (con su violación sembrada dentro de la prueba) | check, CI | activo |
| Una clave de familia escrita como literal fuera de la tabla | arquitectura | `family_keys.rs`, regla `claves-de-familia-en-tabla` | check, CI | activo |
| La fachada se impone por prueba y no por visibilidad (~95 `pub mod`) | arquitectura | compilador (`pub(crate)`), F15-13d | check | línea base (~95) |
| Capas intermedias del núcleo sin nombre | arquitectura | niveles con nombre en `module_layers.rs` | check | pendiente (desviación de ARCHITECTURE.md) |
| La CLI o la app abren el disco desde un archivo nuevo (ARQ-04, retro 15/12) | arquitectura | `io_ports.rs`: `the_cli_and_the_app_reach_the_disk_only_from_the_known_files`, regla `fs-en-los-bordes`; lista `EDGE_FILES_ON_THE_DISK` que solo baja | check, CI | línea base (16 archivos) |
| Función de más de 150 líneas | lint | `function_length.rs` | check, CI | activo |
| `unwrap`, `expect`, `panic!` o `unreachable!` fuera de las pruebas | lint | clippy `deny` en los tres crates | check, CI | activo |
| **Error tragado**: `let _ =` sobre un `Result`, `.ok()` descartado o `map_err(|_| …)` que pierde la causa (clase `fia/error-tragado`, retro 15/12) | lint | clippy `let_underscore_must_use`, `unused_result_ok` y `map_err_ignore` en el mismo pase de clippy, solo código de producción, conteo por crate y lint en `tools/fabrica/error-tragado.baseline`, regla `error-tragado`; un descarte a propósito lleva `#[expect(…, reason = "…")]` | check, CI | línea base (127) |
| Error de corrección | lint | `cargo clippy … -D clippy::correctness` | check, CI | activo |
| Avisos de clippy en general | lint | `clippy::all` en `crates/` (sin `vendor/rune`), conteo en `tools/fabrica/clippy-all.baseline` que solo puede bajar | check -Completo, CI | línea base (18) |
| Formato | lint | `cargo fmt -p redes-core -p redes-cli -p redes-app --check` | pre-push, check, CI | activo |
| Error del núcleo sin código de la tabla | tipos | `RedesError` + `ErrorCode` (D41) | compilador | activo |
| **Número sin fuente**: un `Dato` inventado o rellenado, o un «—» que se pierde | tipos + prueba | `Dato{valor,unidad,fuente}` y pruebas de «sin dato» por familia | check | activo en el tipo; texto en el resto (REVIEW, zona sensible) |
| **Proyecto dañado**: NaN, guardado no atómico, journal incompleto | prueba | pruebas de `project_io`, `atomic_file` y `canal.rs` | check, CI | activo |
| **Proyecto dañado**: un `Comando` fallido modifica el proyecto | propiedad | proptest, propiedad `comando-fallido-intacto` (y deshacer y rehacer), `redes-core/tests/propiedades_proyecto.rs` | check | activo (48 casos; `PROPTEST_CASES` los sube) |
| **Proyecto dañado**: guardar y abrir no es la identidad | propiedad | proptest, propiedad `guardar-abrir-identidad` y `un_no_finito_no_llega_al_guardado`, `redes-core/tests/propiedades_proyecto.rs` (semillas en `propiedades_proyecto.proptest-regressions`) | check | activo: `serde_json` con `float_roundtrip` (D145) y `Value::Int` que se lee como entero (`160` ya no abre como `160.0`) |
| **Contrato roto**: órdenes, códigos `E_*` y `COMMAND_SPECS` | golden | insta, snapshot de `redes esquema` con el binario real, `redes-cli/tests/golden_esquema.rs` (snapshot en `tests/snapshots/`) | check, CI | activo |
| **Contrato roto**: exportaciones del demo (DXF R12, GeoJSON, CSV, acta) | golden | insta, snapshots sobre «la esperanza» (DXF como resumen con huella), `redes-core/tests/golden_exportaciones.rs` (cuatro snapshots) | check, CI | activo |
| **Contrato roto**: `ok:false` ⇔ salida ≠ 0 | prueba | pruebas de contrato con el binario real (`redes-cli/tests`) | check, CI | activo |
| `COMMAND_SPECS` distinto de lo que lee serde | prueba | prueba de `base::COMMAND_SPECS` (F15-14f) | check, CI | activo |
| Reproyección distinta de PROJ | prueba | oráculo `crs_proj.oraculo.json` (PROJ 9.9.0), 0,001 m | check, CI | activo |
| DXF de ida y vuelta | prueba | `dxf_round_trip` | check, CI | activo |
| Biblioteca oficial inválida | prueba | `redes biblioteca validar --capa biblioteca-oficial --estricto` | CI | activo |
| Rendimiento empeora | prueba | banco de 20k tramos (`--test banco`, release) | CI | activo (texto: comparar con docs/21) |
| Una prueba no detecta el cambio que dice proteger | mutación | `scripts/mutar.ps1`, 0 sobrevivientes | ticket (`-Solo`), por bloque, CI | activo |
| Tests de otra feature borrados, apagados o cambiados sin estar en la spec | prueba | `tools/fabrica/regresion.py diff` y `comparar` | revisar | activo |
| AGENTS.md fuera de presupuesto; documentos huérfanos; cifras sin respaldo en documentos vivos | lint | `tools/fabrica/documentos.py agents` (80 líneas), `huerfanos` y `mediciones`; lo ya roto en `tools/fabrica/documentos.baseline` | check, CI | línea base (16 huérfanos históricos; 35 al instalar) |
| Registro de hallazgos inválido | lint | `tools/fabrica/hallazgos.py validar` | check, CI | activo |
| Pieza piloto que no cuadra con su receta | prueba | `pilotos_versionados.rs` | check, CI | activo |
| UTM construido en `f32` (bug de los tubos, docs/15) | texto | STANDARDS, Ingeniería | revisor | texto |
| Comando `op` nuevo sin decisión de Jonnathan | texto | STANDARDS, Arquitectura | revisor | texto |
| Prueba de feature: piezas de respaldo («sin dato», dibujo dicho) por la app | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature: tornillería por unión por la CLI | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature: `redes vista` (SVG) | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature a medias: ingesta SWMM y EPANET por la CLI, capturas con el binario real, `.glb` releído, `proyecto plantilla`, `empaquetar.ps1` | prueba | features.md, filas `parcial` | check | pendiente |
| Un guion de demo de la app deja de reproducirse | prueba | `redes-app/src/versioned_scripts.rs`: recorre `docs/`, `demo/`, `demos/`… y juega clic, arrastre, rueda, `key` y `type`; `the_search_walkthrough_presses_its_keys` mira qué deja el guion de `buscar` | check | activo |

Cada fila activa de nivel arquitectura se prueba sembrando una violación: la herramienta falla y se
retira la violación.

### Violaciones sembradas (2026-12-14)
Una violación mínima por guardia, `cargo test` de la guardia, fallo comprobado y archivo restaurado;
ninguna quedó en el árbol ni en un commit.

| Regla | Violación sembrada | Prueba que falló | Línea clave del fallo |
|---|---|---|---|
| `fachada-unica` | `use redes_core::model::Dato` en `redes-cli/src/svg.rs` | `facade_only`: `the_cli_and_the_app_import_only_from_the_facade` | `panicked at crates\redes-core\tests\facade_only.rs:119:5` |
| `capas-sin-ciclos` | `crate::model` nombrado desde `geom` (capa baja) | `module_layers`: `the_bottom_layer_names_only_what_it_is_allowed_to` y `modules_form_no_cycle_besides_the_known_upward_edges` | `panicked at …module_layers.rs:231:9` y `:269:9` |
| `io-por-puertos` | `std::fs::metadata` en `geom.rs` | `io_ports`: `only_the_disk_adapters_name_std_fs` | `panicked at …io_ports.rs:81:5` |
| `canal-unico-de-cambios` | segunda llamada a `api::guardar(` en `redes-cli/src/main.rs` | `canal`: `the_cli_writes_a_project_in_one_place` | `left: 2  right: 1` (`main.rs:845` y la sembrada) |
| `claves-de-familia-en-tabla` | `"saneamiento.pozo"` literal en `redes-cli/src/svg.rs` | `family_keys`: `a_family_key_is_written_only_in_the_family_table` | `redes-cli/src\svg.rs:66: saneamiento.pozo` |
| manifiesto desde el núcleo (C4, 2026-12-15) | el código de antes de C4: `manifest.insertar`/`retain`/`guardar` en `hornear.rs` y `bib.insertar`/`bib.guardar` en `main.rs` | `manifiesto_bajo_cerrojo`: `ca13_the_cli_never_writes_a_manifest` | `the CLI writes a manifest: ["…hornear.rs:479", …, "…main.rs:963"]` |
| `error-tragado` (retro 15/12) | `let _ = std::fs::remove_file("x");` en `redes-cli/src/main.rs` | `check.ps1 -Crates redes-cli`, paso clippy | `redes-cli clippy::let_underscore_must_use subió de 38 a 39: trata el error o propágalo con contexto …` |
| `fs-en-los-bordes` (retro 15/12) | `std::fs::write` en `redes-cli/src/cantidades.rs` | `io_ports`: `the_cli_and_the_app_reach_the_disk_only_from_the_known_files` | `new disk access in the CLI or the app: … ["redes-cli/src/cantidades.rs"]` |
| `function_length` | función de 151 sentencias en `redes-cli/src/svg.rs` | `function_length`: `no_function_exceeds_the_limit` | `redes-cli/src/svg.rs: seeded_long_function (153 lines)` |

Hueco encontrado al sembrar: `module_layers`, `io_ports`, `function_length` y `family_keys` dejan de
leer un archivo en su `#[cfg(test)] mod` final; código de producción escrito **después** de ese módulo no
lo ven (la primera siembra en `geom.rs` pasó por eso). Pendiente: que las guardias salten solo el
bloque del módulo de pruebas, no el resto del archivo.

## Retro del 15/12: clases repetidas
Tras C1–C6. Cada clase que `hallazgos.py repetidas` daba sin regla tiene aquí su regla o su razón.

| Clase | Hallazgos | Decisión |
|---|---|---|
| `fia/error-tragado` | FIA-01, FIA-04, FIA-07–10, UX-02, UX-07 de la auditoría | regla `error-tragado` (lint). Lo ya escrito queda en la línea base y lo arregla la épica 14 |
| `arq/import-prohibido` | ARQ-04, ARQ-06, ARQ-07 | regla `fs-en-los-bordes` (ARQ-04). ARQ-06 necesita un ADR de capas y ARQ-07 es configuración: van en la épica 14 |
| `ux/estado-faltante` | UX-03, UX-04, UX-05, UX-08, UX-09, UX-12 y las de C4/C5 | texto: el estado vacío, de error o de lista cortada depende de lo que significa la pantalla, y ninguna herramienta lo decide. La spec que toca la app lista sus estados (carga, vacío, error, cortado) como criterios, cada uno con su captura `--snap` (REVIEW.md) |
| `pru/criterio-sin-test` | PRU-05, PRU-06, PRU-08, PRU-09 | los cuatro son pruebas que faltan desde antes de la fábrica y son tickets de la épica 14. Los de C3–C5 (PRU-02, PRU-04, PRU-11, PRU-12) los encontró la revisión y se cerraron con su prueba antes de aprobar: ahí la red funcionó. Sin regla nueva |
| `ren/sin-medicion` | REN-01, REN-03, REN-06, REN-07 | son caminos calientes sin fase en el banco, no frases sin cifra (eso ya lo frena `documentos.py mediciones`). Cada arreglo de la épica 14 añade su fase al banco. Sin regla nueva |
| `dat/proyecto-danado` | DAT-13 y las abiertas de C4/C5 (copias, caché y rescate junto al `.redes`) | las propiedades de las filas «Proyecto dañado» siguen activas. Lo que se repite es un archivo junto al `.redes` que se acepta sin comprobar largo, huella ni identidad: la épica 14 lo resuelve con un solo dueño de esos archivos (necesita ADR), que es el nivel arquitectura |

## Compuerta
Dos niveles (decisión del 14/12), en `scripts/check.ps1` (pendiente de escribir y probar):

- `check` (rápido): `cargo fmt … --check` · `documentos.py agents`, `huerfanos` y `mediciones` contra
  `tools/fabrica/documentos.baseline` · `hallazgos.py validar` · clippy `correctness` y `cargo test` de los
  crates tocados respecto de `main` (commits, árbol y archivos nuevos; si cambia `redes-core`, los
  manifiestos o cualquier ruta que no sea documentación, los tres crates; `-Crates` los fuerza) · las cinco
  guardias de arquitectura y `function_length` siempre (dentro de los tests si se prueban `redes-core` y
  `redes-cli`). Va antes de reportar un ticket y en el hook pre-push. Medido el 14/12
  (`docs/fabrica/evidencia/check-2026-12-14.txt`): 0,3 min en caliente con un cambio solo de docs, 2,1 min la
  primera vez (compila las guardias y la CLI) y 9,6 min con un cambio en `redes-core` (531 s de pruebas).
- `check -Completo`: lo mismo que el job `calidad` del CI, que ahora solo llama a este script (fmt, clippy
  de los tres crates con la línea base de `clippy::all` y del núcleo sin demos, `cargo test --workspace`,
  release, biblioteca oficial `--estricto`, banco) más los lints de documentos y hallazgos. Va antes de
  `revisar` y de abrir un PR, y en el CI. Medido el 14/12 con el release desde cero
  (`docs/fabrica/evidencia/check-2026-12-14.txt`): 29,9 min, de ellos 865 s de release, 499 s de pruebas y 394 s
  de banco.
- Línea base de `clippy::all`: 18 avisos distintos en `crates/` (12 núcleo, 3 CLI, 3 app), en
  `tools/fabrica/clippy-all.baseline`; los de `vendor/rune` (dependencia por ruta, no se edita) no
  cuentan. `-Completo` falla si sube y avisa para bajar el número si baja.
- Línea base de documentos: 35 problemas al instalar la compuerta (11 de `agents`, del AGENTS.md anterior
  a la fábrica, y 24 huérfanos); con la poda del 14/12 quedan 16 huérfanos históricos (consejo, informes),
  en `tools/fabrica/documentos.baseline`. Solo baja, y `check` avisa cuando una línea ya no aplica.
- Fuera de check: `mutar.ps1 -Solo` por ticket ING, DAT y FIA; la pasada completa por bloque y en el CI (4 partes).

Hooks: nada en pre-commit; pre-push = `check` rápido (`.githooks/pre-push`, se activa por clon con
`git config core.hooksPath .githooks`). Una compilación a la vez en esta máquina: `check` pone
`CARGO_BUILD_JOBS=2` fuera del CI si no viene dado.

## Plan de pruebas
| Tipo | Qué se prueba aquí | Herramienta | Cuándo |
|---|---|---|---|
| Unitarias e integración | interfaz de `api` y módulos del núcleo; órdenes de la CLI con el binario real | `cargo test` | check |
| Prueba de feature (regresión y demo) | una por feature: orden de la CLI de punta a punta sobre un proyecto demo y, si toca la UI, `--snap` o `--script` de la app | `cargo test` + `redes-app --snap` | check · demo al cerrar construir |
| Regresión escondida | tests borrados, apagados o cambiados sin estar en la spec | `regresion.py` | revisar |
| Casos de validación | los de `docs/DOMINIO.md`: oráculo CRS, DXF de ida y vuelta, EPANET y SWMM a plan, quebrada del TIN; tornillería pendiente de norma | `cargo test` | check |
| Propiedades | `comando-fallido-intacto`, `guardar-abrir-identidad` | proptest 1.12.0 | check |
| Golden | `redes esquema`; DXF, GeoJSON, CSV y acta del demo | insta 1.49.0; los cambios los aprueba el revisor y Jonnathan los ve en la puerta 3 | check |
| Mutación | código tocado por ticket; completa por bloque; umbral 0 | `scripts/mutar.ps1` | ticket ING/DAT/FIA · bloque · CI |
| Rendimiento | banco de 20k tramos; cifras en docs/21 | `--test banco` | CI |

Demo: `scripts/demo.ps1 <feature>` (guiones en `demos/`). La CLI se graba con vhs (`.tape`, mp4); la app,
con su propio `--video` de Rune reproduciendo el guion (por omisión) o con ffmpeg gdigrab sobre la ventana
«Redes — visor 3D» (`-Grabador gdigrab`; con `--script` Rune corre sin ventana, así que gdigrab graba sin
guion, guiado a mano). Los videos van a `~/.fabrica/demos/redes/<cambio>/`, con su `.commit`, y luego
corre `demos.py`. Listar tests: `scripts/demo.ps1 -ListarTests [-Salida f.txt]`, sobre
`cargo test --workspace -- --list` (la configuración del CI), un id `<paquete>/<tipo>:<objetivo>::<test>`
por línea. Corrido el 2026-12-14 (`docs/fabrica/evidencia/demo-2026-12-14.txt`): `-ListarTests` da 1656
tests (17 min con la compilación, en evidencia/) y los 105 de features.md existen; `validar` (vhs v2.0.0, 23 s
de video, en evidencia/) y `buscar` (Rune `--video` con el `redes-app` de depuración) grabaron en
`~/.fabrica/demos/redes/fabrica-configurar/` con su `.commit`. Un release de `redes-app` no trae la feature `keys-overlay` de Rune: el script lo
graba sin `--pointer` ni `--keys` y lo avisa. `-Grabador gdigrab` no se ha probado.

Inventario de adopción (feature → prueba de punta a punta): [features.md](features.md). De 53 features,
45 tienen prueba, 5 la tienen a medias y 3 no: quedan `pendiente` en el mapa (filas «Prueba de feature»).

Un golden solo cambia si el ticket lo pide; el diff lo muestra y el revisor lo mira.

## Herramientas
Consultadas en crates.io (`https://crates.io/api/v1/crates/<nombre>`) el 2026-12-14. Las nuevas se fijan en
`Cargo.lock` al instalarlas.

| Herramienta | Versión | Fuente (URL) | Último lanzamiento | Consultado | Licencia |
|---|---|---|---|---|---|
| proptest | 1.12.0 | https://crates.io/crates/proptest | 2026-10-10 | 2026-12-14 | MIT OR Apache-2.0 |
| insta | 1.49.0 | https://crates.io/crates/insta | 2026-10-03 | 2026-12-14 | Apache-2.0 |
| rustfmt y clippy | los del toolchain | vienen con Rust | — | — | MIT OR Apache-2.0 |
| scripts/mutar.ps1 | propio | este repo | — | — | MIT |
| vhs | v2.0.0 (dda4e9d), winget; `vhs --version` | https://github.com/charmbracelet/vhs | — | 2026-12-14 | MIT |
| ffmpeg (gdigrab) | 9.0-full_build-www.gyan.dev, winget; `ffmpeg -version` | https://ffmpeg.org/ffmpeg-devices.html#gdigrab | — | 2026-12-14 | LGPL/GPL |
| documentos.py, regresion.py, hallazgos.py | copia de la skill `fabrica` del 2026-12-14 | `tools/fabrica/` (origen: `~/.claude/skills/fabrica/scripts/`) | — | 2026-12-14 | — |

Descartadas: cargo-mutants 27.1.0 (se mantiene `mutar.ps1`), cargo-nextest 0.9.152 (no hace falta con el
runner actual), cargo-modules 0.28.0 (las guardias ya comprueban los ciclos).

## Sin verificar
- `INSTA_UPDATE=no` en el runner de GitHub (aquí: `cargo insta test --accept` crea los snapshots y dos
  corridas con `INSTA_UPDATE=no` pasan iguales). proptest guarda las semillas que fallan en
  `<test>.proptest-regressions` junto a la prueba (`FileFailurePersistence::WithSource`), comprobado.
- El job `calidad` llamando a `scripts/check.ps1 -Completo` en el runner de GitHub: probado solo en esta
  máquina (pwsh 7.7 y Windows PowerShell 5.1), no en el CI.
- `tools/fabrica/documentos.py` busca las plantillas en `tools/plantillas/`, que no se copió: aquí no
  detecta marcadores de plantilla sin llenar. Su `agents` recorre todo el repo, `target/` incluido, y
  es la parte lenta del lint.
- `el_terreno_de_1m_cabe_en_el_presupuesto` (`tests/rendimiento.rs`, presupuestos de tiempo en depuración)
  falló una vez dentro de la suite y pasó sola (evidencia en `docs/fabrica/evidencia/check-2026-12-14.txt`): es
  sensible a la carga de la máquina; no se tocó.
- `scripts/demo.ps1 -Grabador gdigrab` (ventana real por título): no se ha corrido.
