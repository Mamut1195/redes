# Ticket 03 · accesorio de respaldo con bocas: medida «después»

Fecha: 18/12/2026. Código: `20f11667` en `cambio/respaldo-visual` (binarios release de ese commit).

## Qué cambia
- `parts::fitting_leg_m(tipo, dn)`: el largo de la pata (centro → boca) del codo, la tee, la cruz, la
  reducción y la unión de respaldo; `None` para el tapón. La misma proporción del DN de antes: lo usan
  el dibujo (`parts::accesorio`) y el recorte (`pipe_layout`), así que la boca y el fin del tubo no se
  separan.
- `parts::accesorio` recibe el diámetro exterior dibujado del tubo más ancho que llega
  (`ConnectedPipes::widest_drawn_pipe_mm`, el mismo `Link::diametro_exterior_m` con que el pintor y la
  geometría estática dibujan el tubo, redondeado hacia arriba al mm). Cada pata es
  `FITTING_BODY_OVER_PIPE` (1,15, proporción de dibujo, no dato) veces más gruesa que ese tubo, y nunca
  más delgada que su proporción del DN de hoy. La caché de piezas ya usa `ConnectedPipes` entero como
  clave: el campo nuevo entra en ella sin tocarla.
- `pipe_layout::fallback_wall_offset`: un accesorio (`Family::Fitting`) da
  `piece_inputs::fallback_fitting_mouth_m`, el largo de la pata, salvo donde la vista lo dibuja como
  símbolo «sin dato» (sin DN, codo sin ángulo, sin eje), con bridas o como tapón: ahí 0, como hoy.
  Válvulas, llaves e hidrantes siguen en 0 (RD-M10b). Las anclas de una pieza horneada siguen ganando
  (`wall_offset` las mira antes que el respaldo).
- `piece_inputs` deja de nombrar `pipe_layout` (toma `drawing_bore_m` de `port_frame`, donde vive), así
  `pipe_layout → piece_inputs` no cierra un ciclo (`module_layers.rs` en verde).
- Coste: el recorte en un accesorio lee sus tramos (`connected_pipes`, un recorrido de los tramos del
  proyecto) por cada extremo que llega a un accesorio. El banco no tiene accesorios; sin medir en una
  red con muchos.
- La reducción usa el tubo más ancho para sus dos lados (solo dibuja cuando sus tramos concuerdan en el
  DN, si no es «sin dato»): no hizo falta un radio por pata.

## Pruebas (TDD)
Vistas en rojo antes del código:
- `ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend` («AX-002: TB-202 ends 0.0000 m
  from the node, its leg is 0.3520 m long»).
- `ca06_no_pipe_vertex_lies_inside_the_body_of_the_tee_or_the_bend` («AX-002: 96 pipe vertices inside
  the body»).
- `a_bend_whose_pipes_turn_another_angle_still_trims_them_at_its_mouth` (FIA, D45: recorte 0).
- `a_pipe_to_a_very_close_node_keeps_a_stub_past_the_mouth` (FIA: el tubo empezaba en el centro).

Guardias de lo de hoy, en verde antes y después: `ca09_valves_cocks_and_hydrants_keep_the_pipe_at_their_centre_and_baked_fittings_their_anchor`
y `a_fitting_drawn_as_the_sin_dato_symbol_keeps_its_pipes_at_its_centre` (tee sin DN ni tubos, tee con
tramos que no concuerdan, codo sin ángulo, tapón).

CA-06 mide sobre la malla que dibujan la escena y el pintor (`view::pieza_con_detalle`, nivel 2): el
largo de cada pata (dónde está su boca), su radio, la dirección del centro de su boca y, en AX-001, el
ángulo entre patas (90° declarados, ± 0,5°). El radio exigido es el de las caras planas de la pata
(radio × cos 15°), mayor que el radio exterior del tubo.

Pruebas existentes que cambian: **ninguna**. `a_fitting_without_dn_takes_the_dn_its_pipes_agree_on` y
`a_tee_turns_its_run_and_branch_toward_its_pipes` pasan sin tocarlas: el largo de la pata no cambió y
los tubos de esas pruebas no engruesan el cuerpo por encima de lo que miden.

## Huellas (CA-05, CA-19)
Solo cambia el `.glb`, por los recortes de CA-06 y el cuerpo más grueso: `GLB_DEBUG` y `GLB_RELEASE`
re-sembrados en `20f11667` (`a21ec1aa…` en depuración, `5a5d8b4a…` en release, las dos corridas de
`ca05_output_fingerprints_of_the_unbaked_chain` en verde). El snapshot `huellas_salidas` (cantidades,
despiece, DXF, GeoJSON, perfiles, `validar`, `proyecto info`, journal) no cambia.

## Banco de 20 000 tramos (REN, CA-04)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida | 02 (`02-despues.md`) | 03 | Tope |
|---|---|---|---|
| Armar la escena GPU (`malla3d`, una corrida) | 310,9 ms | 311,2 ms | < 1 000 ms: cumple |
| Bytes por objeto | 2 215,4 | 2 215,4 | < 4 000: cumple |
| Escena GPU | 42,7 MB | 42,7 MB, sin aviso | presupuesto 512 MB: cumple |
| Escena GPU de 5k tramos | 11,0 MB | 11,0 MB | — |

`2 passed; 0 failed; 5 ignored`. La red del banco no tiene accesorios: era de esperar que no se moviera.

## Capturas (CA-08, parte del accesorio)
```
redes proyecto cadena --salida <dir>\cadena.redes
$env:REDES_PROJECT = "<dir>\cadena.redes"
redes-app --snap out\respaldo-visual\03-ax002-iso.png --scene validar --objeto AX-002 --sin-terreno --distancia 3
redes-app --snap out\respaldo-visual\03-ax002-planta.png --scene validar --objeto AX-002 --sin-terreno --distancia 3 --vista planta
redes-app --snap out\respaldo-visual\03-ax001-iso.png --scene validar --objeto AX-001 --sin-terreno --distancia 3
```
Cada una con su `.commit` (`20f11667…`), vista GPU.

- `03-ax002-iso.png` («716 malla»): la tee crema con sus tres patas; los tres tubos azules llegan a la
  boca de cada pata y se cortan ahí. El cuerpo es algo más grueso que el tubo; ningún tubo asoma por
  el cuerpo ni lo atraviesa.
- `03-ax002-planta.png` («536 malla»): la tee en planta, el tramo recto este–oeste y el ramal al norte;
  cada tubo termina en el borde de su pata, y las patas se ven más anchas que los tubos.
- `03-ax001-iso.png` («660 malla»): el codo de 90° con sus dos patas a lo largo de TB-201 y TB-202;
  cada tubo termina en su boca, sin tubo dentro del cuerpo ni asomando.

Pendiente: aprobación de Jonnathan. El quiebre de TB-003 (CA-08) es del ticket 04.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
Nuevas: `accesorio-respaldo-recorta-en-el-centro`, `accesorio-respaldo-cuerpo-del-dn`,
`accesorio-respaldo-cuerpo-justo`, `valvula-recorta-en-una-boca`, `accesorio-sin-dato-recorta`,
`tapon-con-boca`. Reapuntadas al código nuevo: `tubo-corto-en-accesorio` (ahora la válvula) y
`llave-recorta-tubo`. Las ocho, una por una con `-Solo`: detectadas, cero sobrevivientes.
