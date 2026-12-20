# Ticket 07 en la tanda: reja de respaldo dentro de su canal

Escrito en la rama `lote1/07` (desde `da3ed22f`) **sin compilar ni correr nada** (regla de la tanda,
18/12): ni `cargo`, ni `check.ps1`, ni `mutar.ps1`, ni la app, ni Blender. El rojo de las pruebas, el
verde, las mutaciones y las capturas los ve el integrador en `lote/1`. Ninguna receta de Blender cambia.

## Qué se escribió

- `crates/redes-core/src/piece_inputs.rs`
  - El largo del canal sale de la receta compilada en el núcleo: `include_str!` de
    `tools/blender/build_plant_screen.receta.json` (sin abrir disco, `io_ports`), leído una vez
    (`LazyLock`) con `recipe_unsourced_shape_m` (solo vale un `desde: forma`, `unidad: m`,
    `sin_fuente: true`, finito y positivo). `screen_channel_length_m()` = 3,0 m.
  - `screen_channel(n)`: ancho, altura, espesor de pared, inclinación y número de barras con los que se
    dibuja, y si cada uno es del diseño (`DrawnMeasure`). Un valor ausente, no finito, ≤ 0, > 400 m,
    una inclinación fuera de (0°, 90°] o con la que las barras no caben en el canal, o un número de
    barras fuera de 2..40 se dibuja con la proporción de antes (1,2 m; 1,4 m; 0,12 m; 90°; 8) y no se
    rellena ningún atributo.
  - `connected_pipes` de una reja solo da su giro (`screen_channel_turn`): el +X del canal (aguas
    abajo, donde la receta inclina la cabeza de las barras) va con el flujo del primer colector por
    código que sale de la reja; si no hay, con el del primero que llega. Sin tramos: sin giro.
  - `screen_channel_mouth_m`: dónde empieza un colector, en la cara exterior del canal que cruza (la
    regla `rect_exit` de la receta): a lo largo, medio canal; de lado, la cara exterior del muro.
  - Notas del respaldo (`fallback_drawing_notes`, las que leen el inspector y `objeto ver`): siempre
    «canal de 3.00 m de largo: forma de la receta, sin fuente»; y por cada medida que es proporción,
    «… proporción de dibujo: sin … declarado» o «… el valor declarado no se puede dibujar» (o «con la
    inclinación declarada las barras no caben en el canal de 3.00 m»).
  - `plan_turn` ahora usa `heading_turn` (el mismo redondeo a décimas de grado, movido a una función).
- `crates/redes-core/src/pipe_layout.rs`: `fallback_wall_offset` de una reja = `screen_channel_mouth_m`
  (antes caía en el radio de pozo, 0,75 m).
- `crates/redes-core/src/view.rs`: las unidades de la cadena (`Geometry::Unit`) se giran con
  `pipes.turn`; solo la reja trae giro, las otras unidades siguen igual.
- `crates/redes-core/src/parts_cadena.rs`: `reja` dibuja `losa_fondo` (espesor de pared, bajo la
  solera), `muros` (dos, del largo del canal, de `altura`), `marco` (dos montantes y dos travesaños
  inclinados, dentro del canal) y `barras` (solo con detalle ≥ 1), todos en el plano de las barras;
  `screen_bar_axis` da el eje de una barra (pie aguas arriba junto a la solera, cabeza aguas abajo).
- `crates/redes-core/tests/respaldo_visual.rs`: solo comentarios de `GLB_DEBUG`, `GLB_RELEASE` y
  `BLENDER_SCENE` (PENDIENTE de resembrar, ver abajo).
- `docs/familias/fichas/comun.reja.md` §7: párrafo de la pieza de respaldo.
- `scripts/mutar.ps1`: cinco mutaciones nuevas al final y una reapuntada (BOM UTF-8 conservado,
  `EF BB BF`; fin de línea LF como el resto del archivo).

## Pruebas nuevas

