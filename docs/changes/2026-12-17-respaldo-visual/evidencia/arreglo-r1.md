# Arreglo de la ronda 1 de revisar (VR-05)

Fecha: 19/12/2026. Rama `cambio/respaldo-visual` desde `6880e122`. Commits del arreglo:
`a20b9ba4` (código, pruebas y mutaciones) y `902ccae2` (CA-19, comentarios de las huellas y docs/21).
Variables: `CARGO_TARGET_DIR=<raíz>\target`, `CARGO_INCREMENTAL=1`, `CARGO_BUILD_JOBS=2`; nextest.

## Rojo visto antes del código

```
cargo nextest run -p redes-core --test piezas_de_respaldo --test trazado --no-fail-fast
```
Con las pruebas nuevas y el código de `6880e122`: 60 corridas, 57 pasan, 3 fallan:
- `a_bend_says_the_radius_it_is_drawn_with_when_it_is_not_its_own` — `assertion left == right failed: C1`
  (B1 y B2: la nota decía «sin radio de curvatura declarado» sin el rótulo y «radio exterior dibujado
  del codo (0.07 m)»).
- `ca10_a_slope_break_with_a_vertex_repeated_at_the_valve_has_no_pipe_from_the_side` — falla en
  `kinks[0].side_links.is_empty()` (obs. 1: el tramo alineado con el vértice repetido salía de costado).
- `a_valve_turn_measured_with_a_nan_height_stays_not_evaluable` — falla en
  `straight_piece_kinks(&p).is_empty()` (obs. 2, FIA-08 de r0: el giro NaN daba el aviso de D150).

Pasaron en verde desde el principio, como pruebas de cobertura que no tenía nada: la válvula con 1 y
3 tramos y el vértice repetido con la válvula en el extremo `from` (obs. 2), y el ámbar atado al color
`pending` de la app (obs. 5). Su rojo es el de las mutaciones de abajo, que las tumban.

B3 cambia la firma (`screen_channel_length_m() -> Option<f64>`, `ScreenChannel::length_m:
Option<f64>`): su prueba no compilaba contra el código de antes. El rojo de comportamiento es el de
las mutaciones `reja-largo-por-omision` (vuelve el largo por omisión 0 m) y `reja-canal-de-cero`
(losa y muros de 0 m), las dos detectadas.

## Bloqueantes

**B1** (`piece_inputs.rs`, `push_bend_radius_note`): la nota dice «el declarado (0.03 m) es menor que
el cuerpo dibujado del codo», sin cifra del cuerpo; el declarado sigue con la suya.
```
git grep -n "radio exterior dibujado del codo (" crates     # vacío
```
Prueba: `piezas_de_respaldo.rs`, `a_bend_says_the_radius_it_is_drawn_with_when_it_is_not_its_own` (C7).

**B2**: sin `radio_curvatura`, la nota es «radio de curvatura de dibujo 0.11 m (1 DN): sin
especificación de fabricante, sin radio de curvatura declarado», con
`catalogue::NO_MANUFACTURER_SPEC`. Prueba: la misma (C1).

**B3** (`piece_inputs.rs`): `SCREEN_CHANNEL_LENGTH_M` es `Option<f64>`, sin `unwrap_or(0.0)`.
`screen_channel_with(n, length_m)` recibe el largo que da una receta, así que la prueba lo lee con
`recipe_unsourced_shape_m` de otro texto de receta. Sin largo: la reja se dibuja como antes de VR-07
(marco y barras, sin losa ni muros, `parts_cadena::reja_de`); sus colectores se cortan en el borde
de la pieza, como antes de VR-07 (`pipe_layout::fallback_wall_offset`, `ScreenChannel::mouth_m` da
`None`); ninguna nota da un largo, no hay nota de colector aguas abajo (no hay canal que cruzar) y la
nota del canal es «canal de — de largo: la receta de la reja no lo da; la reja se dibuja sin canal,
como antes». Pruebas: `reja_en_su_canal.rs`,
`a_recipe_without_the_channel_length_draws_no_channel_and_says_why`, y `parts_cadena.rs`,
`a_screen_without_the_channel_length_draws_its_frame_and_bars_without_a_channel`. Con la receta
compilada nada cambia: las huellas no se movieron (ver «Huellas»).

**B4** (documento, sin código): CA-19 de `spec.md` y el comentario de `BLENDER_SCENE` en
`respaldo_visual.rs` dicen lo medido en `evidencia/revisar-r1-dat-ren.md`: en Blender cambian
AX-001 a AX-003, TB-201 a TB-205, RJ-001, RJ-002, CL-307 y CL-308, los ejes de revisión de esos tubos
y las cámaras «obra · RJ-001» y «obra · RJ-002»; el `.glb` cambia en esos accesorios, en el canal de
CA-15 de RJ-001 y RJ-002 y en los recortes de sus tubos, sin rótulas ni anillos. También el
comentario de `GLB_DEBUG`/`GLB_RELEASE`, que no nombraba RJ-001. Cierre por juicio.

## Observaciones de la ronda 2

