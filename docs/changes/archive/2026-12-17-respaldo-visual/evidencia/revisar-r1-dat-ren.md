# Revisión r1 · mediciones DAT y REN (VR-05)

Fecha: 19/12/2026. Revisor de contexto limpio (focos DAT y REN). Código medido: `cambio/respaldo-visual`
en `436c6c92` (los commits que entraron mientras se medía, `29ed2ccd` y `38475307`, solo tocan
documentos: `git diff --stat 436c6c92..HEAD -- crates scripts Cargo.toml .cargo` sale vacío).
`main` en `5baf4f05` (el merge-base), en un worktree temporal con su propio `target/`, ya borrado
(3,41 GB en total, 3,29 GB de ellos de `target/`). Windows 11, release, una compilación a la vez
(`CARGO_BUILD_JOBS=2`, `CARGO_INCREMENTAL=1`). Binarios:

```
cargo build --release -p redes-cli -p redes-app                          # rama, CARGO_TARGET_DIR=<raíz>\target
cargo build --release -p redes-cli -p redes-app                          # main, en su worktree
cargo test --release -p redes-core --test respaldo_visual --test banco --no-run   # rama
cargo test --release -p redes-core --test banco --no-run                 # main y cada commit de la bisección
```

Rutas abreviadas: `<tmp>` es una carpeta temporal fuera del repo.

## DAT · contrato y esquema

`git diff --stat main...HEAD` no toca `storage.rs`, `envelope.rs`, `error.rs`, `base/` (donde viven
`COMMAND_SPECS` y los `Comando`), el modelo, el journal ni `crates/redes-cli/src`. Del contrato solo
cambian `api.rs` (tres reexportaciones nuevas de vista: `SidePipeMarks`, `side_pipe_marks`,
`NearMesh`) y la fila de PARIDAD de la marca ámbar; ningún código `E_*` nuevo
(`git diff main...HEAD -- crates/*/src | Select-String '^\+.*E_[A-Z_]+'` sale vacío).

Salidas de la CLI, cada binario sobre su propia `redes proyecto cadena` (script de trabajo fuera del
repo; huella blake2b de 16 bytes; en el `stdout` se quita `duration_ms` y la ruta de la carpeta):

```
redes proyecto cadena --salida <tmp>\cadena.redes --quiet
redes esquema
redes -p <tmp>\cadena.redes cantidades --csv … | cantidades --grupo despiece --csv …
redes -p … exportar dxf | exportar geojson | exportar gltf --salida <tmp>\red.glb
redes -p … perfil --colector CL-303|TB-110 --salida …
redes -p … proyecto info | proyecto historial | objeto lista | acta --salida <tmp>\acta.csv
redes -p … validar | validar --solo cambio_direccion
redes -p … objeto ver --codigo NO-EXISTE            # sobre de error
redes -p … exportar blender --salida <tmp>\escena.blend --blender cmd.exe --recetas tools\blender
```

| Salida | `main` | rama | |
|---|---|---|---|
| `.redes` de `proyecto cadena` | `95bc330e…` | `95bc330e…` | igual |
| `.redes` tras todas las órdenes | `95bc330e…` | `95bc330e…` | ninguna orden lo escribe |
| `redes esquema` (sobre `redes.envelope/1`) | `c6c74920…` | igual | igual |
| sobre de error de `objeto ver` (código `E_STATE_NOT_F…`) | `c95ed565…` | igual | igual |
| cantidades (CSV) | `08d18c92…` | igual | igual |
| despiece (CSV) | `39945a09…` | igual | igual |
| DXF | `075375e8…` | igual | igual |
| GeoJSON | `a9808756…` | igual | igual |
| perfil CL-303 / TB-110 (SVG) | `30deff22…` / `7916fa2b…` | igual | igual |
| `proyecto info`, `proyecto historial`, `objeto lista` (sobres) | `72e1f50b…`, `f4b1c9ba…`, `b3d19281…` | igual | igual |
| acta (sin «Emitida») | `181e0a35…` | igual | igual (el sobre solo difiere en `emitida_utc`) |
| `validar`, `validar --solo cambio_direccion` | `17e83d90…`, `8e9d2236…` | `38c43fc7…`, `bd5eb09b…` | difiere (ticket 05, CA-10) |
| `.glb` | `7ef7f36b…` (3 093 016 B) | `26666ac8…` (3 070 092 B) | difiere |
| escena de Blender (`escena.escena.json`) | `157a8db5…` | `53b56e04…` | difiere |

