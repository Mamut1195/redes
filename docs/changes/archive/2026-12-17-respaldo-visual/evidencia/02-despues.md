# Ticket 02 · normales lisas: medida «después»

Fecha: 18/12/2026. Código: `2648786e` en `cambio/respaldo-visual` (binarios release de ese commit).

## Qué cambia
- `parts::Tri` gana `round: Option<RoundCorners>` (normal y color de cada esquina). Las paredes de
  revolución (`bar_sides` de `barra`/`barra_tapada`, `tronco`/`cilindro`, `tubo`, `tronco_excentrico`)
  la rellenan; las tapas, discos, anillos, cajas y caras de bridas y losas no (arista viva). El tubo
  estático solo en el nivel 2 (`tuberia_de_material`); el de tres y seis caras sigue facetado.
- `Tri::color` sigue siendo la luz de la cara, bit a bit la de antes: el pintor (`--cpu`) y el `.glb`
  leen eso y no cambian. El pintor rellena polígonos de un color (`screen::Prim::Poly`), así que sigue
  sombreando por cara; la GPU interpola la luz de cada esquina.
- `scene3d`: las piezas (`register`) y la malla cercana de las celdas (`near_mesh`) suben la normal y
  el color de cada esquina; la firma de prototipo incluye las normales de esquina. `Mesh` conserva su
  API; ningún módulo nuevo.

## Huellas (CA-05, CA-19)
`ca05_output_fingerprints_of_the_unbaked_chain` pasa sin tocar el snapshot ni `GLB_DEBUG` (corrida de
`scripts/check.ps1`, depuración). El `.glb` en release no se volvió a medir: sin verificar, aunque el
`.glb` escribe `Tri::color` y la normal de cara, que no cambian.

## Banco de 20 000 tramos (REN, CA-04)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida | 01, tercera versión (`01-despues.md`) | 02 | Tope |
|---|---|---|---|
| Armar la escena GPU (`malla3d`, una corrida) | 351,2 ms | 310,9 ms | < 1 000 ms: cumple |
| Bytes por objeto | 2 216,2 | 2 215,4 | < 4 000: cumple |
| Escena GPU | 42,7 MB | 42,7 MB, sin aviso | presupuesto 512 MB: cumple |
| Escena GPU de 5k tramos | 11,0 MB | 11,0 MB | — |

`2 passed; 0 failed; 5 ignored`. Los bytes bajan un poco: las paredes lisas de los pozos comparten
vértices entre caras vecinas (misma normal y color en la arista). El armado, una sola corrida, cae
dentro del ruido de la máquina que describe `01-despues.md`.

Sin medir en este ticket: el primer cuadro de `--snap --scene iso` con 20k tramos (en `iso` ninguna
celda arma su malla cercana) y el costo de armar la malla cercana al acercarse.

## Capturas (CA-03)
```
redes proyecto cadena --salida <dir>\cadena.redes
$env:REDES_PROJECT = "<dir>\cadena.redes"
redes-app --snap out\respaldo-visual\02-vl110-cerca-gpu.png --scene validar --objeto VL-110 --sin-terreno --distancia 2.5
redes-app --cpu --snap out\respaldo-visual\02-vl110-cerca-cpu.png --scene validar --objeto VL-110 --sin-terreno --distancia 2.5
```
Cada una con su `.commit` (`2648786e…`). GPU: NVIDIA GeForce RTX 3060 Laptop (Dx12).

- GPU (`02-vl110-cerca-gpu.png`, «624 malla»): el tubo de TB-110/TB-111 se ve como un cilindro con
  el brillo continuo a lo largo, sin las bandas de las doce caras que se ven en
  `01-vl110-cerca-gpu.png`; el cuerpo y las bridas de VL-110 también se ven lisos y las caras de las
  bridas conservan su arista. En el encuadre a 2,5 m no cae ninguna junta (van cada 6 m en PVC).
- CPU (`02-vl110-cerca-cpu.png`, «228 malla»): el mismo tubo y la misma válvula, sombreados por cara
  (bandas longitudinales), con la válvula en el tinte de selección del pintor.
- GPU a 12 m (`02-vl110-junta-12m-gpu.png`, `--distancia 12`, «624 malla», binarios release de
  `2648786e`, sin cambios de `src/` hasta su `.commit`): tres juntas de TB-110/TB-111 se ven como
  collares con su arista viva, y el tubo entre ellas sigue liso, con el brillo continuo a lo largo.

Pendiente: aprobación de Jonnathan.

## Pruebas y mutaciones
- `ca02_the_near_pipe_wall_is_lit_radially_and_its_joints_flat` y
  `ca02_the_round_fallback_pieces_are_lit_radially_and_their_caps_flat` (`tests/respaldo_visual.rs`),
  vistas en rojo antes del código: pared del tubo a 15,32° de su radio y pared de TQ-002 a 10,00°.
- TQ-001, el tanque de contacto que nombra la spec, es en la cadena sin hornear una cámara
  rectangular (`closed_chamber`, 70 triángulos): no tiene pared redonda. La prueba mira la pared
  redonda de TQ-002 y comprueba que TQ-001 conserva la normal de cara en todas sus esquinas.
- `scripts/mutar.ps1 -Solo` con `pared-de-tubo-cercano-facetada`, `tapa-de-barra-con-normal-radial` y
  `escena-sin-normal-por-esquina`: las tres detectadas.
- H2 del adversario: las dos pruebas exigen además que la normal de cada esquina mire al lado de su
  cara (producto escalar > 0), y que PZ-301 tenga esquinas de pared interior. Rojo visto con la
  mutación `pared-interior-iluminada-por-dentro` aplicada a mano (PZ-301: 192 esquinas interiores
  iluminadas por dentro); `scripts/mutar.ps1 -Solo pared-interior-iluminada-por-dentro`: detectada.
- `scripts/check.ps1` (rápido) en verde: 13,0 min.
