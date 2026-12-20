# Ticket 04 · rótula en los quiebres: adversario corto

Fecha: 18/12/2026. Código revisado: `fa0c07ec` (diff `1cb1d08f..fa0c07ec`), rama `cambio/respaldo-visual`.
Revisor de solo lectura. Las sondas se corrieron con una prueba temporal
(`crates/redes-core/tests/adv04_tmp.rs`, borrada al terminar); las reproducciones de abajo bastan
para rehacerlas.

## Hallazgos

### ADV-04-01 · bloquea · una red con quiebres no cabe en la GPU por las rótulas (REN)

El banco del implementador solo tiene tramos rectos y no mide la rótula (lo dice `04-despues.md`).
Reproducción: `comun::proyecto(20_000)` y a cada tramo su trazado partido en 11 tramos rectos
(10 vértices internos), en dos versiones con los mismos vértices: colineales, o con los impares
desplazados 0,2 m en planta (giro de unos 7,6° en cada vértice, 200 990 rótulas). Luego
`Scene::build(&p, Layers::default(), &[], …, GPU_BUDGET)` tres veces en release y `near_mesh` de
todas las celdas.

| Medida (release, 20 000 tramos × 11 tramos rectos) | Sin giro (0 rótulas) | Con giro (200 990 rótulas) |
|---|---|---|
| `Scene::build`, mediana de 3 | 2 261,3 ms | 7 362,2 ms |
| GPU pedida | 318,5 MB, sin aviso | 859,0 MB, «no se dibujan 98 de 272 mallas» |
| GPU subida | 318,5 MB | 535,1 MB |
| `near_mesh` de las 256 celdas | 1 336,0 ms (peor celda 8,5 ms) | 7 908,9 ms (peor celda 37,4 ms) |
| Pintor (`escena_ms`, vista completa) | 22,0 ms | 21,0 ms |

Todas las cifras de esta tabla salen de esta corrida, en este archivo (`evidencia/04-adversario.md`).
Con el mismo número de vértices, las rótulas solas hacen que la escena pase del presupuesto de 512 MB
y que deje de dibujar 98 de sus 272 mallas: parte de la red desaparece de la vista 3D. Cada rótula
pide unos 2,7 kB de GPU ((859,0 − 318,5) MB / 200 990), más que el tramo de tubo de seis lados que tapa
(unos 1,4 kB por tramo recto). El tiempo de armado se multiplica por 3,3, según esta misma tabla de
`evidencia/04-adversario.md`. Ojo: el armado sin giro ya pasa el tope de 1 000 ms porque hay 11 veces
más tramos rectos que en el banco; eso no es de este ticket. El exceso de memoria y de tiempo que
viene de la rótula sí lo es.

La densidad no es rara: TB-003 tiene 9 rótulas en 12 tramos rectos, porque sigue el terreno.

Dónde: `gltf::PipeRun::mesh` añade `parts::ball_joint` a todos los niveles mayores que 0: al nivel
simple (24 triángulos planos, lo que se sube a la GPU) y, en `Builder::count_near_cells`, al nivel
cercano de cada tramo recto, que se arma y se cuenta al cargar. A distancia de nivel simple, un giro
de pocos grados deja un inglete de milímetros (DN 250 a 7,6°: unos 17 mm, sin verificar en pantalla)
que no se ve. Propuesta: rótula solo en el nivel cercano, o en el simple solo por encima de un
ángulo; y añadir al banco una red con quiebres, con tope de memoria.

### ADV-04-02 · observación · vértice repetido: la rótula sale doble o no sale, según el signo del cero

`pipe_layout::ball_joint_vertices` no quita los vértices repetidos, y `routing::angle_between` con un
lado nulo da `atan2(0, ±0)`: 0° si el producto escalar es `+0` y 180° si es `−0`.
- Eje sintético `[a, b, b, c]` con giro de 45° en `b` (UTM): rótulas `[]`. Falta la rótula.
- En la cadena, TB-003 con su vértice 2 repetido en `path` (`path.insert(2, path[2])`): rótulas en
  2 **y** 3 (dos esferas en el mismo punto, 240 triángulos cercanos donde va 120).
- La regla no cambia (10 giros antes y después), porque `routing::turns` sí limpia con
  `distinct_points`. La rótula y `cambio_direccion` dejan de usar el mismo «sigue recto» en esos
  vértices, aunque compartan el umbral.

Dónde: `crates/redes-core/src/pipe_layout.rs` (`ball_joint_vertices`). Propuesta: saltar los lados
nulos como hace `distinct_points`, y una prueba con un vértice repetido.

### ADV-04-03 · observación · la GPU dibuja rótulas en los tramos que el pintor dibuja como línea

`04-despues.md` dice que los tramos dibujados como línea no llevan rótula. Es cierto en el pintor
(`sin_dato` → línea), no en la GPU: `gltf::static_links` no filtra `drawn_as_line()`, así que
`runs_of` les da tubo **y** rótulas. Reproducción en TB-003 de la cadena (9 rótulas):

| Caso | `drawn_as_line` | Diámetro exterior dibujado | Triángulos de rótula simple / cercano |
|---|---|---|---|
| `height_reference = None` | sí | 0,2622 m | 216 / 1 080 |
| sin DN (`d_mm = 0`, sin `diametro_interior`, `sin_dato` += `diametro_nominal`) | sí | 0,0122 m (inventado: 2 × espesor) | 216 / 1 080 |
| sin cotas (`sin_dato` += `cota_solera`) | sí | 0,2622 m | 216 / 1 080 |

