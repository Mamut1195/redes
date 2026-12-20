# Ticket 08: cierre (VR-05)

Fecha: 19/12/2026. Código: `06fe4793` en `cambio/respaldo-visual` (prueba de feature, guiones de la
demo y las dos mutaciones reapuntadas); `4576bfe9` (tres mutaciones reapuntadas y la prueba del
tapón) y `a5f65032` (clippy::all de vuelta a su línea base: auto-deref en `routing.rs` y dos pruebas)
son los últimos commits de código. Huellas, banco y primer cuadro se midieron con los binarios
release de `06fe4793`; `a5f65032` solo quita dos `*` que el compilador ya ponía, así que esas
medidas valen igual (no se repitieron). Capturas y videos, rehechos con los binarios release de
`a5f65032`. Binarios release de `06fe4793` (`cargo build --release -p redes-cli -p redes-app`) y binarios release
de `main` en `5baf4f05` (el merge-base), compilados en un worktree temporal con su propio `target/`,
copiados aparte; el worktree y su `target/` (1,5 GB) se borraron al terminar. Windows 11, 16 hilos,
RTX 3060 Laptop (Dx12).

## Prueba de feature y demo (PRU)
- `app/versioned_scripts.rs::feature_respaldo_visual_the_unbaked_chain_is_drawn_for_review` reproduce
  `demos/respaldo-visual.guion.json` (21 eventos) sobre `api::demos::cadena()` sin hornear, en la
  escena `validar` con las opciones de `demos/respaldo-visual.app.json` (`--objeto VL-108 --regla
  cambio_direccion --distancia 3 --sin-terreno`):
  - abre en el aviso de VL-108 (CA-10), con la nota «entra de costado… (D150)» y la marca
    `marca-quiebre-<tramo>` del tramo que nombra la nota (CA-13);
  - despliega la lista de hallazgos (la fila elegida va primero) y la pliega; pasa a planta;
  - busca VL-110 (CA-03), AX-002 y AX-001 (CA-08), TB-003 y RJ-002 (CA-18) y comprueba la selección
    tras cada búsqueda; termina en planta con la nota de RJ-002 «el colector CL-307 entra aguas abajo
    de la reja: el agua que trae no cruza las barras»;
  - corre el binario `redes -p <copia> validar --solo cambio_direccion`: `ok`, el aviso de VL-108 con
    sus 3 objetos, medido 90 ± 0,1 °, umbral 0,5 °, la fuente de D150, ninguna válvula «no
    evaluable», y el `.redes` sin cambiar.
- La fila nueva de `WALKTHROUGHS` (`Demo::UnbakedChain`, escena `validar`) la recorre
  `every_versioned_walkthrough_finds_each_key_it_presses`.
- `cargo nextest run -p redes-app -E 'test(/versioned|walkthrough|script|guide/)'`: 10 de 10.
- Videos (fuera del repo, en `~/.fabrica/demos/redes/cambio-respaldo-visual/`):
  - `respaldo-visual.mp4` (`scripts/demo.ps1 respaldo-visual`, grabador `rune`, 2 280 cuadros a
    60 fps), `.commit` `a5f65032…`. Revisado cuadro a cuadro en 1, 5, 11, 15, 20, 24, 29, 33 y 37 s:
    VL-108 con TB-109 en ámbar y el hallazgo; la lista de hallazgos con el aviso de VL-108 primero;
    la planta; VL-110, AX-002, AX-001, TB-003 (con el hallazgo de VL-001) y RJ-002 iso y planta.
  - `respaldo-visual-cli.mp4` (`scripts/demo.ps1 respaldo-visual-cli`, vhs, 47 s), `.commit`
    `a5f65032…`: el resumen de `cambio_direccion` (8 evaluados, 7 incumplen, 135 no evaluables), el
    aviso de VL-108 con su umbral y fuente, el conteo 0 de válvulas «no evaluable» y la nota de dibujo
    de `objeto ver --codigo VL-108`.
  - Al grabar, `demo.ps1` avisó de cambios sin commit: eran solo documentos de este ticket. Con el
    release de `a5f65032` en `target/`, el video de la app sale sin puntero ni teclas (`demo.ps1`: el
    release no trae keys-overlay); el recorrido es el mismo, revisado de nuevo en 5 s y en la CLI a
    46 s.

