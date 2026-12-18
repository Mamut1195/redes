# Ticket 04 · rótula en los quiebres de un tramo de respaldo: medida «después»

Fecha: 18/12/2026. Código: `fa0c07ec` en `cambio/respaldo-visual` (binarios release de ese commit).

## Qué cambia
- `pipe_layout::ball_joint_vertices(axis)`: la única función que da los vértices de rótula de un
  tramo, sobre su eje dibujado: los internos donde el tubo gira, en el espacio, más de 0,5°. La usan
  la geometría estática (`gltf::runs_of` → `PipeRun::ball_joint_at_end`) y el pintor
  (`view::dibujar_tramo`).
- `routing::STRAIGHT_DEG` deja de ser privada y el «sigue recto» pasa a una sola función,
  `routing::runs_straight`, que usan `turn_at` (la regla `cambio_direccion`) y la rótula. Esa función
  suma el redondeo `ROUNDING_DEG` (1e-6°) que `routing` ya tenía para medidas sobre UTM: sin él, un
  vértice dibujado a 0,5° exactos mide 0,5° más ruido y llevaba rótula (visto en rojo en
  `a_ball_joint_caps_only_the_vertices_that_turn_more_than_straight_on`, que daba `[1, 2, 4, 6]` en vez
  de `[2, 4, 6]`). La regla cambia solo para giros entre 0,5° y 0,500001°; la huella de `validar` de la
  cadena no se movió.
- `parts::ball_joint(centro, diámetro exterior, nivel, material)`: esfera del diámetro exterior
  dibujado (convención de dibujo, no dato). Nivel 0: nada. Nivel 1: 6 × 3 bandas, caras planas, como
  el tubo de 6 lados. Nivel 2: 12 × 6 bandas, lisa con `round_tri` (normal radial desde el centro,
  ticket 02). Todas las caras miran hacia fuera.
- `PipeRun::mesh(lod)` añade la rótula al final del tramo que gira: la llevan los niveles simple (1) y
  cercano (2, `Scene::near_mesh`) de las celdas y la exportación glTF (nivel 1); el nivel lejano no. El
  pintor la añade al tubo del tramo cuyo vértice final gira, si ese vértice queda delante de la cámara.
- Sin rótula: tramos con segmento horneado (la escena los deja fuera de la geometría estática y el
  pintor los dibuja con sus piezas antes de llegar al tubo), `redes exportar blender`
  (`blender_scene` llama a `tuberia_de_material`, que no cambió) y, en el pintor, tramos dibujados
  como línea. En la GPU no vale: `gltf::static_links` no filtra `drawn_as_line()` y esos tramos
  llevan tubo y rótula cercana (ADV-04-03, anterior a este ticket, sin arreglar aquí).

## Pruebas (TDD)
Vistas en rojo con las funciones nuevas vacías, antes del código:
- `a_ball_joint_caps_only_the_vertices_that_turn_more_than_straight_on` (`pipe_layout`): vértices a
  0,5°, 0,51°, 0°, 30° en planta y −0,5°, 2°, 0,49° en vertical; rótula solo en 0,51°, 30° y 2°.
- `a_ball_joint_is_a_sphere_of_the_outer_diameter_looking_outward` (`parts`).
- `the_painter_caps_the_turn_of_a_pipe_with_its_ball_joint` (`view`): a 3 m del primer quiebre de
  TB-003, cada triángulo de la rótula de nivel 2 está entre los polígonos del pintor donde proyecta.
- `ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu`: TB-003 tiene 11
  vértices internos; 9 giran y llevan rótula (≥ 24 triángulos en el nivel simple, ≥ 100 en el cercano,
  0 en el lejano, todas sus esquinas a DE/2 ± 1 mm del vértice); los 2 que no giran no la llevan.
- `ca07_a_pipe_laid_with_a_baked_segment_has_no_ball_joint`: TB-003 con un segmento horneado no
  dibuja rótula en ningún nivel ni instancia.

Pruebas existentes que cambian, del mismo cambio (01 y 02), sin tocar sus aserciones:
- `painter_full_pipes_of` (ayudante de `ca01_the_cells_of_vl110_draw_the_painters_full_pipe_close_up`
  y `ca01_the_near_pipes_built_on_demand_are_the_ones_built_at_load`): reproduce el pintor y ahora
  añade la rótula donde el pintor la dibuja. Sin eso, `ca01_the_near_pipes…` fallaba (33 746 triángulos
  cercanos frente a 17 666 del ayudante).