| Archivo | Prueba | Cubre |
|---|---|---|
| `crates/redes-core/src/parts_cadena.rs` (unitaria) | `ca15_the_fallback_screen_stands_across_its_channel_leaning_downstream` | CA-15 en el marco de la pieza: ancho libre 1,6 m, muros de 0,20 m, largo de la receta, marco dentro del canal, barras atravesadas a 75° ± 0,5° con la cabeza aguas abajo |
| `crates/redes-core/src/parts_cadena.rs` (unitaria) | `the_simple_level_of_the_screen_keeps_its_channel_and_frame` | nivel simple: canal y marco, sin barras |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `the_screen_channel_is_as_long_as_both_copies_of_its_recipe` | ING/ARQ: una sola cifra; las dos copias de la receta (tools y biblioteca-oficial) dan el largo compilado |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `ca15_the_channel_of_the_fallback_screen_runs_along_its_outlet` | CA-15 en la vista: canal con el flujo de CL-308 (± 1°), extensión ± L/2 y ± 1,0 m, cabezas aguas abajo |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `ca16_the_collectors_of_the_fallback_screen_end_at_its_channel_not_at_a_manhole_wall` | CA-16: CL-308 empieza a L/2 ± 1 mm en el eje del canal; CL-307 termina en la cara exterior del muro; ambos donde la pieza horneada tiene su ancla; ninguno a 0,75 m |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `ca17_the_notes_of_the_chain_screen_give_its_channel_and_what_is_drawing` | CA-17: notas exactas de la RJ-002 de la cadena |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `ca17_a_screen_without_inclination_wall_or_width_is_drawn_with_the_proportion_and_says_so` | CA-17: sin `inclinacion`, `espesor_pared` y `ancho`; nada rellenado |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `ca17_unreadable_measures_of_a_screen_are_drawn_with_the_proportion_without_panicking` | SEG/FIA: NaN, ±∞, negativos, 1e300, 0°, 120°, 10° (no cabe), 1e9 barras: proporción, nota, sin NaN en la pieza ni en los colectores |
| `crates/redes-core/tests/reja_en_su_canal.rs` | `a_screen_without_pipes_draws_its_channel_unturned` | FIA: sin tramos, sin giro y sin recorte |
| `crates/redes-cli/tests/reja_en_su_canal.rs` | `ca17_objeto_ver_says_which_measure_of_the_fallback_screen_is_drawing` | CA-17 con el binario real: las notas de `objeto ver` son las del inspector, texto a texto; el `.redes` no cambia |

## Mutaciones (`scripts/mutar.ps1`)

Nuevas (cada patrón aparece una vez en el código de esta rama; comprobado con el mismo `[regex]`):

| Nombre | Archivo | Qué hace | Prueba |
|---|---|---|---|
| `reja-recorte-de-pozo` | `pipe_layout.rs` | el recorte de la reja vuelve a 0,75 m | `ca16_…` (`reja_en_su_canal`) |
| `reja-barras-paralelas-al-eje` | `parts_cadena.rs` | barras a lo largo del canal | `ca15_the_fallback_screen_stands_…` (unitaria) |
| `reja-inclinacion-al-reves` | `parts_cadena.rs` | cabeza aguas arriba | `ca15_the_fallback_screen_stands_…` (unitaria) |
| `reja-canal-sin-girar` | `view.rs` | la unidad no gira con sus tramos | `ca15_the_channel_…` (`reja_en_su_canal`) |
| `reja-nota-sin-proporcion` | `piece_inputs.rs` | la nota del ancho no dice «proporción de dibujo» | `ca17_` (`reja_en_su_canal`) |

Reapuntada (la spec lo permite: «las mutaciones … de la reja se reapuntan al código nuevo»):
`unidad-de-cadena-sin-partes` (`view.rs`) buscaba `return build(n, lod);`, que ya no existe; ahora
quita el bloque `if let Some(Geometry::Unit(build)) = geometry { … .collect(); }` entero. Misma
intención, misma prueba (`the_chain_units_are_built_by_their_own_parts`).

Las otras mutaciones de `view.rs`, `pipe_layout.rs`, `piece_inputs.rs` y `parts_cadena.rs` siguen
aplicando igual que en `da3ed22f` (las de varias apariciones ya lo eran y declaran `Todas`).

## Pruebas existentes que cambian

