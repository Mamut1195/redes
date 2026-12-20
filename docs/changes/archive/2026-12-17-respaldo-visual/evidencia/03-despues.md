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

## Segunda pasada: hallazgos del adversario (`03-adversario.md`)
Fecha: 18/12/2026. Código: el commit «Ticket 03, segunda pasada» sobre `bd838ca6`.

### H1: tubo fuera de toda pata
- Regla: un tubo se recorta en la boca solo si en planta va a lo largo de una pata, dentro de
  `piece_inputs::MOUTH_ALIGNMENT_DEG` = 4°; si no, llega al centro, dentro del cuerpo, como antes del
  ticket. Las patas se comparan ya giradas y en espejo como las dibuja la vista
  (`parts::fitting_leg_directions` + `PlanTurn`). El ángulo declarado (D45) y la orientación de las
  patas no cambian.
- Por qué 4°: recortado en la boca, el extremo del eje queda a `pata × sen(desvío)` del eje de la pata.
  La pata más delgada para su largo es la de DN 20 o menos (radio 0,011 m, largo 0,12 m; entre caras
  planas de 8 lados, 0,0102 m): el extremo queda dentro mientras sen(desvío) ≤ 0,0847, o sea hasta
  4,86°. Con 4° queda dentro para todo DN y nivel. En DN 110 el adversario midió 0,0987 m de hueco
  con el codo de 45° y tubos a 90°, y 0,049 m con el ramal a 60°.
- Rojo visto (recorte viejo restaurado a mano, sin las aserciones del recorte): «L2 ends 0.0987 m
  from the body of C1, more than its radius 0.0630 m», y con ellas «45° off its second leg: left
  0.2419…, right 0.0» y «5° off: at the centre: left 0.2419…».
- Prueba que cambia, del mismo ticket: `a_bend_whose_pipes_turn_another_angle_still_trims_them_at_its_mouth`
  pasa a `a_pipe_along_no_leg_of_its_fitting_runs_into_its_body`. Pedía que el tubo a 90° de un codo de
  45° se recortara en una boca a la que no apunta (el hueco de H1). Ahora el tubo a lo largo de la
  primera pata sigue en su boca y el otro llega al centro. Suma la tee con ramal a 60° y la cruz a 80°.
  Para cada tubo de la prueba mide la distancia del extremo del eje dibujado a la malla de
  `view::pieza_con_detalle(…, 2)` y exige que no pase del radio exterior del tubo (0 dentro de una pata).
- Nueva: `a_pipe_a_few_degrees_off_a_leg_stops_at_its_mouth` (3° en la boca, 5° al centro).
- Nota para la spec: su FIA dice «un accesorio cuyas patas no apuntan a sus tubos (…) recorta igual
  en la boca». Con esta regla, el tubo que va por una pata se recorta en su boca y el que no va por
  ninguna llega al centro. La spec no se tocó en esta pasada.

### H2: primer tramo vertical
`pipe_direction_at` da `None` cuando el primer tramo no tiene largo en planta, y entonces el recorte
es 0. Rojo visto: «L2 ends 0.3776 m from the body of C1». Ahora el tubo
(500,0,100) → (500,0,101) → (505,0,101) empieza en el centro del codo, a la cota de su eje
(`a_pipe_rising_straight_from_a_bend_starts_at_its_centre`).

### H3: recorrido cuadrático
`piece_inputs::legs_of` lee los tramos del nodo con el índice nodo → tramos del proyecto
(`Project::tramos_de`, O(grado)) en vez de recorrer todos. Escena, selección, pintor y glTF pasan
por ahí (`connected_pipes`), así que ninguna firma cambia. El índice se rehace al abrir y se mantiene
en cada alta. Banco nuevo en `tests/banco.rs`:
```
cargo test --release -p redes-core --test banco banco_8k_accesorios -- --nocapture
```
Uniones DN 110 en filas de 100, tramos de 6 m con referencia al eje; mediana de 5 de cada medida.
La misma prueba se corrió en esta máquina sobre `cfe50a6e` (antes del ticket, en un worktree temporal
ya borrado) y sobre `bd838ca6` (después del ticket, antes de esta pasada).

| Medida, 8 000 accesorios / 7 920 tramos (release) | `cfe50a6e` | `bd838ca6` | esta pasada | Tope |
|---|---|---|---|---|
| `Scene::build` | 410,1 ms | 1 382,8 ms | 167,8 ms | < 1 000 ms: cumple |
| `RejillaSeleccion::nueva` | 5,4 ms | 333,6 ms | 14,7 ms | < 100 ms: cumple |
| Escena 2 000 → 8 000 | ×10,4 | ×16,2 | ×4,9 | < ×8: cumple |

