# Ticket 05 en la tanda: aviso de la válvula en un quiebre sin codo y su nota

Primera tanda de «Compilación en tandas» (decisión de Jonnathan del 18/12): escrito **sin compilar
ni correr nada** (ni `cargo`, ni `check`, ni `mutar`). Solo se pasó `rustfmt --check`/`rustfmt` sobre
los archivos tocados. Ninguna prueba se vio en rojo ni en verde: el integrador las corre; las
mutaciones de abajo sustituyen al «rojo visto».

## Qué se escribió
- `routing` (debajo de `validar` y de `view`, sin arista nueva entre ellos): `StraightPieceKink`
  (turno, válvula, `links` [tramo que llega, tramo que sale], `side_links`, `missing`),
  `straight_piece_kink(p, &turn, &verdict)` (solo un giro en una válvula recta que el catálogo no
  pudo juzgar: `Verdict::NotEvaluable`), `straight_piece_kink_at(p, n)` y `straight_piece_kinks(p)`
  (recorre solo las válvulas, para que la escena del 06 la pida al armarse). `turns` usa ahora
  `piece_turn`, el mismo cálculo de antes sacado a una función. Arista nueva `routing → piece_inputs`
  (sin ciclo: `piece_inputs` no llega a `routing`).
- El tramo de costado: el que no va a lo largo del eje dibujado del cuerpo de la válvula
  (`piece_inputs::valve_axis_in_plan`, el eje Y de `parts::valvula` girado por `PlanTurn`, D45),
  con la tolerancia de «sigue recto» (`runs_straight`); si ninguno o los dos van por el eje, los dos.
- `validar::change_of_direction`: ese caso deja de ser `no_evaluable` y es `aviso` con `objetos`
  [válvula, llega, sale], `medido` el giro (°), `umbral` 0,5 (`STRAIGHT_DEG`), `unidad` «°», fuente
  `STRAIGHT_PIECE_TURN` («referencia de Redes, no norma: una válvula es una pieza recta (D150)») y un
  mensaje con «pieza recta», «el diseño no trae codo y no se corrige», el tramo de costado y lo que
  faltó. Cuenta en `incumplen`. La fuente se pone al crear el hallazgo y el bucle de fuentes de
  `validar` solo rellena las vacías (las demás reglas siguen igual: todas nacían vacías).
- `REGLAS`: la descripción de `cambio_direccion` gana «una válvula en un quiebre sin codo es aviso
  (D150)» (plan, Dudas 3). Sin regla ni código `W_` nuevos: `redes esquema` no cambia.
- `validar::element::drawing_notes` añade, se dibuje como se dibuje la válvula, la nota «el tramo X
  entra de costado: la válvula es recta y el diseño no trae codo (D150)» (sin cifras, así que no
  necesita fuente). Llega sola al inspector (`drawing_note_rows`) y a `objeto ver` (`drawing_section`).

## Pruebas nuevas
- `crates/redes-core/tests/respaldo_visual.rs`:
  `ca10_the_chain_kinks_at_vl108_and_vl109_with_one_pipe_from_the_side`,
  `ca10_validar_gives_a_notice_on_vl108_and_vl109_not_an_unevaluable_turn` (incluye `--solo` frente
  a la validación entera y un `--reglas` con archivo: la fuente no cambia),
  `ca13_the_drawing_notes_of_vl108_name_the_pipe_from_the_side`.
- `crates/redes-core/tests/trazado.rs` (pruebas nuevas, ninguna existente tocada):
  `ca10_a_valve_turn_the_catalogue_cannot_judge_is_a_notice_with_its_own_source` (sin deflexión
  publicada y sin catálogo; 0,5° no es giro),
  `ca11_a_turn_the_catalogue_judges_or_away_from_a_valve_keeps_todays_finding` (válvula con
  deflexión: aviso del catálogo o nada; unión y vértice de tramo sin dato: `no_evaluable`).
- `crates/redes-cli/tests/respaldo_visual.rs` (nuevo, binario real):
  `ca10_validar_gives_the_valve_notice_on_the_unbaked_and_the_versioned_chain` (`ok:true` y salida
  0, `--solo cambio_direccion` da lo mismo, el `.redes` no cambia byte a byte),
  `ca13_objeto_ver_gives_the_side_pipe_note_of_vl108`.

## Mutaciones nuevas (`scripts/mutar.ps1`, BOM conservado)
`valvula-en-quiebre-vuelve-a-no-evaluable`, `valvula-en-quiebre-vuelve-a-no-evaluable-cli`,
`aviso-de-valvula-aunque-el-catalogo-juzgue`, `tramo-de-costado-es-el-alineado`,
`fuente-de-la-valvula-del-catalogo`, `fuente-de-la-valvula-pisada`, `nota-de-costado-ausente`.
Cada patrón aparece exactamente una vez (comprobado con una expresión regular sobre el archivo, no
con `mutar.ps1`); también siguen aplicando una vez las 71 mutaciones que ya apuntaban a
`routing.rs`, `validar.rs`, `validar/element.rs`, `validar/threshold_source.rs` y
`piece_inputs.rs` (entre ellas `elemento-notas-de-respaldo` y `giro-en-valvula-ignorado`).
No había mutaciones de la severidad de `cambio_direccion` que reapuntar.

## Pruebas existentes que cambian
- `crates/redes-core/tests/snapshots/respaldo_visual__huellas_salidas.snap`, línea `validar`: **el
  integrador debe resembrarla** (no se pudo calcular sin correr). Es el cambio que la spec permite
  (CA-10 y plan, Dudas 3: los avisos de VL-108/VL-109 y la descripción de la regla); las demás
  líneas no deben moverse.
- Ninguna otra. Revisadas a mano: `integridad.rs`
  (`a_turn_at_a_valve_is_judged_and_one_inside_a_manhole_is_not` tiene catálogo con deflexión: la
  juzga el catálogo y no cambia), `trazado.rs` (accesorios y vértices: no cambian), los
  `drawing_notes` de VL-110 y VL-111 (tramos rectos: sin nota nueva) y la mutación
  `elemento-notas-de-respaldo` (su patrón sigue aplicando y su prueba la sigue viendo).

## Capturas
No pide (las de VL-108 son del 06).

## Riesgos de compilación y dudas
- Lifetimes de `StraightPieceKink<'a>`: `straight_piece_kink` toma `&Turn<'a>` y clona; los `&Link`
  salen de `turn.links` con `*a`/`*b` para conservar `'a`. Es el punto donde más temo un error.
- `routing::STRAIGHT_DEG` es `pub(crate)`: lo usa `validar` (mismo crate).
- `piece_inputs::valve_axis_in_plan` supone que el cuerpo de respaldo de la válvula va por su eje Y
  (`parts::valvula`, «eje horizontal a lo largo de Y») y que `plan_turn` gira una válvula con
  `angle(first) − π/2`; la prueba del tramo de costado calcula el eje por su cuenta.
- Duda (decisión de producto, recomendación tomada): la nota de la válvula sale también cuando la
  válvula está horneada (la cadena versionada), porque el aviso de `validar` también sale allí
  (CA-10) y la pieza horneada también es recta. Si Jonnathan prefiere la nota solo en el respaldo,
  basta con pedirla dentro de `piece_notes`.
- Duda: el mensaje y la nota usan el código del tramo («TB-109»), que es del usuario, no interno;
  la nota cita «(D150)» como pide el plan.
