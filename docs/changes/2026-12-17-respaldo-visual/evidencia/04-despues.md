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
  (`blender_scene` llama a `tuberia_de_material`, que no cambió) y tramos dibujados como línea.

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
