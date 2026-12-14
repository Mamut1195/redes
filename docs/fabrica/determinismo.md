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
| CLI o app importan el núcleo por fuera de `api` | arquitectura | `facade_only.rs`, regla `fachada-unica` | check, CI | activo (falta la violación sembrada) |
| Ciclos o aristas hacia arriba entre módulos del núcleo | arquitectura | `module_layers.rs`, regla `capas-sin-ciclos` | check, CI | activo (falta la violación sembrada) |
| El núcleo toca el disco, el reloj o el entorno | arquitectura | `io_ports.rs`, regla `io-por-puertos` | check, CI | activo (falta la violación sembrada) |
| Un cambio del proyecto se salta el canal de `Comando`, o se guarda en más de un sitio | arquitectura | `crates/redes-cli/tests/canal.rs`, regla `canal-unico-de-cambios` | check, CI | activo (falta la violación sembrada) |
| Una clave de familia escrita como literal fuera de la tabla | arquitectura | `family_keys.rs`, regla `claves-de-familia-en-tabla` | check, CI | activo (falta la violación sembrada) |
| La fachada se impone por prueba y no por visibilidad (~95 `pub mod`) | arquitectura | compilador (`pub(crate)`), F15-13d | check | línea base (~95) |
| Capas intermedias del núcleo sin nombre | arquitectura | niveles con nombre en `module_layers.rs` | check | pendiente (desviación de ARCHITECTURE.md) |
| Función de más de 150 líneas | lint | `function_length.rs` | check, CI | activo |
| `unwrap`, `expect`, `panic!` o `unreachable!` fuera de las pruebas | lint | clippy `deny` en los tres crates | check, CI | activo |
| Error de corrección | lint | `cargo clippy … -D clippy::correctness` | check, CI | activo |
| Avisos de clippy en general | lint | `clippy::all`, conteo que solo puede bajar | check, CI | línea base (N sin medir: pendiente) |
| Formato | lint | `cargo fmt -p redes-core -p redes-cli -p redes-app --check` | pre-push, check, CI | activo |
| Error del núcleo sin código de la tabla | tipos | `RedesError` + `ErrorCode` (D41) | compilador | activo |
| **Número sin fuente**: un `Dato` inventado o rellenado, o un «—» que se pierde | tipos + prueba | `Dato{valor,unidad,fuente}` y pruebas de «sin dato» por familia | check | activo en el tipo; texto en el resto (REVIEW, zona sensible) |
| **Proyecto dañado**: NaN, guardado no atómico, journal incompleto | prueba | pruebas de `project_io`, `atomic_file` y `canal.rs` | check, CI | activo |
| **Proyecto dañado**: un `Comando` fallido modifica el proyecto | propiedad | proptest, propiedad `comando-fallido-intacto` (y deshacer) | check | pendiente |
| **Proyecto dañado**: guardar y abrir no es la identidad | propiedad | proptest, propiedad `guardar-abrir-identidad` | check | pendiente |
| **Contrato roto**: órdenes, códigos `E_*` y `COMMAND_SPECS` | golden | insta, snapshot de `redes esquema` | check | pendiente |
| **Contrato roto**: exportaciones del demo (DXF R12, GeoJSON, CSV, acta) | golden | insta, snapshots sobre «la esperanza» | check | pendiente |
| **Contrato roto**: `ok:false` ⇔ salida ≠ 0 | prueba | pruebas de contrato con el binario real (`redes-cli/tests`) | check, CI | activo |
| `COMMAND_SPECS` distinto de lo que lee serde | prueba | prueba de `base::COMMAND_SPECS` (F15-14f) | check, CI | activo |
| Reproyección distinta de PROJ | prueba | oráculo `crs_proj.oraculo.json` (PROJ 9.9.0), 0,001 m | check, CI | activo |
| DXF de ida y vuelta | prueba | `dxf_round_trip` | check, CI | activo |
| Biblioteca oficial inválida | prueba | `redes biblioteca validar --capa biblioteca-oficial --estricto` | CI | activo |
| Rendimiento empeora | prueba | banco de 20k tramos (`--test banco`, release) | CI | activo (texto: comparar con docs/21) |
| Una prueba no detecta el cambio que dice proteger | mutación | `scripts/mutar.ps1`, 0 sobrevivientes | ticket (`-Solo`), por bloque, CI | activo |
| Tests de otra feature borrados, apagados o cambiados sin estar en la spec | prueba | `regresion.py diff` y `comparar` | revisar | pendiente (copiar a `tools/fabrica/`) |
| AGENTS.md fuera de presupuesto; documentos huérfanos | lint | `documentos.py agents` (80 líneas) y `huerfanos` | check, CI | pendiente |
| Registro de hallazgos inválido | lint | `hallazgos.py validar` | check | pendiente |
| Pieza piloto que no cuadra con su receta | prueba | `pilotos_versionados.rs` | check, CI | activo |
| UTM construido en `f32` (bug de los tubos, docs/15) | texto | STANDARDS, Ingeniería | revisor | texto |
| Comando `op` nuevo sin decisión de Jonnathan | texto | STANDARDS, Arquitectura | revisor | texto |
| Prueba de feature: piezas de respaldo («sin dato», dibujo dicho) por la app | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature: tornillería por unión por la CLI | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature: `redes vista` (SVG) | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature a medias: ingesta SWMM y EPANET por la CLI, capturas con el binario real, `.glb` releído, `proyecto plantilla`, `empaquetar.ps1` | prueba | features.md, filas `parcial` | check | pendiente |
| Un guion de demo de la app deja de reproducirse | prueba | `versioned_scripts.rs` (no recorre `demos/` ni juega `key`/`type`) | check | pendiente |

