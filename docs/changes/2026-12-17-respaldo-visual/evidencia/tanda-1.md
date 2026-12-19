# Tanda 1: integración de los tickets 05, 06 y 07

Primera tanda de «Compilación en tandas». Los tickets 05 y 06 (rama `lote1/05-06`) y el 07 (rama
`lote1/07`) se escribieron sin compilar. El integrador los fusionó en `lote/1`, que nace de
`c5650ba6`, y compiló y probó la tanda una sola vez, en este worktree y con el `target/` del repo
principal (`CARGO_INCREMENTAL=1`, `CARGO_BUILD_JOBS=2`, nextest).

## Fusión y conflictos
- `lote1/05-06` entró sin conflictos.
- `lote1/07` tuvo un conflicto en `scripts/mutar.ps1`: las dos ramas añadían mutaciones al final de
  la lista. Se resolvió quitando los marcadores y dejando primero las 13 mutaciones del 05/06 y
  después las 5 del 07, cada grupo en el orden de su rama. Se conservó el BOM UTF-8 (`EF BB BF`) y el
  fin de línea LF.
- `piece_inputs.rs`, `view.rs` y `respaldo_visual.rs` se fusionaron solos y compilaron sin tocarlos.

## Errores de compilación por ticket
| Ticket | Errores de `rustc` | Avisos nuevos | Formato |
|---|---|---|---|
| 05 | 0 | 0 | limpio |
| 06 | 0 | 0 | limpio |
| 07 | 0 | 0 | 4 archivos fuera de `rustfmt`: `parts_cadena.rs`, `piece_inputs.rs` y las dos `reja_en_su_canal.rs` (solo cortes de línea), arreglados con `cargo fmt -p` de las tres crates |

Ninguno de los riesgos anotados en `05-tanda.md`, `06-tanda.md` y `07-tanda.md` se materializó:
- lifetimes de `StraightPieceKink`;
- `impl Iterator` de `runs_of`;
- `include_str!` de la receta;
- cierres con `&&Link`;
- elemento sin dibujo en el árbol de Rune: la prueba de PARIDAD lo encuentra.

## Pruebas que fallaron y qué se arregló
Primera pasada: 3 pruebas en rojo de 2100, todas en `crates/redes-core/tests/respaldo_visual.rs`.
- `ca05_output_fingerprints_of_the_unbaked_chain` (huella del `.glb`) y
  `ca19_the_blender_scene_of_the_unbaked_chain_keeps_its_fingerprint`: las huellas que el 07 anuncia.
  Se resembraron (abajo).
- `ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it` (ticket 06): **la prueba estaba mal
  escrita**, el código está bien. TB-109 va de VL-108 a VL-109. Entra de costado en VL-108, que lo
  marca en su primer tramo, y va alineado con VL-109. La prueba exigía que el «otro» tubo de VL-109
  no tuviera ninguna marca, y la marca que veía era la de VL-108.
  - Arreglo: cada válvula se juzga por el tramo de sus tubos que la toca. Su tubo de costado debe
    estar marcado en el extremo de la válvula y el otro no.
  - No pide menos: la misma prueba sigue exigiendo que las marcas de la escena sean exactamente las
    de los avisos, y las mutaciones `marca-en-el-tubo-alineado` y `marca-en-el-otro-extremo` la
    siguen poniendo en rojo.

No se tocó ninguna prueba ajena a la tanda.

## Huellas resembradas
- `respaldo_visual__huellas_salidas.snap`: solo cambia la línea `validar` (ticket 05, CA-10). Las
  demás (cantidades, despiece, dxf, geojson, perfiles, info, journal) no se movieron.
  - Para comprobarlo se comparó `redes validar` sobre la cadena sin hornear con el binario release
    anterior del 18/12, cuyo commit está sin verificar, y con el de la tanda.
  - Solo cambian los hallazgos `cambio_direccion` en válvulas, la fila de esa regla en el `resumen` y
    los totales: 7 `no_evaluable` pasan a `aviso` (incumplen 26 → 33, no evaluables 237 → 230).
