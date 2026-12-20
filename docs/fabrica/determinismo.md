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
| Un código `E_*`/`W_*` escrito como literal en la CLI o la app fuera de su tabla (clase `arq/logica-fuera-de-lugar`, retro 16/12) | arquitectura | `codes_in_their_table.rs`: `error_and_warning_codes_are_named_from_their_table`, regla `codigos-en-su-tabla`; cuenta por archivo fuera de las filas de `WARNING_CODES` y salta todo `#[test]`/`#[cfg(test)]` del archivo; lista `KNOWN_LOOSE_CODES` que solo baja | check, CI | línea base (49 en 11 archivos) |
| `api` reexporta un nombre que ningún código de producción de la CLI ni de la app usa (clase `arq/contrato-roto`, retro 17/12) | arquitectura | `facade_reexports_used.rs`: `every_name_the_facade_reexports_is_used_by_the_cli_or_the_app`, regla `reexportacion-con-uso`; lee los `pub use crate::…` de `api.rs` (un alias cuenta por su nombre nuevo) y busca cada nombre como identificador en `redes-cli/src` y `redes-app/src` fuera de comentarios, cadenas, `use` y pruebas; lista `KNOWN_UNUSED` que solo baja. No atrapa un nombre igual a otro identificador de la CLI o la app | check, CI | línea base (139) |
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
| Una lectura de la CLI (`objeto ver` de un nodo y de un tramo, `proyecto historial --codigo`) pasa de 1 000 ms de punta a punta con 20k tramos y un journal de 20 000 entradas (Paridad CLI–app, CA-29) | prueba | `crates/redes-cli/tests/banco_lectura.rs` (`#[ignore]`, release: el binario real, mediana de 7 corridas) | `check -Completo` (paso «lecturas de punta a punta»), CI | activo (cifras en docs/21 §4.44, de `docs/changes/archive/2026-12-17-paridad-cli-app/evidencia/11-rendimiento.md`) |
| Una prueba no detecta el cambio que dice proteger | mutación | `scripts/mutar.ps1`, 0 sobrevivientes; el patrón aparece una sola vez (sensible a mayúsculas; `Todas = $true` declara una mutación de todas las apariciones) y un mutante que no compila cuenta como «no compila», no como detectado (retro 17/12) | ticket (`-Solo`), por bloque, CI | activo |
| Tests de otra feature borrados, apagados o cambiados sin estar en la spec | prueba | `tools/fabrica/regresion.py diff` (también `#[test]` borrados en `src/**/*.rs`, retro 16/12) y `comparar` (traduce ids de cargo a archivos, retro 16/12) | revisar | activo |
| Un CA nombrado solo por tests Rust en `src/` (`tests.rs`, `#[cfg(test)] mod`) sale como «sin test» | prueba | `tools/fabrica/documentos.py tests` cuenta las líneas añadidas dentro de `#[test]` o `#[cfg(test)]` (retro 16/12) | revisar | activo |
| AGENTS.md fuera de presupuesto; documentos huérfanos; cifras sin respaldo en documentos vivos | lint | `tools/fabrica/documentos.py agents` (80 líneas), `huerfanos` y `mediciones`; lo ya roto en `tools/fabrica/documentos.baseline` | check, CI | línea base (16 huérfanos históricos; 35 al instalar) |
| Registro de hallazgos inválido | lint | `tools/fabrica/hallazgos.py validar` | check, CI | activo |
| Pieza piloto que no cuadra con su receta | prueba | `pilotos_versionados.rs` | check, CI | activo |
| UTM construido en `f32` (bug de los tubos, docs/15) | texto | STANDARDS, Ingeniería | revisor | texto |
| Comando `op` nuevo sin decisión de Jonnathan | texto | STANDARDS, Arquitectura | revisor | texto |
| Prueba de feature: piezas de respaldo («sin dato», dibujo dicho) por la app | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature: tornillería por unión por la CLI | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature: `redes vista` (SVG) | prueba | falta; ver features.md | check | pendiente |
| Prueba de feature a medias: ingesta SWMM y EPANET por la CLI, capturas con el binario real, `.glb` releído, `proyecto plantilla`, `empaquetar.ps1` | prueba | features.md, filas `parcial` | check | pendiente |
| Un botón, un atajo o un dato de la app sin camino en la CLI, o un texto del inspector distinto del que da su orden (Paridad CLI–app, CA-22…CA-24) | prueba | `crates/redes-app/src/paridad.rs`, regla `paridad`: tabla `PARIDAD` (cada clave o familia de claves con su `op`, su orden de `redes esquema` con la fila de `objeto ver` o un puntero JSON, «presentación» con motivo o «decidido» con su D# o apartado de docs/25) y `OP_COMMANDS` (cada `op` con su orden propia); pruebas en `paridad/tests.rs` sobre el `--tree` de los estados de referencia, cada pestaña y cada desplegable, las teclas que toma `keyboard::on_key` y `redes esquema` corrido una vez; sus 8 pruebas tardan 7,8 s en depuración (out/paridad-cli-app/evidencia/paridad-10.txt) | check (siempre que entren `redes-app` o `redes-cli`, el paso «binario redes» compila `redes-cli` antes de las pruebas: las de la app corren el primer `redes.exe` sobre su binario, revisar r1 B2; con las pruebas de `redes-app`, o como paso «guardia PARIDAD» si cambia `redes-cli` o docs/22–25 sin ella, que corre `paridad::`, `card_parity`, `cli_reads_as_app` y `cli_equals_app`), CI | activo |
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
| `codigos-en-su-tabla` (retro 16/12) | `"W_SEMBRADO"` en `redes-cli/src/cantidades.rs` y `"E_ARG_INVALID"` en `redes-app/src/element_picker.rs` | `codes_in_their_table`: `error_and_warning_codes_are_named_from_their_table` | `redes-app/src/element_picker.rs: 1 (known 0): ["E_ARG_INVALID"]` y `redes-cli/src/cantidades.rs: 1 (known 0): ["W_SEMBRADO"]` |
| `paridad` (Paridad CLI–app, 17/12) | botón `cinta-sembrada` en `review_actions` de `redes-app/src/ribbon.rs` y la fila Este del inspector con 2 decimales en `inspector.rs` (`{:.2}`) | `paridad::tests`: `ca22_every_key_of_the_window_has_its_row` y `ca24_every_datum_of_the_window_is_its_command_s_text` | `1 keys without a row in PARIDAD: cinta-sembrada` (`paridad\tests.rs:443:5`) y `VL-111: inspector-este: la ventana "755880.00 m", la orden "755880.000 m"` (`:600:5`); log en `out/paridad-cli-app/siembra-10.log` |
| `paridad`, binario de la guardia (revisar r1 B2, 17/12) | `target\debug\redes.exe` y `target\debug\deps\redes.exe` cambiados por el de `main` (sin `objeto ver`, `out/paridad-cli-app/bin-main/`) | `scripts/check.ps1 -Crates redes-app`: el paso «binario redes» lo recompila antes de las pruebas | sin el paso, `cargo test -p redes-app paridad::` da 5 de 8 en rojo («la orden «objeto ver» no está en redes esquema»); con él, `check` VERDE y el binario vuelve a tener `objeto ver` (`docs/changes/archive/2026-12-17-paridad-cli-app/evidencia/r2-siembra-b2.txt`) |
| `reexportacion-con-uso` (retro 17/12) | `WeightLine` vuelto a reexportar en `api::inspector` (`crates/redes-core/src/api.rs`), el caso de Paridad CLI–app | `facade_reexports_used`: `every_name_the_facade_reexports_is_used_by_the_cli_or_the_app` | `redes_core::api re-exports names no production code of the CLI or the app uses: ["inspector::WeightLine"]. Remove the re-export from crates/redes-core/src/api.rs (a core test imports the name from its own module, redes_core::<module>::<name>) or use it from the CLI or the app; do not add it to KNOWN_UNUSED` (`facade_reexports_used.rs:485:5`) |
| `mutar.ps1`, mutante que no compila (retro 17/12) | el reemplazo de antes de `inspector-peso-despiece-oculto` (`None::<api::inspector::WeightLine>`), en una copia del script | `mutar.ps1 -Solo inspector-peso-despiece-oculto` | con el script de `main`: `Detectada por the_inspector_weighs_a_component_like_the_bill_of_materials`, salida 0; con el nuevo: `NO COMPILA … error[E0425]` y `inspector-peso-despiece-oculto (no compila)`, salida 1 |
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

## Retro del 16/12: tras F25-06
Salidas de antes y después, y las pruebas nuevas en rojo con los scripts de antes:
`docs/fabrica/evidencia/retro-2026-12-16.txt`. Las dos herramientas se cambiaron en la skill
(`~/.agents/skills/fabrica/scripts/`, con pruebas en `test_regresion.py` y `test_documentos.py`) y se copiaron
idénticas a `tools/fabrica/`.

### Herramientas arregladas
**`documentos.py tests`.** Fallo pasado (F25-06, ronda 1): dijo «CA-16 no lo nombra ningún test» con seis
`ca_16_*` en `crates/redes-app/src/element_picker/tests.rs`, porque solo contaba archivos de test por nombre
(`tests/`, `*_test.rs`). Ahora `tests.rs` es archivo de test y, en cualquier otro `.rs`, cuenta la línea
añadida que cae dentro de una función `#[test]` o de un bloque `#[cfg(test)]` (llaves emparejadas sin contar
cadenas, caracteres ni comentarios). Un CA en código de producción sigue sin contar. Caso real
(`tests <spec archivada> --base 407d6992`): antes `CA-16 no lo nombra ningún test…`, salida 1; después
`documentos en orden`, salida 0.

**`regresion.py`.** Fallo pasado (B5 de F25-06): dos `#[test]` salieron de `crates/redes-core/src/biblioteca.rs`
fuera de la lista cerrada y ninguna herramienta lo dijo; lo encontró un cotejo a mano.
- `diff` compara los nombres `#[test]` de cada `.rs` cambiado que no es de test entre la base y la cabeza; un
  nombre que baja en un archivo y sube en otro del mismo diff se movió. Nueva opción `--head`. Con
  `--base 407d6992 --head 85439f8b` y la spec de la puerta 2 (`e78e8acf`): antes `sin regresión escondida`,
  salida 0; después nombra los dos tests de `biblioteca.rs`, salida 1. Con la spec final, que ya los lista:
  salida 0.
- `comparar` traduce cada id de cargo (`paquete/tipo:objetivo::modulo::test`) a los archivos que pueden
  contenerlo (`src/lib.rs`, `src/<modulo>.rs`, `src/<modulo>/mod.rs`, `src/main.rs`, `tests/<objetivo>.rs`… bajo
  `<prefijo>/<paquete>/`; el doctest da su ruta) y lo coteja con la lista. Con `r1-tests-main.txt` y
  `r1-tests-rama.txt`: antes 14 problemas con cualquier spec (ninguna ruta casaba con un id); después 2 con la
  spec de la puerta 2 (los de `biblioteca.rs`, justo B5) y 0 con la final.

### Propuesta: códigos `E_`/`W_` solo en su tabla (clase `arq/logica-fuera-de-lugar`)
Guardia en el estilo de `family_keys.rs`, escrita en `crates/redes-core/tests/codes_in_their_table.rs`
(fila `codigos-en-su-tabla` del mapa, con su violación sembrada); ratificada por el usuario el 16/12 (acepta las recomendaciones de la retro).
- Lee el código de producción de `crates/redes-cli/src` y `crates/redes-app/src` (sin `tests.rs`, carpetas
  `tests/`, `demo*` ni el código de `#[test]` y `#[cfg(test)]`, en cualquier lugar del archivo, no solo el
  módulo final: así se cierra el hueco de «Violaciones sembradas») y falla con todo literal `"E_…"`/`"W_…"`
  fuera de las tablas `WARNING_CODES` de la CLI (el contrato que publica `redes esquema`, ya con su golden).
- Lista conocida por archivo que solo baja, como `EDGE_FILES_ON_THE_DISK`; mensaje: «un código `E_*` se
  nombra como `ErrorCode` desde `api`; un `W_*`, con la constante de su tabla».
- Antes de aceptarla: sembrar `"E_ARG_INVALID"` en un archivo de `redes-app/src` y ver el fallo.

Conteo de hoy (rama en `85439f8b`, código de producción): 63 literales en 11 archivos de la CLI, 29 códigos
distintos; la app, ninguno (9 más en las pruebas de ambos crates). De los 63, 14 son filas de `WARNING_CODES`
(`main.rs` 10, `hornear.rs` 3, `limpiar.rs` 1) y quedarían fuera de la regla: la línea base es de **49**.
- 39 `E_*`, todos ya en la tabla `ErrorCode` del núcleo: `exportar.rs` 10, `main.rs` 8, `hornear.rs` 8,
  `validar.rs` 7, `ficha.rs` 3, `acta.rs`, `observaciones.rs` y `perfil.rs` 1 cada uno.
- 10 `W_*` fuera de su tabla: `main.rs` 4 (líneas 748, 1072, 1113, 2015), `hornear.rs` 3 (203, 447, 463),
  `limpiar.rs` 1 (124), y dos constantes sueltas:
  `loose_element.rs:267` `W_DESPIECE_INVALIDO` (la observación 5 de F25-06: la CLI repite la comprobación de
  `redes.despiece/1`) y `superficie.rs:33` `W_SUPERFICIE_SIN_REFERENCIA`.
Lo que no atrapa: B4 (tipos copiados en vez de bajarlos de capa) ni que la app decida qué capa gana
(`element_picker.rs:149`); esos siguen en STANDARDS y en el revisor.

### Clases repetidas (`hallazgos.py repetidas`, 16/12)
| Clase | Hallazgos | Decisión |
|---|---|---|
| `arq/contrato-roto` (nueva) | F25-06 r1 ARQ-08 (reexportaciones de `api` sin uso; `Storage` crece sin D61), r2 ARQ-05 (`data` que no es objeto envuelto en `resultado`) | sin regla común: dos formas distintas. El contrato de la CLI ya tiene golden y pruebas (filas «Contrato roto»). Candidata si se repite: una guardia junto a `facade_only.rs` que falle con un nombre que `api` reexporta y ni la CLI ni la app usan. ARQ-05 va con su ticket de F25 |
| `arq/logica-fuera-de-lugar` (nueva) | F25-06 r1 ARQ-04 (B4), ARQ-10 (obs. 5); antes ARQ-03 de la auditoría, ya con regla | la propuesta de arriba (arquitectura, línea base 49), a aprobar. B4 queda en texto (STANDARDS: el tipo baja de capa) |
| `pru/test-no-falla-sin-cambio` (nueva) | F25-06 r1 PRU-05 (B5), auditoría PRU-04 | B5: `regresion.py` arreglado (arriba), nivel prueba en revisar. PRU-04 (prueba débil de `exportar_ifc.rs`) la cubre la mutación (`mutar.ps1`, 0 sobrevivientes) |
| `fia/error-tragado` | + F25-06 r2 FIA-03 | sin cambio: FIA-03 es la espera del cerrojo del rescate, no un `Result` descartado; va por su ticket de F25 |
| `dat/proyecto-danado` | + F25-06 r1 DAT-09, r2 DAT-01 (y B1) | sin cambio de nivel; F25-06 lo confirma: el cerrojo por `.redes` no alcanza para archivos de la carpeta. El ADR del dueño único de la épica 14 debe cubrir también `biblioteca/elementos/` |
| `ren/sin-medicion` | + F25-06 r2 REN-04 | sin cambio |
| `ux/estado-faltante` | + F25-06 r1 UX-06, UX-07 (cerrados en la ronda 2) | sin cambio |
| `pru/criterio-sin-test`, `arq/import-prohibido` | sin hallazgos nuevos | sin cambio. El falso rojo de CA-16 fue de la herramienta, no de esta clase: arreglado arriba |

Proceso: el orquestador que hace commit de un documento con trabajo del implementador en el índice usa
`git commit -- <ruta>` (`~/.agents/skills/fabrica/roles.md`); las capturas de aprobación llevan su `.commit`
como los videos (`~/.agents/skills/revisar/SKILL.md`, B3 de F25-06).

## Retro del 17/12: tras Paridad CLI–app
Parte de `hallazgos.py repetidas` (10 clases sin regla; total 145, 77 abiertos) y de las observaciones de
cierre de `2026-12-16-vista-de-cerca` y `2026-12-17-paridad-cli-app` (`verify.md`). Las salidas de antes y después
están en `docs/fabrica/evidencia/retro-2026-12-17.txt`. `metricas` (misma evidencia/): un solo cambio
con más de 2 rondas (`2026-12-15-un-solo-escritor`), 24 hallazgos nuevos en rondas posteriores, 2,5 % descartado.

### Guardia `reexportacion-con-uso` (clase `arq/contrato-roto`)
Fallo pasado, cinco veces: reexportaciones de `api` que solo usan pruebas del núcleo (vista de cerca r1 ARQ-08;
Paridad r1 ARQ-04, `history_label`, `TerrainCounts`, `WeightLine`, `LookRange`; r2 ARQ-01, `object_card_in`). Nivel
arquitectura en forma de prueba guardia, como `facade_only.rs`: `crates/redes-core/tests/facade_reexports_used.rs`.
Por qué no un nivel más fuerte: cerrar los módulos a `pub(crate)` (F15-13d) haría que el compilador viera el nombre
sin uso, pero las pruebas del núcleo importan de sus módulos y esa es la línea base de ~95 `pub mod`.
- Antes: ninguna herramienta; el revisor lo encontró tres veces. Después: 139 reexportaciones sin uso de producción
  de 617 leídas, en `KNOWN_UNUSED` (52 de `biblioteca`, 21 de la raíz, 19 de `exportar`, 8 de `inspector` con
  `object_card_in`, 7 de `ifc`…). Muchas son tipos de retorno que la CLI usa sin nombrarlos (`DxfWritten`,
  `OrthoReport`): quitarlos de la lista es trabajo de la épica 14, no de esta retro.
- Sembrada: `WeightLine` de vuelta en `api::inspector` → la prueba falla nombrando `inspector::WeightLine` y qué
  hacer (fila en «Violaciones sembradas»); retirada.

### `scripts/mutar.ps1` (clase `pru/test-no-falla-sin-cambio`)
Fallos pasados: Paridad r1 PRU-06 (`rescate-ilegible-como-ausente` solo «detectada» porque no compilaba) y r2 PRU-02
(`inspector-peso-despiece-oculto` dejó de compilar al quitar `WeightLine` de la fachada y siguió saliendo como
detectada; `[regex]::Replace(…, 1)` reemplaza todas las apariciones).
- `[regex]::Replace(texto, patrón, reemplazo, 1)` tomaba el 1 como `RegexOptions.IgnoreCase`: no limitaba a una
  aparición y además casaba sin mayúsculas. Ahora se cuentan las apariciones sensibles a mayúsculas y **un patrón que
  aparece más de una vez falla** («el patrón aparece N veces»), salvo que la mutación declare `Todas = $true`.
  Elegido sobre «reemplazar la primera» porque cuál es la primera cambia cuando alguien edita el archivo, y la
  mutación se movería a otro sitio sin que ninguna salida lo diga.
- `-Comprobar`: antes `Los 1328 patrones aplican.` (salida 0); con la regla y sin marcar nada, 15 fallan por
  ambiguos (`corte-tubos` 2, `registro-forma-no-canonica` 11, `clic-sin-exageracion` 5, `rescate-abrir` de
  `main.rs` 3…). Con el script viejo las 15 cambiaban todas sus apariciones y así se dieron por detectadas: llevan
  `Todas = $true` para conservar lo verificado. Después: `Los 1328 patrones aplican.` (salida 0). Ninguno de los
  1328 cambiaba de número de apariciones por la mayúscula.
- Un mutante que no compila (`error[E…]` o `could not compile`) sale `NO COMPILA` con el primer error y cuenta como
  falla (`(no compila)`, salida 1); «detectada» exige `test result: FAILED` o `error: test failed`; cualquier otra
  salida de cargo es `SIN VEREDICTO` y también falla. Sembrado con el reemplazo viejo de
  `inspector-peso-despiece-oculto`: el script de `main` dice `Detectada`, salida 0; el nuevo `NO COMPILA`, salida 1.
- `inspector-peso-despiece-oculto` reparada: `breakdown_weight_line(&row).filter(|_| false)` compila y la tumba
  `the_inspector_weighs_a_component_like_the_bill_of_materials` (`-Solo`: detectada, salida 0).

### Clases repetidas (`hallazgos.py repetidas`, 17/12)
| Clase | Hallazgos nuevos desde el 16/12 | Decisión |
|---|---|---|
| `arq/contrato-roto` (5) | vista de cerca r1 ARQ-08; Paridad r1 ARQ-04, r2 ARQ-01 | regla nueva `reexportacion-con-uso` (arriba). ARQ-05 de F25-06 sigue con su ticket |
| `pru/test-no-falla-sin-cambio` (4) | Paridad r1 PRU-02 (la guardia PARIDAD corría con un `redes.exe` viejo; ya con su paso en `check` y su fila sembrada), r1 PRU-06 y r2 PRU-02 (mutantes que no compilan) | `mutar.ps1` cuenta «no compila» como falla y exige patrón único (arriba) |
| `arq/logica-fuera-de-lugar` (4) | vista de cerca r1 ARQ-07 (`seleccion.rs` copia constantes del pintor), Paridad r1 ARQ-07 (ficha armada por la app y el núcleo por separado) | sin cambio de nivel: la ficha ya la cubre `paridad` (CA-24); copiar funciones de otro módulo no lo decide una herramienta y queda en STANDARDS y el revisor |
| `seg/entrada-sin-validar` (2, nueva en la lista) | vista de cerca r1 SEG-06 (el aviso de preferencias copia el valor ajeno, U+202E) | sin regla: con la de la auditoría (SEG-07, ortofoto) son dos formas distintas. Candidata si se repite: una función única que sanee el texto ajeno de un aviso, con prueba de U+202E |
| `fia/error-tragado` (11) | vista de cerca r2 FIA-02 (clave por dirección del `Arc`), Paridad r0 FIA-01 (prueba de cerrojo inestable), r1 FIA-01 (azimut saneado y rechazado) | sin cambio: ninguno es un `Result` descartado, que es lo que mide la regla `error-tragado`; r0 FIA-01 es una prueba inestable y r1 FIA-01 una entrada mal saneada. Propuesta, a aprobar: reclasificarlos (`pru/…`, `seg/entrada-sin-validar`) en vez de contarlos aquí |
| `pru/criterio-sin-test` (6) | vista de cerca r1 PRU-09 (CA-12 y CA-14 solo en el banco con `#[ignore]`), Paridad r1 PRU-05 (la spec no lo decía) | sin cambio. Candidata: que `documentos.py tests` no cuente un CA nombrado solo por pruebas `#[ignore]` |
| `dat/proyecto-danado` (4), `ren/sin-medicion` (6), `ux/estado-faltante` (16) | vista de cerca DAT-01, DAT-05, REN-03 y seis de UX; Paridad r1 UX-03 | sin cambio respecto del 15 y el 16/12 |
| `arq/import-prohibido` (3) | ninguno | sin cambio |

## Compuerta
Dos niveles (decisión del 14/12), en `scripts/check.ps1` (pendiente de escribir y probar):

- `check` (rápido): `cargo fmt … --check` · `documentos.py agents`, `huerfanos` y `mediciones` contra
  `tools/fabrica/documentos.baseline` · `hallazgos.py validar` · clippy `correctness` y las pruebas de los
  crates tocados respecto de `main` (commits, árbol y archivos nuevos; si cambia `redes-core`, los
  manifiestos o cualquier ruta que no sea documentación, los tres crates; `-Crates` los fuerza) · las cinco
  guardias de arquitectura y `function_length` siempre (dentro de los tests si se prueban `redes-core` y
  `redes-cli`). Va antes de reportar un ticket y en el hook pre-push. Medido el 14/12
  (`docs/fabrica/evidencia/check-2026-12-14.txt`): 0,3 min en caliente con un cambio solo de docs, 2,1 min la
  primera vez (compila las guardias y la CLI) y 9,6 min con un cambio en `redes-core` (531 s de pruebas).
  Desde el 18/12 (compilación en tandas, ticket 02) las pruebas corren con cargo-nextest, cada prueba en su
  proceso y los binarios en paralelo; las doc-tests aparte con `cargo test -p redes-core --doc`; sin
  nextest instalado, `cargo test` con un aviso. `.config/nextest.toml` hace correr solas las que miden
  tiempos (cerrojos de `atomic_file`, `un_escritor` y el binario `banco`). El rápido no corre
  `banco_20k_tramos_quebrados_caben_en_la_gpu` (en depuración solo mide la memoria de GPU y es la prueba
  más larga): la corren `check -Completo`, en depuración y en el paso del banco en release, y el CI.
  Cifras antes y después en `docs/changes/2026-12-18-compilacion-en-tandas/evidencia/02-despues.md`.
- `check -Completo`: lo mismo que el job `calidad` del CI, que ahora solo llama a este script (fmt, clippy
  de los tres crates con la línea base de `clippy::all` y del núcleo sin demos, `cargo nextest run --workspace` y las doc-tests,
  release, biblioteca oficial `--estricto`, banco y las lecturas de la CLI de punta a punta, CA-29) más los lints de documentos y hallazgos. Va antes de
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
| Unitarias e integración | interfaz de `api` y módulos del núcleo; órdenes de la CLI con el binario real | cargo-nextest 0.9.154 (`cargo nextest run`; doc-tests con `cargo test --doc`) | check |
| Prueba de feature (regresión y demo) | una por feature: orden de la CLI de punta a punta sobre un proyecto demo y, si toca la UI, `--snap` o `--script` de la app | `cargo test` + `redes-app --snap` | check · demo al cerrar construir |
| Regresión escondida | tests borrados, apagados o cambiados sin estar en la spec | `regresion.py` | revisar |
| Casos de validación | los de `docs/DOMINIO.md`: oráculo CRS, DXF de ida y vuelta, EPANET y SWMM a plan, quebrada del TIN; tornillería pendiente de norma | `cargo test` | check |
| Propiedades | `comando-fallido-intacto`, `guardar-abrir-identidad` | proptest 1.12.0 | check |
| Golden | `redes esquema`; DXF, GeoJSON, CSV y acta del demo | insta 1.49.0; los cambios los aprueba el revisor y Jonnathan los ve en la puerta 3 | check |
| Mutación | código tocado por ticket; completa por bloque; umbral 0 | `scripts/mutar.ps1` | ticket ING/DAT/FIA · bloque · CI |
| Rendimiento | banco de 20k tramos; cifras en docs/21 | `--test banco` (en nextest, a solas) | check (en depuración, sin `banco_20k_tramos_quebrados_caben_en_la_gpu`) · `check -Completo` (todo el banco, depuración y release) · CI |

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
| cargo-nextest | 0.9.154 (binario oficial firmado de `https://get.nexte.st/latest/windows`; `cargo nextest --version`) | https://nexte.st | 2026-12-14 | 2026-12-18 | MIT OR Apache-2.0 |
| rust-lld | el del toolchain (enlazador de `x86_64-pc-windows-msvc` en `.cargo/config.toml`) | viene con Rust | — | 2026-12-18 | MIT OR Apache-2.0 |
| vhs | v2.0.0 (dda4e9d), winget; `vhs --version` | https://github.com/charmbracelet/vhs | — | 2026-12-14 | MIT |
| ffmpeg (gdigrab) | 9.0-full_build-www.gyan.dev, winget; `ffmpeg -version` | https://ffmpeg.org/ffmpeg-devices.html#gdigrab | — | 2026-12-14 | LGPL/GPL |
| documentos.py, regresion.py, hallazgos.py | copia de la skill `fabrica` del 2026-12-14; `documentos.py` y `regresion.py` igualados con la skill el 2026-12-16 | `tools/fabrica/` (origen: `~/.agents/skills/fabrica/scripts/`, con sus `test_*.py`) | — | 2026-12-16 | — |

Descartadas: cargo-mutants 27.1.0 (se mantiene `mutar.ps1`), cargo-modules 0.28.0 (las guardias ya
comprueban los ciclos). cargo-nextest, descartada el 14/12, entra el 18/12 con la compilación en tandas:
`check` y `mutar.ps1` la usan y caen a `cargo test` si no está.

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