Ninguna prueba cambia su afirmación. Solo los comentarios de las huellas de `respaldo_visual.rs`.
**Huellas que el integrador debe resembrar** (CA-15 y CA-16 las mueven, como dice el ticket):
`GLB_DEBUG`, `GLB_RELEASE` (`ca05_output_fingerprints_of_the_unbaked_chain`) y `BLENDER_SCENE`
(la escena de Blender dibuja las piezas y los tramos con el mismo recorte; plan, «Dudas» 2). El resto de
`huellas_salidas` (cantidades, despiece, dxf, geojson, perfiles, validar, info, journal) no debería
moverse: si se mueve, es un hallazgo, no se resiembra.

## Capturas pendientes (CA-18, las saca el integrador)

Sobre la cadena sin hornear, en una carpeta temporal:

```
redes proyecto cadena <carpeta>\cadena.redes
$env:REDES_PROJECT="<carpeta>\cadena.redes"
redes-app --snap out\respaldo-visual\07-reja-iso.png --scene validar --objeto RJ-002 --sin-terreno --distancia 8
redes-app --snap out\respaldo-visual\07-reja-planta.png --scene validar --objeto RJ-002 --sin-terreno --distancia 8 --vista planta
```

(`redes proyecto cadena`: comprobar en `redes proyecto --help` cómo recibe la carpeta de salida;
`--vista planta` según `docs/04-guia.md`, escena `validar`.) Cada imagen con su `.commit` al lado. Lo que Jonnathan debe
ver: CL-307 entra por la cara del muro sur, CL-308 sale por el extremo del canal, y la reja atraviesa el
canal con las barras inclinadas hacia DZ-002.

## Dudas (con recomendación)

1. **CA-15/CA-16 no se pueden cumplir a la letra en la cadena.** CL-307 y CL-308 llegan a RJ-002 con
   unos 115° entre sí: el canal no puede estar «alineado con CL-307 y CL-308», ni los dos colectores
   terminar «a la mitad del largo». Decidí: el canal sigue el flujo del colector de salida (CL-308; si
   no hay, el de entrada) y cada colector termina en la cara exterior del canal que cruza, que es
   justo donde la pieza horneada pone sus anclas (`rect_exit`: CL-308 a 1,5 m, CL-307 a unos 1,106 m,
   en la cara del muro). **Recomendación:** aprobar esta lectura y ajustar en la spec el texto de CA-15
   y CA-16 («alineado con su colector de salida»; «en la cara del canal que cruza»).
2. **Nota del número de barras.** El ticket nombra `inclinacion`, `espesor_pared` y `ancho`; la reja
   también dibuja 8 barras sin `numero_barras`, y lo digo en una nota más («8 barras, proporción de
   dibujo»). **Recomendación:** mantenerla (D20: lo que se dibuja sin dato se dice).
3. **Espesor de la losa.** La losa del respaldo usa el `espesor_pared`; la receta tiene un
   `floor_thickness_m` de 0,25 m sin fuente. **Recomendación:** dejarlo así (no añade otra cifra sin
   fuente); si se quiere igual a la horneada, leer `floor_thickness_m` de la receta compilada como el
   largo.
4. **Inclinación que no cabe.** Una `inclinacion` con la que las barras se salen del canal de 3,0 m
   (p. ej. 10°) se dibuja vertical y la nota lo dice; no es una discrepancia de `validar` (no se
   comprueba el diseño). **Recomendación:** aprobar.

## Dónde más temo un error de compilación

- `include_str!("../../../tools/blender/build_plant_screen.receta.json")` en `piece_inputs.rs`: la ruta
  es relativa al archivo (`crates/redes-core/src/`). Si el empaquetado de la crate se usa alguna vez,
  el archivo queda fuera; hoy no se publica.
- `screen_channel_turn`: cierres `|l: &&Link|` pasados a `find_map` y `pipe_direction_at(l, …)` con
  `&&Link` (coerción por deref).
- `view.rs`: `pt::Parte { nombre, mesh: turned(…) }` dentro del `map` de la rama `Unit`.
- `parts_cadena.rs`: cierre `eje` que llama a `screen_bar_axis`; `for lado in [-1.0f32, 1.0]`.
- Pruebas: `format!` con constantes como argumentos implícitos (`{PRESENTATION_WALL_M:.2}`), cadenas
  con `\` de continuación, `&Default::default()` como `&NodeAnchors`, `Value::Num` desde
  `redes_core::families`.
- Clippy: `cast_*` no se pide; `b as usize` en el número de barras va tras filtrar 2..40.