## Salidas sin cambios (CA-05, CA-19, DAT)
Orden, con cada binario sobre su propia `redes proyecto cadena` (script de trabajo fuera del repo,
`salidas.py`; huella blake2b de 16 bytes):

```
redes proyecto cadena --salida <dir>\cadena.redes --quiet
redes -p <dir>\cadena.redes cantidades [--csv …] [--grupo despiece --csv …]
redes -p … exportar dxf | exportar geojson | exportar gltf --salida <dir>\red.glb
redes -p … perfil --colector CL-303|TB-110 --salida <dir>\perfil-<x>.svg
redes -p … proyecto info | proyecto historial | objeto lista | acta --salida <dir>\acta.csv
redes -p … validar | validar --solo cambio_direccion
redes -p … exportar blender --salida <dir>\escena.blend --blender <cmd.exe> --recetas tools\blender
```

`exportar blender` con un «Blender» que no hornea escribe `<dir>\escena.escena.json` y sale con
`E_HORNEADO_FALLIDO`: así se compara la escena que se le pasaría a Blender. El IFC no se escribe sin
Blender y no se compara. En los sobres se reemplaza la ruta de la carpeta por `<dir>` (`proyecto
info` trae `archivo`) y del acta se quita la línea «Emitida (UTC)» (la hora): lo demás es byte a
byte. Cada binario corrió dos veces y dio las mismas huellas las dos veces.

| Salida | `main` | rama | |
|---|---|---|---|
| `.redes` de `proyecto cadena` | `95bc330e…` | `95bc330e…` | igual |
| cantidades (CSV y sobre) | `08d18c92…` / `6f28c3e3…` | igual | igual |
| despiece (CSV y sobre) | `39945a09…` / `a6f0b4c5…` | igual | igual |
| DXF | `075375e8…` | igual | igual |
| GeoJSON | `a9808756…` | igual | igual |
| perfil CL-303 (SVG y sobre) | `30deff22…` / `0b7d9824…` | igual | igual |
| perfil TB-110 (SVG y sobre) | `7916fa2b…` / `364b39b7…` | igual | igual |
| `proyecto info` | `a37b6d04…` | igual | igual |
| journal (`proyecto historial`) | `82c20778…` | igual | igual |
| revisión (`objeto lista`) | `129655ab…` | igual | igual |
| acta (sin «Emitida») | `181e0a35…` | igual | igual |
| `.redes` tras todas las órdenes | `95bc330e…` | igual | ninguna orden lo escribe |
| `validar` | `85db3e03…` | `f4b22668…` | difiere (ticket 05) |
| `validar --solo cambio_direccion` | `6676033f…` | `51a7a530…` | difiere (ticket 05) |
| `.glb` | `7ef7f36b…` | `26666ac8…` | difiere |
| escena de Blender | `157a8db5…` | `53b56e04…` | difiere |

**Qué cambia en `validar`.** Solo siete hallazgos de `cambio_direccion`: los de VL-001, VL-002,
VL-101, VL-104, VL-105, VL-108 y VL-109 pasan de «no evaluable» («… no es un codo») a aviso, con
umbral 0,5 ° y la fuente «referencia de Redes, no norma: una válvula es una pieza recta (D150)»
(medidos 5,79 °, 4,29 °, 20,39 °, 90,00 °, 90,00 °, 89,98 ° y 89,94 °). Siguen 279 hallazgos; el total
pasa de 26 a 33 que incumplen y de 237 a 230 no evaluables; el resumen de la regla, de 1 evaluado y
142 no evaluables a 8, 7 que incumplen y 135, y su descripción añade «una válvula en un quiebre sin
codo es aviso (D150)». Nada más cambia.

**Qué cambia en el `.glb`.** De 72 nodos, cambian AX-001, AX-002, AX-003, RJ-001, RJ-002 y el nodo
`Redes` (los tubos de respaldo, que van en una malla): las bocas y recortes de CA-06, el codo curvo
de CA-21, el canal de las rejas de CA-15 y CA-16. Ningún nodo aparece ni desaparece.

