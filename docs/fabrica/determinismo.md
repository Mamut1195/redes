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
| Una prueba no detecta el cambio que dice proteger | mutación | `scripts/mutar.ps1`, 0 sobrevivientes | ticket (`-Solo`), por bloque, CI | activo |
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
| documentos.py, regresion.py, hallazgos.py | copia de la skill `fabrica` del 2026-12-14; `documentos.py` y `regresion.py` igualados con la skill el 2026-12-16 | `tools/fabrica/` (origen: `~/.agents/skills/fabrica/scripts/`, con sus `test_*.py`) | — | 2026-12-16 | — |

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