- `GLB_DEBUG` y `GLB_RELEASE` (ticket 07, CA-15 y CA-16): la reja se dibuja en su canal y CL-307 y
  CL-308 se cortan en sus caras. El 06 no las mueve, porque la exportación no lleva marcas.
- `BLENDER_SCENE` (ticket 07): la escena dibuja la reja y los recortes con la misma función que la
  vista. No se comparó la escena por objeto, así que «solo RJ-002, CL-307 y CL-308» queda sin
  verificar.
- Ninguna otra huella se movió. Ninguna receta de Blender cambió.

## Mutaciones
Las 19 se corrieron una a una con `scripts/mutar.ps1 -Solo`: las 13 del 05/06, las 5 del 07 y la
reapuntada `unidad-de-cadena-sin-partes`. Todas salieron **detectadas**, ninguna sobrevivió ni dejó de
compilar. La tabla da la prueba que detectó cada una.

| Mutación | Detectada por |
|---|---|
| `valvula-en-quiebre-vuelve-a-no-evaluable` | `ca10_validar_gives_a_notice_on_vl108_and_vl109_not_an_unevaluable_turn` |
| `valvula-en-quiebre-vuelve-a-no-evaluable-cli` | `ca10_validar_gives_the_valve_notice_on_the_unbaked_and_the_versioned_chain` |
| `aviso-de-valvula-aunque-el-catalogo-juzgue` | `ca11_a_turn_the_catalogue_judges_or_away_from_a_valve_keeps_todays_finding` |
| `tramo-de-costado-es-el-alineado` | `ca10_the_chain_kinks_at_vl108_and_vl109_with_one_pipe_from_the_side` |
| `fuente-de-la-valvula-del-catalogo` | `ca10_a_valve_turn_the_catalogue_cannot_judge_is_a_notice_with_its_own_source` |
| `fuente-de-la-valvula-pisada` | `ca10_a_valve_turn_the_catalogue_cannot_judge_is_a_notice_with_its_own_source` |
| `nota-de-costado-ausente` | `ca13_the_drawing_notes_of_vl108_name_the_pipe_from_the_side` |
| `marca-en-el-tubo-alineado` | `ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it` |
| `marca-en-el-otro-extremo` | `ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it` |
| `marca-fuera-de-la-gpu` | `ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it` |
| `marca-gana-a-la-seleccion` | `ca12_the_painter_tints_…_a_layer_off_has_no_mark` |
| `marca-con-la-capa-apagada` | `ca12_the_painter_tints_…_a_layer_off_has_no_mark` |
| `marca-sin-clave-en-el-arbol` | `ca14_the_side_pipe_mark_has_its_row_and_the_note_is_objeto_ver` |
| `reja-recorte-de-pozo` | `ca16_the_collectors_of_the_fallback_screen_end_at_its_channel…` |
| `reja-barras-paralelas-al-eje` | `ca15_the_fallback_screen_stands_across_its_channel_leaning_downstream` |
| `reja-inclinacion-al-reves` | `ca15_the_fallback_screen_stands_across_its_channel_leaning_downstream` |
| `reja-canal-sin-girar` | `ca15_the_channel_of_the_fallback_screen_runs_along_its_outlet` |
| `reja-nota-sin-proporcion` | `ca17_…` (`reja_en_su_canal`) |
| `unidad-de-cadena-sin-partes` | `the_chain_units_are_built_by_their_own_parts` |

`mutar.ps1 -Comprobar` encuentra dos patrones que no aplican. Los dos ya fallaban en `c5650ba6` y
son ajenos a la tanda: `tubo-sin-inclinar` aparece 2 veces en `scene3d.rs` y
`celda-cercana-armada-al-cargar` ya no está en `scene3d.rs`. Quedan para el orquestador.