Cada fila activa de nivel arquitectura se prueba sembrando una violación: la herramienta falla y se
retira la violación. Está pendiente de hacer cuando la máquina esté libre (paso 4.3 de `configurar`).

## Compuerta
Dos niveles (decisión del 14/12), en `scripts/check.ps1` (pendiente de escribir y probar):

- `check` (rápido): `cargo fmt … --check` · clippy `correctness` de los crates tocados · `cargo test -p <crate tocado>` ·
  las cinco guardias de arquitectura y `function_length` · `documentos.py agents` y `huerfanos` ·
  `hallazgos.py validar`. Va antes de reportar un ticket y en el hook pre-push. Tiempo estimado: de 2 a 6 min en
  incremental [POR MEDIR].
- `check -Completo`: lo mismo que el job `calidad` del CI (fmt, clippy de los tres crates y del núcleo sin
  demos, `cargo test --workspace`, release, biblioteca oficial `--estricto`, banco). Va antes de `revisar`
  y de abrir un PR, y en el CI. Tiempo estimado: de 15 a 25 min en incremental [POR MEDIR]; 109 min desde cero
  (docs/21 §4.12).
- Fuera de check: `mutar.ps1 -Solo` por ticket ING, DAT y FIA; la pasada completa por bloque y en el CI (4 partes).

Hooks: nada en pre-commit; pre-push = `check` rápido. Una compilación a la vez en esta máquina.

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
por línea. Escrito el 2026-12-14 sin compilar: ni la grabación ni el listado se han corrido aún.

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
| documentos.py, regresion.py, hallazgos.py | de la skill `fabrica` | `~/.claude/skills/fabrica/scripts/` | — | — | — |

Descartadas: cargo-mutants 27.1.0 (se mantiene `mutar.ps1`), cargo-nextest 0.9.152 (no hace falta con el
runner actual), cargo-modules 0.28.0 (las guardias ya comprueban los ciclos).

## Sin verificar
- La configuración de insta (`cargo insta review` y `INSTA_UPDATE` en el CI) y la estrategia de proptest
  (número de casos, regresiones guardadas): comprobar en docs.rs al instalar.
- El conteo de avisos de `clippy::all` (línea base): sin medir.
- Los tiempos reales de `check` y `check -Completo`.
- Que `scripts/demo.ps1` grabe de verdad (vhs con PowerShell 5.1 en Windows, Rune `--video`, gdigrab por
  título) y que `-ListarTests` dé la lista: escrito sin compilar ni correr la app.
