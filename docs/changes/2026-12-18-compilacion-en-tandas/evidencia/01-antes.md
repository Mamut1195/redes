# Evidencia del ticket 01: medir el antes (CA-01)

Medido el 18/12 con `scripts/medir-compilacion.ps1 -Etiqueta antes` (pwsh 7.7, rustc 1.95.0, HEAD
0533b3a5, que solo difiere de a616b927 en documentos), en la máquina de Jonnathan: Windows 11, 31 GB de
RAM, 16 hilos. Sin enlazador propio (MSVC `link.exe`), `debug` completo en `dev`, sin nextest.
Registros, CSV de memoria e informe `--timings` en `out/compilacion/antes/` (no versionado).

## Método
1. Comprueba que no haya otro `cargo` ni `rustc` vivo.
2. `CARGO_TARGET_DIR` = `target/` del repo, `CARGO_INCREMENTAL=1`, `CARGO_BUILD_JOBS=2`.
3. Calentamiento: un `check` rápido sin medir.
4. Tibio: cambia la fecha (no el contenido) de `crates/redes-core/src/lib.rs`, que obliga a recompilar
   `redes-core` y todo lo que depende de él (los tres crates y los 99 binarios de prueba), y mide
   `powershell -NoProfile -File scripts/check.ps1` rápido. En esta rama `check` toca los tres crates.
5. Vuelve a cambiar la fecha y mide `cargo test --workspace --no-run --timings --message-format=json`:
   cuenta los binarios de prueba y guarda el HTML de `--timings`.
6. Lista de pruebas: corre cada binario con `--list --format terse` (y `--ignored` para marcar las
   ignoradas) y `cargo test --workspace --doc -- --list`; nombre de binario con el formato de nextest.
7. Memoria: cada segundo suma el *working set* de `rustc`, `clippy-driver`, `cargo`, `rustdoc` y los
   enlazadores (`link`, `rust-lld`, `lld-link`), cuenta los enlazadores vivos y lee la memoria libre.
   Es una aproximación: no cuenta los procesos de prueba, sí la memoria libre del sistema.

En frío (target limpio) no se midió: con el `target/` compartido no se puede borrar y uno aparte
recompila Rune y wgpu entero; queda fuera de este ticket.

## Cifras
| Medida | Antes |
|---|---|
| `check` rápido tibio (total) | 18,2 min = 1094 s (`evidencia/01-antes.md`, este archivo) |
| — formato / documentos / hallazgos | 3 s / 33 s / 0 s |
| — clippy de los tres crates | 85 s |
| — binario `redes` | 13 s |
| — pruebas de los tres crates (`cargo test`) | 959 s |
| — de ellas, compilar las pruebas («Finished `test`») | 188 s |
| — de ellas, correr los 100 binarios uno tras otro (suma de «finished in») | 733 s |
| `cargo test --workspace --no-run` tibio | 281 s |
| — con algún enlazador vivo | ~209 s de 281 s (hasta 6 enlazadores a la vez) |
| memoria pico de compilación (`check` tibio) | 5875 MB; libre del sistema mínima 8043 MB |
| memoria pico de compilación (`--no-run` tibio) | 5696 MB; libre del sistema mínima 8368 MB |
| binarios de prueba | 99: 96 de integración (52 de `redes-cli`, 44 de `redes-core`), 2 de unitarias de binario y 1 de la librería |
| pruebas | 2098: 2097 en los 99 binarios (17 ignoradas) y 1 doc-test (`evidencia/pruebas-antes.txt`) |

Todas las cifras de la tabla salen de `evidencia/01-antes.md` (este archivo), medidas como dice el
método, y de los registros de `out/compilacion/antes/`.

## Dónde se va el tiempo (de `evidencia/01-antes.md`)
- Compilar frente a enlazar: `--timings` no separa el enlace, pero en el `--no-run` tibio hubo algún
  enlazador vivo ~209 s de 281 s (`evidencia/01-antes.md`); `redes-core` mismo recompila en 8 s y
  todo lo demás son los 96 binarios de integración (suma de su duración 388 s: 155 s los de
  `redes-cli`, 233 s los de `redes-core`), que en su mayoría es enlazar cada binario con toda la librería
  (`evidencia/01-antes.md`).
- Correr las pruebas pesa más que compilarlas: 733 s de los 959 s del paso de pruebas
  (`evidencia/01-antes.md`), porque `cargo test` corre los binarios uno tras otro.
- Un solo binario se lleva casi la mitad: `redes-core/tests/banco.rs` tardó 343 s con 4 pruebas en
  `dev` (`evidencia/01-antes.md`); siguen `respaldo_visual` con 52 s, `hornear_planta` con 32 s, las
  unitarias de `redes-app` con 30 s y `terreno_archivo` con 29 s (`evidencia/01-antes.md`).
- El calentamiento (sin cambiar nada) tardó 17,2 min (`evidencia/01-antes.md`): casi todo es correr las
  pruebas, no compilar.
