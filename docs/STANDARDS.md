# Estándares

Lo que una herramienta comprueba vive en la herramienta: el mapa está en
`docs/fabrica/determinismo.md`. Aquí quedan el comando y las reglas que ninguna herramienta decide.
El revisor de estándares juzga solo contra este archivo.

## Stack
- Rust, edition 2024, resolver 3; workspace `redes-core`, `redes-cli` y `redes-app`. `vendor/rune` está
  fuera del workspace: no se edita, no se formatea y no entra en comandos de cargo.
- App con Rune (vendorizado) y wgpu sobre DX12; Windows 10/11 x64.
- Recetas de Blender 5.1 en Python (`tools/blender/`), horneadas sin ventana.

## Comandos (PowerShell)
- Compuerta: `powershell -NoProfile -File scripts/check.ps1` (rápido: formato, documentos, hallazgos,
  guardias de arquitectura siempre, clippy y tests de los crates tocados respecto de `main`; `-Crates` los
  fuerza) y `scripts/check.ps1 -Completo` (lo que corre el job `calidad` del CI, más la línea base de
  `clippy::all`). Sale ≠ 0 en el primer paso que falla y lo nombra. El hook `.githooks/pre-push` corre el
  rápido; se activa una vez por clon con `git config core.hooksPath .githooks`. Las líneas base viven en
  `tools/fabrica/` (`clippy-all.baseline`, `documentos.baseline`) y solo bajan.
- Formato: `cargo fmt -p redes-core -p redes-cli -p redes-app --check` (nunca `--all`).
- Lint: `cargo clippy -p redes-core -p redes-cli -p redes-app --all-targets -- -D clippy::correctness`
  y `cargo clippy -p redes-core --lib -- -D clippy::correctness` (núcleo sin demos).
- Tests: `cargo test -p <crate tocado>` mientras se trabaja; `cargo test --workspace` al cerrar.
- Arquitectura: las guardias corren con los tests de `redes-core` y `redes-cli/tests/canal.rs`.
- Build: `cargo build --release -p redes-app -p redes-cli`.
- Mutación: `powershell -NoProfile -File scripts/mutar.ps1 -Solo <etiqueta>` por ticket; sin `-Solo` por
  bloque; `-Comprobar` mira los patrones sin compilar. El script lleva BOM UTF-8.
- Demo: `scripts/demo.ps1 <feature>` → `~/.fabrica/demos/redes/<cambio>/` (guiones en `demos/`); vhs para
  la CLI y, para la app, su `--video` con guion o ffmpeg gdigrab sobre la ventana. Captura sin ventana: `cargo run -p redes-app -- --snap out\vista.png --scene iso`.
- Listar tests: `scripts/demo.ps1 -ListarTests` (`cargo test --workspace -- --list`, un id por línea con el paquete).
- Una compilación a la vez en esta máquina; los agentes en paralelo usan un `target/` propio (AGENTS.md, Trampas).

## Reglas de criterio
Solo lo que no se puede escribir como tipo, lint o test. Si una se repite en el registro, `retro`
la sube de nivel y se borra de aquí.

### Arquitectura
- Un `op` nuevo de `base::Comando` exige decisión de Jonnathan (D49) y su fila en `COMMAND_SPECS`.
- Lo que la CLI o la app necesiten del núcleo se reexporta en `api` elemento a elemento, nunca un módulo entero.
- Un tipo que un módulo bajo guarda o lee y vive arriba baja de capa; el comportamiento se queda arriba.
- Un error nuevo es una fila de la tabla de `error.rs`; la CLI elige la pista con `match` sobre el código,
  nunca leyendo el mensaje.

### Seguridad
- Toda entrada (plan, DXF, LAS, catálogo, elemento de biblioteca, lote de comandos) se valida en el borde
  y da `RedesError`, nunca un pánico; los límites de tamaño y profundidad no se quitan (p. ej. ensambles
  ≤ 6 niveles y ≤ 10⁶ instancias).
- Las rutas de una entrega o de una biblioteca no salen de su carpeta.

### Fiabilidad
- El caso imposible se hace irrepresentable con tipos o da un `RedesError` (`E_INTERNO` si no hay otro
  código); nunca `unwrap`, `expect`, `panic!` ni `unreachable!` fuera de las pruebas (clippy lo niega).
- Un candado envenenado se recupera con `PoisonError::into_inner`; un hilo que falla se propaga con
  `resume_unwind`, salvo el guardado de la app, cuyo pánico es `E_INTERNO` con la ventana viva y sus
  cambios intactos (D148, FIA-06).

### Datos y rendimiento
- Un cambio de esquema sube `SCHEMA_VERSION` y regenera los `.redes` de `demo/`; no hay migración de
  proyectos viejos antes de la v1 (D10).
- Las cifras de rendimiento nuevas van a docs/21 con su medición; el banco del CI no empeora.
- Coordenadas UTM en `f64` con `origin`: se resta el origen en `f64` antes de bajar a `f32` (docs/15).

### Ingeniería
- Todo número es `Dato{valor, unidad, fuente}`; si falta, «—» con su motivo. Lo que no cuadra es una
  discrepancia, no se corrige.
- Una medida de receta sin fuente queda `sin_fuente`; el orden de precedencia es diseño → catálogo →
  norma del usuario → receta (docs/24 §2.2).
- Ninguna norma nacional se incrusta en el código (D40).
- Las recetas de Blender no usan operadores `bmesh` que fusionen o reordenen (rompen el determinismo) y
  no tienen valores por defecto.

### Experiencia de uso
- Interfaz, mensajes, órdenes de la CLI y documentos en español; el código nuevo en inglés (D13).
- Los mensajes de error dicen qué hacer (pista), no solo qué falló.
- Si el cambio toca la UI, va con captura `--snap` según la plantilla de capturas de docs/18; lo que la
  captura muestre mal se apunta como ticket.