La escena baja de lo que costaba antes del ticket: las piezas ya leían sus tramos recorriendo el
proyecto. La rejilla queda 9,3 ms por encima de antes: es el recorte de cada extremo, que antes no
había. Una segunda corrida de esta pasada dio 134,8 ms y 16,1 ms (×4,0). En depuración, la prueba
tarda unos 11 s (escena 1 565 ms, ×4,1): vigila el crecimiento; los topes en ms solo en release.

### Huellas y capturas
La cadena no tiene tubos fuera de su pata ni tramos verticales en un accesorio: `.glb` y snapshot
`huellas_salidas` no cambian. `ca05_output_fingerprints_of_the_unbaked_chain` pasa en depuración y en
release sin resembrar. Las capturas de AX-002 y AX-001 no se rehacen: dibujan lo mismo.

### Mutaciones (`scripts/mutar.ps1 -Solo`, una por una)
- Reapuntada: `accesorio-respaldo-recorta-en-el-centro`.
- Nuevas: `accesorio-recorta-sin-mirar-la-pata`, `accesorio-tolerancia-ancha` (6°),
  `accesorio-tolerancia-estrecha` (2°), `accesorio-patas-sin-girar`, `accesorio-patas-sin-espejo`,
  `tubo-vertical-recorta-en-planta`, `tramos-del-accesorio-sin-indice` y `accesorio-sin-eje-recorta`.
- `accesorio-sin-eje-recorta` (quita la guarda `axis_lift_mm(n, pipes)?`) sobrevivió. La cubre ahora
  `a_fitting_without_an_axis_keeps_its_pipes_at_its_centre`: una unión con DN, sin solera ni
  `cota_eje` y tubos que no concuerdan en la cota es el símbolo «sin dato», y sus tubos llegan al
  centro.
- Las nueve: detectadas, cero sobrevivientes.

## Tercera pasada: el tubo que sube más de lo que cubre la pata (ADV2-01 y ADV2-02)

Regla: antes de recortar un tubo en la boca de su pata, se mide cuánto sube o baja en ese recorte,
con el mismo cálculo que el recorte (`trimmed_end`, incluido el tope de 0,45 del tramo). Si sube más
que su diámetro exterior, no se recorta y llega al centro (`rises_off_its_leg` en `pipe_layout`). La
pata es horizontal y al menos 1,15 veces más gruesa que el tubo (`FITTING_BODY_OVER_PIPE`), así que,
recortado, el extremo queda a menos de su radio de la malla. La regla del adversario (subida menor
que radio de la pata menos radio del tubo, 0,0095 m en DN 110) dejaba en el centro la unión DN 110 al
30 % (sube 0,0726 m), que debía seguir en la boca; por eso se mide hasta el diámetro. El tubo
vertical (H2) queda como caso límite: sube 0,45 m en el recorte.

Huecos medidos con una sonda temporal en `piezas_de_respaldo.rs` (borrada), con
`pieza_con_detalle` en los niveles 1 y 2 y la misma distancia que `every_pipe_touches_its_fitting`:

| Caso | Recorte (m) | Hueco (m) | Radio del tubo (m) |
|---|---|---|---|
| Codo DN 110, montante desplazado 0, 1e-7, 1e-5, 1e-4, 1e-3 y 1e-2 m | 0 | 0 (niveles 1 y 2) | 0,063 |
| Unión DN 110 al 30 % | 0,242 | 0,0002 | 0,063 |
| Unión DN 110 al 50 % | 0,242 | 0,0486 | 0,063 |
| Unión DN 110 al 100 % | 0 | 0 | 0,063 |
| Unión DN 20 al 30 % | 0,120 | 0,0147 | 0,018 |
| Unión DN 20 al 60 % | 0 | 0 | 0,018 |

DN 20 al 30 % sube justo su diámetro (0,036 m): la prueba usa 25 % para no quedar en el borde.
Pruebas nuevas: `a_pipe_rising_almost_straight_from_a_bend_starts_at_its_centre` (1e-4 y 1e-2 m) y
`a_steep_pipe_along_a_leg_runs_to_the_centre_and_a_gentle_one_stops_at_the_mouth`; las dos vieron
rojo antes del arreglo (recorte 0,242 m donde se esperaba 0).

Mutaciones (`scripts/mutar.ps1 -Solo`, una por una): nueva `tubo-empinado-recorta-en-la-boca` (quita
la comprobación de altura), detectada. `tubo-vertical-recorta-en-planta` sobrevivió al principio,
porque la regla nueva ya deja el montante vertical en el centro; ahora
`a_pipe_rising_straight_from_a_bend_starts_at_its_centre` exige además que
`fallback_fitting_mouth_m` no dé boca a un tubo sin dirección en planta, y la detecta. Las dos: cero
sobrevivientes.