Las huellas de archivo coinciden con las de `evidencia/08-cierre.md`.

**`.glb` por objeto** (script de trabajo que compara cada nodo, y dentro del nodo `Redes` cada
triángulo de las primitivas `agua.tuberia` y `saneamiento.tuberia`, asignado al eje en planta más
cercano de `revision.ejes`, a menos de 0,14 m): 72 nodos en las dos ramas, ninguno aparece ni
desaparece; cambian AX-001, AX-002, AX-003, RJ-001, RJ-002 y, dentro de `Redes`, solo TB-201,
TB-202, TB-203, TB-204, TB-205 (84 triángulos cambiados) y CL-307, CL-308 (24). El terreno y las
demás claves del glTF, iguales. **Nada más.**

**Escena de Blender por objeto**: de 120 `objetos` cambian AX-001, AX-002, AX-003, CL-307, CL-308,
RJ-001, RJ-002 y TB-201…TB-205 (`dibujo`; además `ubicacion` en CL-308, TB-202, TB-203, TB-204 y
TB-205); en `revision.ejes` (49), CL-307, CL-308 y TB-201…TB-205; en `camaras` (28), «obra · RJ-001»
y «obra · RJ-002» (`posicion`, `radio_eje_m`). `piezas`, `materiales`, `terreno`, `luz`, `render`,
`vista` y las demás secciones, iguales. **Nada más** de lo que ya dice `08-cierre.md`.

**Pruebas de huella**, en release:

```
target\release\deps\respaldo_visual-<hash>.exe ca05_ ca19_ --test-threads=1
```
`ca05_output_fingerprints_of_the_unbaked_chain` y
`ca19_the_blender_scene_of_the_unbaked_chain_keeps_its_fingerprint`: 2 de 2 en verde.

**Guardar y abrir.** Ambos binarios escriben el mismo `.redes` de la red de 20k (`proyecto nuevo` +
`importar plan`: SHA-256 `D49DFFD8CE279FCD…` en los dos). Abrir en la app no escribe: el `.redes` de
20k da la misma huella tras las diez corridas de `--snap --scene iso`, y el de la cadena tras
`redes-app --snap <tmp>\vl108.png --scene validar --objeto VL-108 --regla cambio_direccion
--distancia 3 --sin-terreno`, sin archivos nuevos en su carpeta. En el diff (`git diff main...HEAD --
crates/*/src | Select-String '^\+.*api::guardar'`), lo único nuevo que guarda un proyecto son dos
pruebas de la app (`paridad/tests.rs` y `versioned_scripts.rs`), sobre una copia en una carpeta
temporal; ningún `Comando` nuevo.

## REN · banco de 20 000 tramos

Cinco corridas alternadas `main`/rama de la misma prueba, con cada binario copiado aparte:

```
banco.exe banco_20k_tramos_dentro_del_umbral --exact --nocapture --test-threads=1
```

| Medida | `main` | Rama | Umbral |
|---|---:|---:|---|
| Armar la escena (`malla3d`), corridas | 220,7 · 200,0 · 203,8 · 199,8 · 200,1 | 410,9 · 413,3 · 405,2 · 404,6 · 401,1 | |
| Armar la escena, mediana | **200,1 ms** | **405,2 ms (×2,02)** | < 1 000 ms: cumple |
| Bytes por objeto | 2 216,2 | 2 215,4 | < 4 000: cumple |
| Escena GPU de 20k / 5k | 42,7 MB / 11,0 MB | 42,7 MB / 11,0 MB, sin aviso | 512 MB: cumple |

Banco completo de la rama, una corrida (`banco.exe --nocapture --test-threads=1`): 4 pasan, 0
fallan, 5 ignoradas. Red de 20k × 11 tramos: recta 3 247,2 ms de armado y 303,8 MB; quebrada
3 113,7 ms y 349,8 MB, sin aviso; `near_mesh` de todas las celdas 2 048,1 / 9 134,8 ms. 8 000
accesorios: escena 153,3 ms, rejilla 16,6 ms.

## REN · primer cuadro de `--snap --scene iso` con 20 000 tramos