Que la GPU dibuje esos tramos como tubo es anterior a este ticket (no está en el diff), pero choca con
F12-03 («nunca un tubo de un diámetro inventado»); la rótula se suma a eso. Dónde:
`crates/redes-core/src/gltf.rs` (`static_links`, `runs_of`). Propuesta: anotarlo como hallazgo aparte
(paridad pintor/GPU de los tramos sin dato) y corregir la frase de `04-despues.md`.

### ADV-04-04 · observación · el pintor solo pone la rótula al tramo recto que llega al vértice

`view::dibujar_tramo` pega la rótula al tramo recto `i` (el que termina en el vértice). Si ese tramo
sale como línea (largo y lejos en promedio) y el siguiente sale como tubo, el pintor no dibuja la
rótula, aunque la GPU sí.
Reproducción: TB-003 con `path = [inicio, inicio + 300 m en x, +6 m a 30°, +6 m en x]`, cámara a 3 m
del vértice 1 (742 × 714, elevación 30°). Con azimut 30° y 300°: 0 de 120 triángulos de rótula
pintados (una línea y 24 polígonos). Con 120° y 210°: 120 de 120. En el vértice 2, con tramos
cortos a ambos lados, 120 de 120 en las cuatro vistas.
Dónde: `crates/redes-core/src/view.rs` (bucle de `dibujar_tramo`, `ball_joint_at_end && t1 >= 1.0`).
Propuesta: poner la rótula con el primer tramo dibujado como tubo de los dos que tocan el vértice.

### ADV-04-05 · observación · una cota NaN en el eje da una rótula NaN

`runs_straight(NaN)` es `false`: un eje con un vértice de `z = NaN` da rótula en ese vértice (prueba:
`[a, (b.x, b.y, NaN), c]` → `[1]`), con todas sus esquinas NaN. El tubo de ese vértice ya era NaN, así
que no empeora mucho; anoto que la mutación `rotula-en-vertices-rectos` usa `is_finite` y que ninguna
prueba fija qué pasa con un ángulo NaN. Dónde: `routing::runs_straight`.

## Qué aguantó

- **Umbral**: 0,5° exactos sin rótula y 0,51° con rótula, en planta, en perfil y mixto (0,4° + 0,4°
  → unos 0,57° en el espacio: con rótula; 0,3° + 0,3°: sin rótula), en coordenadas UTM
  (712 345, 9 876 543), UTM más lejanas (999 999,9; 10 000 000; z 4 500) y pequeñas (0, 0, 0), con
  lados de 8 m, 0,5 m, 0,05 m y 0,01 m: siempre `[2, 4, 5]`, lo esperado.
- **Regla y rótula sobre TB-003**: `turns` da 10 giros; 9 son los vértices internos con rótula
  (`[2..8, 10, 11]`) y el décimo es VL-001 (accesorio entre TB-003 y TB-004). Los vértices 1 y 9 no
  giran en ninguna de las dos.
- **Niveles**: en cada una de las 9 rótulas de TB-003, 0 triángulos en el nivel lejano, 24 en el
  simple y 120 en el cercano. Los triángulos cercanos de todas las celdas suman 33 746, la misma cifra
  de `04-despues.md`: la rótula partida entre celdas no se pierde ni sale dos veces
  (`count_near_cells` y `near_mesh` reparten por el mismo centroide).
- **Normales**: con normal calculada desde posiciones `f32` (como `gltf::normal_de`), ninguna cara
  mira hacia dentro ni sale degenerada, en los niveles 1 y 2, con diámetros de 0,016, 0,026, 0,268 y
  1,2 m, centradas en (0, 0, 0), (4 000, −3 000, 2 510) y (30 000, −30 000, 4 800).
- **Tramo de dos vértices, un vértice y eje vacío**: sin rótula. **Giro de 180°**: con rótula.
  **Montante dentro de un tramo** (mismo punto en planta, otra cota): rótula en los dos vértices.
- **Tramo horneado**: `ca07_a_pipe_laid_with_a_baked_segment_has_no_ball_joint` en verde. El
  segmento horneado es de todo el tramo (`PipePieces::by_link`), así que no hay tramo «medio
  horneado». En el pintor, un tramo horneado que no se ve como tubo cae al bucle paramétrico, pero ahí
  todos sus tramos rectos salen como línea y no ponen rótula.
- **Mutaciones** (`scripts/mutar.ps1 -Solo`): `rotula-en-vertices-rectos`, `escena-sin-rotula` y
  `pintor-sin-rotula`, las tres detectadas.
- **Arquitectura**: `module_layers` (2) y `facade_only` (5) en verde; `respaldo_visual` (15) en verde,
  con `ca05_output_fingerprints_of_the_unbaked_chain`, que incluye `validar` de la cadena.
- **Pintor en la vista completa**: la rótula no cambia su coste en la red con quiebres (22,0 frente a
  21,0 ms, según la tabla de ADV-04-01 en `evidencia/04-adversario.md`), porque de lejos todo sale como
  línea.

## Qué no pude probar

- Capturas y aprobación visual de CA-08: no abrí la app ni miré PNG.
- El presupuesto en una GPU real: lo medí solo en `Scene` (bytes pedidos y subidos, aviso), sin la app.
- Si la regla `cambio_direccion` cambia en otros fixtures, fuera de la cadena: solo corrí la huella de
  la cadena (CA-05). No busqué giros entre 0,5° y 0,500001° en el resto.
- Un vértice interno pegado a un extremo recortado en la boca (ticket 03): no lo probé.
  `trimmed_end` mueve el extremo sobre su propio lado, así que el ángulo del vértice 1 no cambia
  (leído en el código, sin verificar con una prueba).
- Las huellas del `.glb` y `redes exportar blender`: no las recalculé; me fié de `ca05` en verde.