- `ca02_the_near_pipe_wall_is_lit_radially_and_its_joints_flat`: los triángulos de rótula caían en el
  grupo «junta plana» y fallaba («a joint corner is lit 20.95° off its face»). Ahora se clasifican
  aparte y se exige su normal radial desde el centro (± 1°), lo que comprueba también que la rótula
  cercana es lisa.

## Huellas (CA-05, CA-19)
Solo cambia el `.glb`, por las rótulas de CA-07: `GLB_DEBUG` = `5d4a06aa…` y `GLB_RELEASE` =
`80eab87d…`, resembrados en `fa0c07ec`; `ca05_output_fingerprints_of_the_unbaked_chain` en verde en
depuración y en release. El snapshot `huellas_salidas` (cantidades, despiece, DXF, GeoJSON, perfiles,
`validar`, `proyecto info`, journal) no cambia.

## Banco (REN)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida (release) | 03 (`03-despues.md`) | 04 | Tope |
|---|---|---|---|
| Armar la escena GPU de 20 000 tramos (`malla3d`, una corrida) | 311,2 ms | 307,1 ms | < 1 000 ms: cumple |
| Bytes por objeto | 2 215,4 | 2 215,4 | < 4 000: cumple |
| Escena GPU de 20 000 tramos | 42,7 MB | 42,7 MB, sin aviso | presupuesto 512 MB: cumple |
| `Scene::build`, 8 000 accesorios | 134,8–167,8 ms | 132,1 ms | < 1 000 ms: cumple |
| `RejillaSeleccion::nueva`, 8 000 accesorios | 14,7–16,1 ms | 16,1 ms | < 100 ms: cumple |

`3 passed; 0 failed; 5 ignored`. Las redes del banco son tramos rectos: no tienen vértices que giren,
así que no miden el coste de la rótula (24 triángulos por quiebre en el nivel simple, 120 en el
cercano, armado bajo demanda). Sin medir en una red con muchos quiebres.

## Capturas (CA-08, parte del quiebre)
```
redes proyecto cadena --salida <dir>\cadena.redes
$env:REDES_PROJECT = "<dir>\cadena.redes"
redes-app --snap out\respaldo-visual\04-tb003-quiebre.png --scene validar --objeto TB-003 --regla cambio_direccion --sin-terreno --distancia 3
redes-app --snap out\respaldo-visual\04-tb003-quiebre-perfil.png --scene validar --objeto TB-003 --regla cambio_direccion --sin-terreno --distancia 3 --vista perfil
```
Cada una con su `.commit` (`fa0c07ec…`), vista GPU. El anillo marca el primer hallazgo
`cambio_direccion` de TB-003 (no evaluable: sin catálogo), que cae en un vértice que gira.

- `04-tb003-quiebre.png` (oblicua, «1403 malla»): el tubo azul DN 250 cruza la vista y cambia de
  pendiente en el anillo; la superficie sigue continua, sin muesca ni cuña abierta en el quiebre.
- `04-tb003-quiebre-perfil.png` (perfil, «2174 malla»): de costado se ve el cambio de pendiente en el
  anillo; la generatriz superior pasa de un tramo al otro redondeada, sin el hueco del inglete.

El giro de TB-003 en esos vértices es pequeño (sigue el terreno): el inglete de antes también era
poco visible a 3 m. Pendiente: aprobación de Jonnathan.

## Mutaciones (`scripts/mutar.ps1 -Solo`, una por una)
Nuevas: `rotula-en-vertices-rectos` (umbral quitado), `rotula-en-el-nivel-lejano`,
`rotula-del-dn-en-el-pintor` (DN en vez del diámetro exterior), `rotula-de-otro-diametro-en-la-escena`,
`pintor-sin-rotula` y `escena-sin-rotula`. Las seis detectadas, cero sobrevivientes.
Reapuntada: `accesorio-respaldo-recorta-en-el-centro` (del 03), cuyo patrón dejó de aplicar en la
tercera pasada del 03 (`e6370e4f`, la línea `.filter(|&mouth| …)` en medio): detectada.
`tubo-sin-inclinar` sigue sin aplicar (patrón repetido en `scene3d.rs`, conocido, ajeno).

## Check
`scripts/check.ps1` (rápido) en verde en 15,7 min sobre el código de `fa0c07ec`.

## Segunda pasada (18/12, tras `evidencia/04-adversario.md`)

