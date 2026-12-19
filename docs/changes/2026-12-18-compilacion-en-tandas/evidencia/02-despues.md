# Evidencia del ticket 02: enlazador, depuración y nextest (CA-02, parte de CA-05)

Medido el 18 y 19/12 con `scripts/medir-compilacion.ps1`, el mismo método que `evidencia/01-antes.md`
(tibio = cambiar la fecha de `crates/redes-core/src/lib.rs`; `CARGO_BUILD_JOBS=2`, `CARGO_INCREMENTAL=1`,
`target/` del repo). Sin cambios de código entre el antes y el después (HEAD 0533b3a5 → bcc6daa6, solo
documentos). Registros en `out/compilacion/despues-02*/` (no versionado).

## Qué cambió
- `.cargo/config.toml`: `linker = "rust-lld"` para `x86_64-pc-windows-msvc` (el `rust-lld.exe` del
  toolchain 1.95.0; enlaza sin problemas los 99 binarios de prueba, `redes` y `redes-app`).
- `Cargo.toml`: `[profile.dev] debug = "line-tables-only"`. `[profile.release]` sin tocar.
- cargo-nextest 0.9.154, binario oficial firmado (Authenticode válido) en `~/.cargo/bin`, sin compilar.
- `scripts/check.ps1`: las pruebas con `cargo nextest run --no-tests=fail` y las doc-tests con
  `cargo test -p redes-core --doc` (el único crate con librería); las guardias (`--test …`) y PARIDAD (filtros
  por nombre) igual, ahora por nextest. Sin nextest cae a `cargo test` con un aviso. Los pasos del banco en
  release de `check -Completo` siguen con `cargo test --release` (un binario, `--nocapture`).
- `scripts/mutar.ps1` (BOM conservado): `cargo nextest run -p <paquete> [--test <Destino>] --no-tests=fail
  <Prueba>`; el veredicto sale del código de salida (0 sobrevive, 100 detectada, 4 ningún filtro casa) y
  «no compila» sigue mirando la salida. Sin nextest, el `cargo test` de antes con su lectura de la salida.
- `.config/nextest.toml`: corren solas (sin otra prueba al lado) las que miden tiempos: las de
  `atomic_file::tests` y `un_escritor` (cerrojos con plazos de cientos de ms) y el binario `banco` salvo la
  de GPU; `banco_20k_tramos_quebrados_caben_en_la_gpu` arranca primero (`priority = 100`).
- Por decisión del orquestador (19/12), `check` rápido no corre `banco_20k_tramos_quebrados_caben_en_la_gpu`
  (en depuración solo mide la memoria de GPU; los tiempos los compara en release): la corren
  `check -Completo` (depuración y el paso del banco en release) y el CI. Anotado en
  `docs/fabrica/determinismo.md` («Compuerta» y «Plan de pruebas»).

## Por qué corren solas (hallado al medir)
Con nextest en paralelo y sin `.config/nextest.toml` fallaron dos pruebas que con `cargo test` pasaban,
sin que el código fallara: `atomic_file::tests::a_chain_of_short_project_holds_does_not_time_out` (un plazo
de 250 ms vence con la máquina llena) y `banco_20k_tramos_dentro_del_umbral` («la escena crece ×11.5 de 5k a
20k tramos (máximo ×8)», `out/compilacion/despues-02-sin-solas/check-tibio.log`). A solas pasan. Ninguna
prueba se cambió ni se relajó.

## Antes y después
| Medida | Antes (`evidencia/01-antes.md`) | Después, A: con la de GPU | Después, B: sin la de GPU (lo que queda) |
|---|---|---|---|
| `check` rápido tibio | 18,2 min (1094 s) | 12,3 min (736 s) | 8,6 min (516 s) |
| — clippy | 85 s | 74 s | 92 s |
| — paso de pruebas | 959 s | 627 s | 384 s |
| — compilar las pruebas («Finished `test`») | 188 s | 103 s | 130 s |
| — correr las pruebas | 733 s (suma de 100 binarios en serie) | 478 s (nextest) | 222 s (nextest) |
| `cargo test --workspace --no-run` tibio | 281 s | 89 s | 89 s |
| — con algún enlazador vivo | ~209 s | ~38 s | ~38 s |
| memoria pico de compilación, `check` tibio | 5875 MB | 1413 MB | 1446 MB |
| memoria pico de compilación, `--no-run` tibio | 5696 MB | 1348 MB | 1348 MB |
| binarios de prueba | 99 | 99 | 99 |
| pruebas en la lista | 2098 | 2098 | 2098 |

Todas las cifras de la tabla salen de `evidencia/02-despues.md` (este archivo) y de los resúmenes de
`out/compilacion/` (`antes`, `despues-02-con-gpu`, `despues-02`, `despues-02-sin-solas` para el `--no-run`).
En A las pruebas que corren solas esperan a que termine la de GPU (332 s en A, `evidencia/02-despues.md`),
por eso B gana tanto. El calentamiento (`check` sin cambiar nada) bajó de 17,2 min a 10,5 min
(`evidencia/02-despues.md`), aún con la de GPU dentro.

Las cifras de memoria del muestreo son aproximadas (`evidencia/01-antes.md`, método): suman el *working set*
de `rustc`, `clippy-driver`, `cargo`, `rustdoc` y los enlazadores cada segundo.

## Más jobs
`--no-run` tibio con `CARGO_BUILD_JOBS=8`: 88 s frente a 89 s con 2 jobs, y memoria pico de compilación de
2393 MB frente a 1348 MB (`evidencia/02-despues.md`, `out/compilacion/despues-02-jobs8/`). Con el enlace
barato el camino crítico (`redes-core` y luego cada binario) no gana con más jobs: se queda en 2.

## Lista de pruebas (CA-02)
`evidencia/pruebas-antes.txt` (cada binario con `--list`) frente a `evidencia/pruebas-despues-02.txt`
(`cargo nextest list --run-ignored all`), comparadas con
`scripts/medir-compilacion.ps1 -Comparar evidencia/pruebas-antes.txt,evidencia/pruebas-despues-02.txt`:
2098 y 2098, 0 perdidas, 0 nuevas, las mismas 17 ignoradas y la misma doc-test. `check` rápido corre esas
2098 menos `banco_20k_tramos_quebrados_caben_en_la_gpu` (decisión anotada arriba); `check -Completo`, todas.

## Huellas y mutación
- Las huellas de salidas (`.glb` y pilotos horneados byte a byte, escena Blender, `validar`, goldens de
  insta) son pruebas del paso de pruebas: verdes en el calentamiento y en A y B con el perfil nuevo.
- `mutar.ps1 -Solo recetas-sin-buscar` (con `Destino`) y `-Solo normales-bit-a-bit` (sin `Destino`):
  detectadas con nextest en 59 s y 100 s (`evidencia/02-despues.md`); con nextest oculto, el aviso y
  `recetas-sin-buscar` detectada por `cargo test`. Códigos de nextest comprobados: un filtro que no casa da 4,
  uno que pasa da 0.

## Qué no se midió ni se revirtió
- Nada empeoró, así que nada se revirtió (clippy varía entre corridas sin cambio de configuración: 85, 74 y
  92 s, `evidencia/02-despues.md`).
- `debug = 0` frente a `line-tables-only` no se midió por separado (cada prueba pide recompilar todas las
  dependencias); tampoco se separó cuánto da `rust-lld` y cuánto la depuración reducida. Se deja
  `line-tables-only` porque conserva archivo y línea en los pánicos.
- En frío no se midió (`evidencia/01-antes.md`).