```
redes-app --banco-terreno generar --puntos 1000 --salida <tmp>          # binario de la rama
redes proyecto nuevo --nombre "Banco 20k" --crs EPSG:32717 --salida <tmp>\red-20k-<r>.redes --quiet
redes -p <tmp>\red-20k-<r>.redes importar plan --archivo <tmp>\red-20k.json --quiet
$env:REDES_PROJECT="<tmp>\red-20k-<r>.redes"; redes-app --snap <tmp>\iso-<r>.png --scene iso   # ×5, alternando
```

«first frame» de Rune (22 730 instancias en las dos):

| Corrida | `main` (ms) | Rama (ms) |
|---|---:|---:|
| 1 | 2 447,36 | 2 585,32 |
| 2 | 2 387,70 | 2 541,61 |
| 3 | 2 341,69 | 2 723,65 |
| 4 | 2 378,87 | 2 660,31 |
| 5 | 2 434,41 | 2 717,47 |
| **Mediana** | **2 387,70** | **2 660,31 (+11,4 %)** |

Cumple ≤ +20 %. El 08 midió +8,7 % (`08-cierre.md`).

## REN · qué ticket sube «armar la escena»

Banco de cada commit compilado en el worktree de `main` (`git checkout --detach <commit>` y
`cargo test --release -p redes-core --test banco --no-run`), y cinco rondas alternando los seis
binarios con la misma orden de arriba. Esta serie corrió con la máquina más lenta que la de la tabla
anterior (`main` 215–292 ms), así que vale la razón frente a `main` de la misma serie, no la cifra:

| Commit | Qué trae | Corridas (ms) | Mediana | × `main` |
|---|---|---|---:|---:|
| `5baf4f05` | `main` | 215,5 · 242,4 · 251,9 · 270,1 · 292,0 | 251,9 | 1,00 |
| `e8b66b01` | fin del ticket 01 (nivel cercano por celda) | 304,1 · 341,9 · 347,5 · 347,8 · 411,0 | 347,5 | 1,38 |
| `5ac599f2` | fin del 04 (bocas del 03, rótulas del 04) | 341,9 · 401,9 · 430,6 · 443,5 · 459,2 | 430,6 | 1,71 |
| `523d263a` | fin del 09 (codo curvo y junta en anillo) | 494,9 · 518,2 · 521,3 · 535,6 · 548,6 | 521,3 | 2,07 |
| `96f648fa` | tanda 1 (05, 06, 07) | 510,9 · 524,0 · 526,0 · 526,2 · 532,6 | 526,0 | 2,09 |
| `436c6c92` | rama | 471,5 · 502,9 · 508,3 · 512,7 · 537,1 | 508,3 | 2,02 |

Segunda serie para partir el tramo del 02 al 04 (cinco rondas, mismos binarios más `e6370e4f`, fin
del 03):

| Commit | Corridas (ms) | Mediana | × `main` |
|---|---|---:|---:|
| `main` | 226,9 · 241,1 · 249,2 · 267,7 · 268,8 | 249,2 | 1,00 |
| `e8b66b01` | 294,5 · 312,2 · 355,4 · 356,9 · 366,7 | 355,4 | 1,43 |
| `e6370e4f` | 348,7 · 354,8 · 377,0 · 388,0 · 393,2 | 377,0 | 1,51 |
| `5ac599f2` | 316,3 · 336,5 · 338,1 · 413,8 · 450,4 | 338,1 | 1,36 |
| rama | 451,0 · 454,0 · 474,7 · 490,3 · 647,6 | 474,7 | 1,90 |

Lectura: dos escalones se repiten en las dos series, el ticket 01 (×1,38–1,43) y el ticket 09
(+~90 ms sobre `5ac599f2` en la primera serie); entre el 01 y el 04 la diferencia queda dentro del
ruido de la máquina (×1,36–1,71); la tanda 1 y el cierre no suben nada. Los dos escalones son
`Builder::count_near_cells` (`crates/redes-core/src/scene3d.rs:1215`): al armar la escena dibuja la
malla cercana de cada tramo (`run.pipe_mesh(NEAR_PIPE_LOD)`, línea 1235) solo para contar sus
triángulos por celda y luego la suelta; el 09 sube cada junta de 10 a 48 triángulos dentro de esa
malla. La memoria de GPU no cambia porque esa malla no se sube al cargar. La spec (Calidad, REN)
fija el tope de 1 000 ms y no prevé el ×2; DAT habla de volumen de GPU, que no crece.