Decisión de Jonnathan del 18/12 tras ADV-04-01: la rótula va solo en el nivel cercano de la GPU
(nivel 2) y en el pintor; los niveles simple (1) y lejano (0) no la llevan. Esta sección sustituye lo
que arriba dice de la rótula en el nivel simple y en la exportación glTF.

### Qué cambia
- **ADV-04-01** · `PipeRun::mesh(lod)` añade la rótula solo con `lod >= NEAR_PIPE_LOD`. El nivel
  simple que se sube a la GPU y la exportación glTF (nivel 1) quedan sin rótula. `PipeRun` se parte
  en `pipe_mesh` (el tubo), `ball_joint` (la esfera cercana) y `ball_joint_box` (su caja).
- **Conteo cercano al cargar** · `Builder::count_near_cells` armaba en la CPU el nivel cercano de
  cada tramo recto, rótulas incluidas, solo para contar sus triángulos por celda. Eso no pesa en la
  GPU (la malla cercana se arma por celda cuando el plan la pide, ticket 01, y `requested_bytes` no
  la cuenta), pero sí en el tiempo de armado. Ahora una rótula cuya caja (más 1 mm) cae entera en
  una celda se cuenta sin armarla (120 triángulos y su caja); la que cruza un borde de celda se
  arma y se reparte triángulo a triángulo por centroide, como `near_mesh`.
- **ADV-04-02** · `ball_joint_vertices` salta los vértices repetidos (a menos de 1e-6 m del
  anterior, en el espacio) antes de medir el giro: `[a, b, b, c]` con 45° lleva una rótula, en la
  primera `b`, y un vértice repetido ya no da dos esferas.
- **ADV-04-04** · el pintor pone la rótula con el primero de los dos tramos del quiebre que sale como
  tubo: si el que llega sale como línea, la dibuja el que sale, en su inicio, si ese vértice está
  delante de la cámara.
- **ADV-04-03** · sin arreglar (anterior al ticket); corregida arriba la frase de «tramos dibujados
  como línea»: vale para el pintor, no para la GPU.
- **ADV-04-05** (NaN) · fuera; sin cambio de comportamiento.

### Pruebas vistas en rojo antes del código
- `a_repeated_vertex_gets_one_ball_joint` (`pipe_layout`): `[a, b, b, c]` daba `[]` en vez de `[1]`.
- `the_painter_caps_a_turn_reached_by_a_stretch_drawn_as_a_line` (`view`): TB-003 con un tramo de
  300 m que llega al quiebre y otro de 6 m que sale, cámara a 3 m del vértice; con azimut 30° se
  pintaban 0 de 120 triángulos de la rótula.
- `ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu`: ahora exige 0
  triángulos de rótula en el nivel simple; fallaba con 24 en el vértice 2.
- `banco_20k_tramos_quebrados_caben_en_la_gpu` (`banco`, nuevo): fallaba con 819,2 MB pedidos y el
  aviso «no se dibujan 98 de 272 mallas».

Pruebas nuevas en verde desde el principio: `a_ball_joint_across_two_cells_is_counted_where_it_is_built`
(`scene3d`: rótula entera en una celda y partida entre dos, contada como la arma `near_mesh`) y, en
`ca07_…`, que cada celda de la cadena cuenta al cargar los triángulos cercanos que arma, dentro de su
caja, y que a 3 m del primer quiebre de TB-003 el plan dibuja la celda en el nivel cercano con la
rótula (la distancia de la captura de CA-08).

Pruebas existentes que cambian (mismo ticket): `ca07_…` (nivel simple sin rótula, arriba);
`the_painter_caps_the_turn_of_a_pipe_with_its_ball_joint` pasa su cuerpo a un ayudante que comparte
con la prueba nueva, sin tocar su aserción.

### Huellas
El `.glb` vuelve a la huella del ticket 03 en los dos perfiles (`GLB_DEBUG` = `a21ec1aa…`,
`GLB_RELEASE` = `5a5d8b4a…`): la exportación dibuja el nivel de seis lados y la rótula ya no está en
él. `ca05_output_fingerprints_of_the_unbaked_chain` en verde en depuración y en release. El resto de
las huellas no cambia.

### Banco (REN)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```
Red nueva del banco: `comun::proyecto(20_000)` con cada tramo partido en 11 tramos rectos (10
vértices internos), a lo largo de su cuerda («recta») o con los vértices impares 0,2 m a un lado en
planta («quebrada»: gira cada vértice interno, unos 200 000 quiebres). Tope: la escena pide como
mucho 512 MB (el presupuesto `GPU_BUDGET`) y sin aviso, las dos; en release, la quebrada no tarda
más de 1,5 veces lo que la recta en armarse.