## Capturas
Con los binarios release de `19ae63f`, sobre la cadena sin hornear (`redes proyecto cadena`). Están en
`out/respaldo-visual/` del worktree `lote1`, cada una con su `.commit`:
- `06-vl108-quiebre.png` y `06-vl108-quiebre-planta.png` (`--scene validar --objeto VL-108
  --sin-terreno --distancia 3`, iso y `--vista planta`).
  - TB-109, el tubo de costado, va en ámbar; TB-108, alineado con el cuerpo, en azul.
  - En planta el cuerpo de la válvula sigue a TB-108 y TB-109 llega de lado.
  - El inspector muestra el aviso con la fuente «referencia de Redes, no norma … (D150)».
- `06-vl108.tree.json` (`--seleccion VL-108 --tree`): trae las claves `marca-quiebre-TB-105`,
  `-TB-106`, `-TB-109` y `-TB-110`, y la nota «dibujo: el tramo TB-109 entra de costado: la válvula es
  recta y el diseño no trae codo (D150)».
- `07-reja-iso.png` y `07-reja-planta.png` (`--objeto RJ-002 --sin-terreno --distancia 8`).
  - Se ve el canal con losa y dos muros, y la reja con su marco y las barras atravesadas e
    inclinadas.
  - Un colector llega por el eje al extremo del canal y el otro a la cara exterior del muro sur.
  - La nota del inspector dice «canal de 3.00 m de largo: forma de la receta, sin fuente».

Las aprueba Jonnathan: CA-13 y CA-18.

## Tiempos
Todos son del reloj de pared de los comandos de esta tanda; la fuente es esta evidencia
(`evidencia/tanda-1.md`).
- Compilar las pruebas de `redes-core` en depuración: 236 s (evidencia/tanda-1.md).
- Pruebas de `redes-core` con nextest: 471 s (evidencia/tanda-1.md).
- `redes-cli` y `redes-app`, compilar y probar: 1095 s (evidencia/tanda-1.md). La mayor parte fue
  recompilar Rune, que en el worktree vive en otra ruta de `vendor/`.
- Dos repasos de `respaldo_visual`: 108 s (evidencia/tanda-1.md).
- Compilar `redes-cli` y `redes-app` en release: 846 s (evidencia/tanda-1.md).
- `respaldo_visual` y `reja_en_su_canal` en release, compilar y probar: 403 s (evidencia/tanda-1.md).
- Compilar y probar la tanda suma unos 3159 s, unos 53 min (evidencia/tanda-1.md).
- Las 19 mutaciones: 1336 s (evidencia/tanda-1.md). `marca-sin-clave-en-el-arbol` tomó 759 s porque
  recompila la app.
- `check` rápido: 905 s (evidencia/tanda-1.md).

## Check
`scripts/check.ps1` (rápido) en **verde** sobre `34037f9`: formato, lints de documentos y hallazgos, clippy, guardias de arquitectura y 2099 pruebas con nextest más las doc-tests (evidencia/tanda-1.md). El aviso «field `depth` is never read» de `redes-app/src/gpu3d.rs` es anterior y ajeno a la tanda.

## Dudas para Jonnathan
1. **Siete válvulas con aviso, no dos.**
   - Con D150 todas las válvulas en un quiebre sin dato de catálogo son aviso. En la cadena son 7:
     VL-001 (5,8°), VL-002 (4,3°), VL-101 (20,4°), VL-104, VL-105, VL-108 y VL-109 (unos 90°).
   - CA-10 nombra solo VL-108 y VL-109, aunque su «ningún `no_evaluable` con una válvula» ya implica
     las 7. Las 7 llevan su marca ámbar.
   - ¿Se acepta, o los giros pequeños (4° a 6°) deberían quedar fuera?
2. **El árbol solo nombra 4 marcas** de las 7 con VL-108 enfocada. Probablemente sean solo las que
   están en pantalla; sin verificar.
3. **Reja en planta.** El colector que entra de costado (CL-307) toca el muro sur un poco del lado de
   la salida respecto de las barras, así que el agua no cruzaría la reja. Sigue la decisión del 07:
   cada colector termina en la cara que cruza, donde la pieza horneada tiene su ancla. Conviene que
   Jonnathan lo mire en la captura de planta.