**Qué cambia en la escena de Blender.** En `objetos` cambian AX-001, AX-002, AX-003, RJ-001, RJ-002,
CL-307, CL-308 y TB-201…TB-205 (la malla; además la `ubicacion` de CL-308, TB-202, TB-203, TB-204 y
TB-205, que empiezan en una pieza recortada); en `revision.ejes`, los ejes de esos siete tubos; en
`camaras`, «obra · RJ-001» y «obra · RJ-002». Las demás secciones (materiales, terreno, luz, render…)
son iguales. **Más de lo que dice CA-19:** AX-002 (la tee, mismos 96 triángulos con otros vértices) y
su tubo TB-203 cambian por las bocas de CA-06 (ticket 03), no por el codo de CA-21 ni por las rejas.
La huella de la escena se sembró en la segunda pasada del 09 sobre una escena que ya traía el
ticket 03, así que ese cambio no lo vio ninguna huella. Queda como duda para la revisión: o CA-19
nombra también las bocas de CA-06 en la escena de Blender (como ya las nombra para el `.glb`), o la
escena no debía recortar en las bocas.

La prueba `core/respaldo_visual.rs::ca05_output_fingerprints_of_the_unbaked_chain` y
`ca19_the_blender_scene_of_the_unbaked_chain_keeps_its_fingerprint` vigilan estas huellas en `check`.

## Cadena horneada (CA-20)
- `cargo nextest run -p redes-core -p redes-cli -E 'binary(vista_de_cerca) | binary(cadena_horneada)'`:
  27 de 27, entre ellas `core/vista_de_cerca.rs::ca16_the_pipes_of_vl110_draw_their_baked_segment_not_the_fallback_tube`
  (la prueba de escena de VR-03), `cli/vista_de_cerca.rs::ca13_the_versioned_chain_rebakes_from_its_cache_without_blender_byte_for_byte`
  (la guardia sin Blender), `ca14_…opens_with_every_piece_or_its_warning` y
  `ca15_the_baked_chain_is_the_same_network_as_the_unbaked_one`. Sin rehornear: ninguna receta cambió.
- Captura `out/respaldo-visual/08-horneada-vl110.png` sobre una copia de `demo/cadena-completa.*`:
  la compuerta horneada con su volante y bridas, el tubo horneado entrando en ellas, «Pieza horneada
  0.32 × 0.32 × 0.48 m» en el inspector.