| Medida (release, una corrida de este banco) | Antes (`fa0c07ec`) | Después | Tope |
|---|---|---|---|
| Armado, red recta (mediana de 3) | 2 282,4 ms | 2 254,5 ms | — |
| Armado, red quebrada (mediana de 3) | 7 258,7 ms | 2 374,4 ms | ≤ 1,5 × la recta: cumple (×1,05) |
| GPU pedida, red recta | 303,8 MB | 303,8 MB | ≤ 512 MB: cumple |
| GPU pedida, red quebrada | 819,2 MB, «no se dibujan 98 de 272 mallas» | 349,8 MB, sin aviso | ≤ 512 MB: cumple |
| GPU subida, red quebrada | 510,3 MB | 349,8 MB | — |
| `near_mesh` de todas las celdas, red quebrada | 8 267,7 ms | 7 656,9 ms | — |

Las cifras de esta tabla son de este archivo (`evidencia/04-despues.md`, segunda pasada), de dos
corridas del banco de arriba sobre el código antes y después. Lo que queda de 349,8 frente a 303,8 MB
es el tubo de seis lados de la red quebrada (sus extremos no comparten vértices al girar), no la
rótula. `near_mesh` de todas las celdas sigue alto porque arma de cerca las 200 000 esferas a la vez;
la vista nunca lo hace: arma por plan un número acotado de triángulos (`NEAR_BUILD_TRIANGLES_PER_PLAN`,
ticket 01) y solo de las celdas cercanas.

Los topes del banco de 20 000 tramos rectos siguen igual que en la primera pasada: malla 3D en
305,7 ms, 2 215,4 B por objeto, 42,7 MB sin aviso; 8 000 accesorios en 129,9 ms y rejilla en
14,0 ms (esta misma corrida, `evidencia/04-despues.md`). El armado de la red de 11 tramos rectos por
tramo ya pasa de 1 000 ms sin rótula (11 veces más tramos que el banco); no es de este ticket.

### Capturas (CA-08, parte del quiebre)
Rehechas con los binarios release de `17360a5d` y las mismas órdenes de arriba; cada `.commit` dice
`17360a5d…`.
- `04-tb003-quiebre.png` (oblicua, «1403 malla»): el tubo azul DN 250 pasa por el anillo sin
  muesca ni cuña en el quiebre; la superficie sigue continua.
- `04-tb003-quiebre-perfil.png` (perfil, «2174 malla»): el cambio de pendiente en el anillo se ve
  redondeado en la generatriz superior, sin hueco de inglete.

Nivel cercano a 3 m: lo confirma la prueba `ca07_…` (a 3 m del primer quiebre de TB-003, con la
ventana de la app y el detalle de referencia, el plan dibuja esa celda en el nivel cercano y con la
rótula). La app no informa en la captura el nivel de cada celda, así que en el PNG mismo no lo
comprobé más allá de que no hay inglete. Pendiente: aprobación de Jonnathan.

### Mutaciones (`scripts/mutar.ps1 -Solo`, una por una)
Nuevas: `rotula-en-el-nivel-simple` (ADV-04-01), `rotula-de-la-pieza-en-el-nivel-lejano` (la esfera
de `parts::ball_joint` con caras a nivel 0), `rotula-doble-en-vertice-repetido` (ADV-04-02),
`rotula-contada-de-menos` y `rotula-en-dos-celdas-contada-en-una` (el conteo cercano al cargar),
`pintor-sin-rotula-tras-una-linea` (ADV-04-04).
Reapuntadas: `rotula-en-el-nivel-lejano` (ahora en `PipeRun::mesh`; su patrón de `parts.rs` pasa a
`rotula-de-la-pieza-en-el-nivel-lejano`), `rotula-en-vertices-rectos` y
`rotula-de-otro-diametro-en-la-escena` (código movido), y `pintor-sin-rotula`: su patrón de antes
(`t1 >= 1.0` → `t1 > 1.0`) sobrevivía porque, con ADV-04-04, el tramo siguiente dibuja la rótula;
ahora quita los vértices de rótula del pintor.
Las doce de la rótula detectadas, cero sobrevivientes.

### Check
`scripts/check.ps1` (rápido) en verde sobre el código de `17360a5d`; el banco quebrado en
depuración alarga el paso de pruebas del banco (sin verificar cuánto por separado).