1. `routing::side_links` lee cada tramo por `leg_at`, la pata con la que se mide el giro
   (`distinct_points`, 1e-6 m): un vértice repetido en la válvula ya no deja el tramo sin dirección.
   `leg_direction` no se tocó: es la que deja sin recortar un tubo cuyo primer tramo sube en vertical
   (FIA de la spec). Prueba: `trazado.rs`,
   `ca10_a_slope_break_with_a_vertex_repeated_at_the_valve_has_no_pipe_from_the_side` (el repetido en
   el tramo que llega y en el que sale).
2. Pruebas `a_valve_with_one_or_three_pipes_is_not_judged`,
   `ca12_with_a_vertex_repeated_at_the_start_of_a_side_pipe_the_amber_goes_on_the_stretch_that_is_seen`
   y `a_valve_turn_measured_with_a_nan_height_stays_not_evaluable`; `straight_piece_kink` exige
   `turn.angle_deg.is_finite()`.
3. docs/21 §4.45, «Qué ticket lo sube», con las cifras de `evidencia/revisar-r1-dat-ren.md`: 200,1 ms
   en `main` y 405,2 ms en la rama (×2,02); ×1,38 al cerrar el 01 y ×2,07 al cerrar el 09.
4. Árbol de la app con la nota de CL-307 entera:
   ```
   redes proyecto cadena --salida <tmp>\cadena.redes --quiet
   $env:REDES_PROJECT = "<tmp>\cadena.redes"
   redes-app --seleccion RJ-002 --tree out\respaldo-visual\r1-rj002.tree.json
   ```
   Binarios release de `902ccae2` (`.commit` al lado). Trae `dibujo-nota-2`: «dibujo: el colector
   CL-307 entra aguas abajo de la reja: el agua que trae no cruza las barras; el dibujo sigue al
   diseño y no se corrige». La captura `--snap --scene validar --objeto RJ-002 --distancia 8` corta el
   inspector tras la primera nota, como `07-reja-*.png`: no se guardó.
5. `side_pipe_mark.rs`, `the_amber_of_the_mark_is_the_warning_colour_of_the_app`: en la escena GPU de
   la cadena sin hornear, los tramos del color `pending` del tema oscuro (± 1e-3 en luz lineal) son
   exactamente las marcas de `SidePipeMarks`, y hay alguna.

## Mutaciones

Nuevas: `valvula-con-tres-tramos-juzgada`, `marca-en-tramo-de-largo-cero-al-salir`,
`giro-nan-en-la-valvula`, `costado-con-vertice-repetido`, `reja-largo-por-omision`,
`reja-canal-de-cero`, `ambar-distinto-del-aviso`. Reapuntadas por el arreglo: `reja-recorte-de-pozo`,
`reja-nota-aguas-abajo-al-reves`, `reja-nota-aguas-abajo-fuera-de-objeto-ver`. Reparadas: `tramo-de-costado-es-el-alineado` y `quiebre-de-pendiente-de-costado` no aplicaban desde `a5f65032`
(clippy quitó el `*l` de su patrón); `mutar.ps1 -Comprobar` lo decía. Más las del código tocado:
`quiebre-de-pendiente-dice-de-costado`, `marca-en-tramo-de-largo-cero`,
`aviso-de-valvula-aunque-el-catalogo-juzgue`, `marca-en-el-tubo-alineado`, `reja-nota-sin-proporcion`,
`reja-barras-paralelas-al-eje`, `reja-inclinacion-al-reves`, `reja-canal-sin-girar`.
```
pwsh -NoProfile -File scripts/mutar.ps1 -Comprobar        # Los 1415 patrones aplican.
pwsh -NoProfile -File scripts/mutar.ps1 -Solo <nombre>    # 20 invocaciones
```
20 de 20 detectadas. `mutar.ps1` conserva su BOM (`EF BB BF`).

## Huellas

No se movió ninguna: con la receta compilada el largo es el de antes y el orden de las partes de la
reja es el mismo; la nota del codo no entra en ninguna salida con huella (AX-001 trae su
`radio_curvatura`). `ca05_output_fingerprints_of_the_unbaked_chain` y
`ca19_the_blender_scene_of_the_unbaked_chain_keeps_its_fingerprint` pasan en `check -Completo`.

## Compuerta

```
python tools/fabrica/documentos.py mediciones                                  # documentos en orden
python tools/fabrica/documentos.py spec <spec> --tickets <dir>                 # documentos en orden
python tools/fabrica/documentos.py tests --base main <spec>                    # documentos en orden
pwsh -NoProfile -File scripts/check.ps1 -Completo
```
`check -Completo: VERDE en 23.2 min` sobre `902ccae2` más esta evidencia (pruebas del workspace: 2116 corridas, 2116 pasan, 17 saltadas; banco 4 de 4 y CA-29 1 de 1, release). Con `NEXTEST_TEST_THREADS=6`: la primera corrida sin ese límite la paró el sistema por falta de memoria a la altura de la prueba 554 de 2116, sin ningún rojo hasta ahí.