## Banco de 20 000 tramos (CA-04, REN)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
cargo test --release -p redes-core --test banco banco_20k_tramos_dentro_del_umbral -- --nocapture --test-threads=1   # ×2 más
```

| Medida | Antes (`main`, 01-antes.md) | Después (`06fe4793`) | Umbral |
|---|---:|---:|---|
| Armar la escena GPU de 20k tramos (`malla3d`) | 196,9 ms (una corrida) | 401,8 ms (corridas: 401,8 · 415,8 · 400,4) | < 1 000 ms: cumple |
| Escena GPU | 42,7 MB | 42,7 MB, sin aviso | 512 MB: cumple |
| Bytes por objeto | 2 216,2 | 2 215,4 | < 4 000: cumple |
| Escena GPU de 5k tramos | 11,0 MB | 11,0 MB | — |

El banco de tramos quebrados (D151, nivel cercano de todas las celdas): recta, armado 2 924,4 ms,
GPU 303,8 MB, `near_mesh` de todas las celdas 1 931,5 ms; quebrada, 2 928,2 ms, 349,8 MB y
8 471,6 ms; sin aviso (una corrida). 8 000 accesorios: escena 147,7 ms, rejilla 12,9 ms.

Armar la escena tarda el doble que en el 01 y un tercio más que en el 04 (307,1 ms,
`04-despues.md`); no se separó qué ticket lo sube ni se midió `main` el mismo día, así que la
comparación con el 01 es entre días distintos. Sigue a 2,5 veces del umbral.

## Primer cuadro de `--snap --scene iso` con 20 000 tramos (CA-04)
```
redes-app --banco-terreno generar --puntos 1000 --salida <dir>
redes proyecto nuevo --nombre "Banco 20k" --crs EPSG:32717 --salida <dir>\red-20k.redes
redes -p <dir>\red-20k.redes importar plan --archivo <dir>\red-20k.json
$env:REDES_PROJECT="<dir>\red-20k.redes"; redes-app --snap <dir>\iso.png --scene iso
```
Cinco corridas alternadas de `main` y de la rama (script de trabajo `primer_cuadro.py`); «first
frame» es lo que imprime Rune:

| Corrida | `main` (ms) | rama (ms) |
|---|---:|---:|
| 1 | 2 519,97 | 2 804,26 |
| 2 | 2 431,88 | 2 590,85 |
| 3 | 2 446,06 | 2 692,54 |
| 4 | 2 422,19 | 2 642,74 |
| 5 | 2 468,61 | 2 659,78 |
| **Mediana** | **2 446,06** | **2 659,78 (+8,7 %)** |

Cumple ≤ +20 %. Contra la mediana del 01 (2 404,97 ms, otro día), +10,6 %. La captura de la rama
muestra la red en peine entera (40 299 objetos, 362 994 de malla, 20 099 líneas).

## Capturas de aprobación (UX)
Binarios release de `a5f65032`; cadena sin hornear (`redes proyecto cadena`) en una carpeta temporal
con `REDES_PROJECT`, salvo la horneada. Todas con `--scene validar --sin-terreno`; cada `.commit` es
`a5f65032…`. Se miraron todas (dos veces: con `06fe4793` y otra vez con `a5f65032`, iguales):

| Archivo | Opciones | CA | Qué se ve |
|---|---|---|---|
| `02-vl110-cerca-gpu.png` | `--objeto VL-110 --distancia 2.5` | CA-03 | tubo redondo liso en las bridas de la compuerta |
| `02-vl110-cerca-cpu.png` | ídem `--cpu` | CA-03 | el pintor, con la misma forma |
| `02-vl110-junta-12m-gpu.png`, `09-vl110-junta-12m-gpu.png` | `--distancia 12` | CA-22, CA-23 | las juntas como anillos a lo largo del tubo |
| `03-ax002-iso.png`, `03-ax002-planta.png` | `--objeto AX-002 --distancia 3` (y `--vista planta`) | CA-08 | la tee con los tres tubos en sus bocas |
| `03-ax001-iso.png`, `09-ax001-iso.png` | `--objeto AX-001 --distancia 3` | CA-08, CA-21, CA-23 | el codo curvo con sus dos tubos en las bocas |
| `04-tb003-quiebre.png`, `04-tb003-quiebre-perfil.png` | `--objeto TB-003 --regla cambio_direccion --distancia 3` (y `--vista perfil`) | CA-07, CA-12 | abre en el hallazgo de VL-001 (TB-003/TB-004): TB-003 en ámbar, el giro de 5,79 ° en la válvula |
| `06-vl108-quiebre.png`, `06-vl108-quiebre-planta.png` | `--objeto VL-108 --distancia 3` (y `--vista planta`) | CA-11, CA-13 | TB-109 de costado en ámbar, TB-108 azul, el aviso con 89,98 ° y su fuente |
| `06-vl108.tree.json` | `--seleccion VL-108 --tree` | CA-13 | trae `marca-quiebre-TB-109` (y las de TB-105, TB-106 y TB-110) y `dibujo-nota-0/1` con «entra de costado» |
| `07-reja-iso.png`, `07-reja-planta.png` | `--objeto RJ-002 --distancia 8` (y `--vista planta`) | CA-15, CA-16, CA-18 | el canal con losa, dos muros y la reja con barras; un colector llega por el extremo del canal y el otro por un muro, los dos parados en la cara; nota «canal de 3.00 m» |
| `07-rj001-iso.png`, `07-rj001-planta.png` | `--objeto RJ-001 --distancia 8` (y `--vista planta`) | CA-15 | el canal de la bocatoma con su reja; sin tramos conectados |
| `08-horneada-vl110.png` | horneada, `--objeto VL-110 --distancia 2.5` | CA-20 | la pieza horneada como antes |

Observaciones al mirarlas:
- En `07-rj001-iso.png` la conducción de agua que pasa cerca se dibuja por delante del canal; en
  planta pasa al costado sin tocarlo. Es la perspectiva; no se midió si cruza el canal en alzado.
- `04-tb003-quiebre*` abren en VL-001 porque el hallazgo de `cambio_direccion` que toca a TB-003 es
  el de la válvula (D150).

## Mutaciones
**Las del cambio.** Los 80 nombres que el cambio añadió a `scripts/mutar.ps1` (`git diff
main...HEAD -- scripts/mutar.ps1`, líneas `+ Nombre = …`) más las tres que tocó (`tubo-sin-inclinar`,
`celda-cercana-armada-al-cargar`, `filtro-familias`), una a una con `scripts/mutar.ps1 -Solo <nombre>`
(82 invocaciones, 37,0 min). Primera pasada: 80 detectadas y dos que fallaban:
- `valvula-recorta-en-una-boca` no compilaba: su reemplazo llamaba a `parts::fitting_leg_m` con dos
  argumentos y el ticket 09 le dio cinco. Reemplazo puesto al día; detectada por
  `ca09_valves_cocks_and_hydrants_keep_the_pipe_at_their_centre`.
- `tapon-con-boca` sobrevivía porque era equivalente: un tapón no tiene boca por dos razones
  independientes (`fitting_leg_directions` no le da patas y `fitting_leg_m` no le da largo), y la
  mutación solo quitaba la segunda; la pieza tampoco cambiaba, porque el largo de respaldo es el
  mismo. La prueba `piezas_de_respaldo.rs::a_fitting_drawn_as_the_sin_dato_symbol_keeps_its_pipes_at_its_centre`
  afirma ahora las dos razones por separado (sin tocar sus aserciones de antes); detectada.
- Las dos reapuntadas en `06fe4793` (PRU-02): `tubo-sin-inclinar`, detectada por
  `baked_pipe_segments_are_instanced_on_their_sloped_axis`; `celda-cercana-armada-al-cargar`, por
  `ca04_a_new_scene_holds_no_near_mesh`.
- `filtro-familias` (del catálogo, no de este cambio, salió en la pasada larga): no compilaba en
  la rama, y en `main` su patrón casa con el mismo tramo, así que tampoco compilaría allí (no se
  corrió en `main`). Su patrón buscaba un `continue;` que el filtro ya no tiene (hoy es `return
  false;`) y casaba con un `continue; }` 140 líneas más abajo. Reapuntado al filtro de hoy; detectada
  por `el_render_dibuja_familias_no_hidraulicas`.
Tras los arreglos (commit `4576bfe9`): **82 de 82 detectadas, ninguna sobreviviente**. Ese commit
solo toca `scripts/mutar.ps1` y una prueba de `redes-core/tests/`.

**La pasada completa del catálogo** (1408 mutaciones) se empezó y se detuvo a pedido del
orquestador: a unas 0,7 min por mutación (53 en 36 min) tardaría unas 16 h (estimación, sin medir
entera). Queda para la revisión o la entrega. De las 53 que alcanzó a correr, 52 se detectaron y la
única que falló fue `filtro-familias` (arriba). El proceso se detuvo a mitad de una mutación de
`crates/redes-core/src/terrain/lod.rs`; se restauró desde su `.mutacion.bak` y `git status` lo da
igual a `HEAD`.

## `check -Completo`
`scripts/check.ps1 -Completo` sobre `a5f65032`: **verde en 32,1 min** (2 108 pruebas, 17 omitidas,
banco y lecturas de punta a punta en release). Dos corridas anteriores fallaron:
- sobre `4576bfe9`, en 2,8 min, porque clippy::all subió de 18 a 24 avisos: cinco del cambio
  (`routing.rs` 214 y 369, `piezas_de_respaldo.rs` 538 y 1380) y uno de la guardia de reexportación
  (`facade_reexports_used.rs` 437, retro del 17/12); arreglados en `a5f65032`, vuelve a 18;
- sobre `a5f65032`, en 13,0 min, por falta de memoria: seis pruebas de GPU de la app abortaron con
  «memory allocation of 1572864 bytes failed» con 4,5 GB de memoria comprometible libres (de
  39,5 GB). Se repitió con `NEXTEST_TEST_THREADS=6` (menos pruebas a la vez; no salta ninguna) y pasó.
