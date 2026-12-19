# Ticket 09 · formas del respaldo (codo curvo y junta en anillo): medida «después»

Fecha: 18/12/2026. Código: `b4ba476d`, `d670f4d6` y `450274ec` en `cambio/respaldo-visual`
(binarios release de `450274ec`).

## Qué cambia
- **Codo curvo (CA-21).** La rama `"codo"` de `parts::accesorio` deja las dos `barra_tapada` y dibuja
  `parts::bend_body`: un tubo del radio del cuerpo (el de la pata del 03) barrido desde la boca de la
  primera pata hasta su punto de tangencia, por el arco del eje hasta el punto de tangencia de la
  segunda pata y hasta su boca. Tres partes, como la receta `build_elbow`: embocadura, cuerpo curvo,
  embocadura. Pared con normal por esquina (radial al arco, `round_tri`) en todos los niveles, como
  las demás paredes de revolución de las piezas (02); cada boca con su cara plana (arista viva).
- **Disposición del codo: una sola función.** `parts::bend_layout(dn, ángulo entre patas, radio
  declarado)` da el radio dibujado, la tangente (radio × tan(desviación/2)) y la boca (tangente +
  embocadura). La usan el cuerpo (`bend_body`) y el recorte (`fitting_leg_m`, que lee
  `piece_inputs::fallback_fitting_mouth_m` y de ahí `pipe_layout`), así que la boca y el fin del tubo
  no se separan. `fitting_leg_m` y `accesorio` reciben el ángulo y el radio declarado.
- **Radio.** `radio_curvatura` del nodo (`piece_inputs::declared_bend_radius_m`, solo en un codo)
  cuando es un número positivo y finito; si no, la proporción de la receta del codo
  (`build_elbow.receta.json`: `bend_radius_dn` 1,0, `socket_length_dn` 0,6, `max_arm_dn` 3,0, todas
  «forma, sin fuente»). Si la tangente pasaría de 3 DN (radio enorme o casi vuelta en U), el arco se
  aprieta a esa tangente, como hace la receta. Nada de esto es dato: lo dicen las notas.
- **Notas (`fallback_drawing_notes`).** Un codo dibujado (no símbolo, no bridado) cuyo radio no es el
  declarado dice uno de: «radio de curvatura de dibujo 0.11 m (1 DN): sin radio de curvatura
  declarado», «… (1 DN): el declarado no es un número positivo» o «radio de curvatura de dibujo
  0.33 m: el declarado (5.00 m) alargaría cada brazo más de 3 DN». En la cadena AX-001 y AX-003
  declaran 0,16 m: sin nota nueva, y la huella de `validar` no cambia.
- **Junta en anillo (CA-22).** `parts::tuberia_de_material` dibuja cada junta (nivel 2, cada
  `separacion_juntas`) como `barra_tapada` coaxial con el tubo: radio `JOINT_OVER_PIPE` (1,12) × el
  radio exterior, largo `JOINT_LENGTH_OVER_PIPE` (0,6) × el diámetro exterior, 12 caras lisas y dos
  tapas planas. Proporciones de dibujo, no dato. El anillo se arma una vez por tramo recto y se
  traslada a cada junta (`Mesh::extend_moved`).
- **Blender sin cambio.** `redes exportar blender` (`blender_scene::fallback_link`) llama a
  `parts::tuberia_con_juntas_de_caja`, el tubo de antes con la caja alineada con el mundo (la spec
  deja la exportación a Blender fuera de alcance: «sin rótulas ni anillos»). Ninguna receta cambió:
  nada que rehornear.
- Ningún módulo nuevo; ninguna firma de la fachada cambió (`api` no reexporta `accesorio` ni
  `fitting_leg_m`).

## Triángulos por pieza (cuenta del código, nivel cercano 2 y simple 1)
| Pieza | Antes | Después |
|---|---|---|
| Junta de tubo, nivel 2 | 10 (caja de 5 caras) | 48 (12 caras × 2 + 2 tapas de 12) |
| Codo de 90°, nivel 2 (12 caras, arco cada 15°) | 96 (dos barras tapadas) | 216 (8 bandas × 24 + 2 bocas de 12) |
| Codo de 90°, nivel 1 (8 caras, arco cada 30°) | 64 | 96 |

## Pruebas (TDD)
Vistas en rojo antes del código:
- `parts::tests::ca22_a_joint_is_a_ring_coaxial_with_its_pipe` (tubo a nivel, con pendiente y
  oblicuo, vertical y DN chico): «the wall of a ring is lit round» (la caja no tiene pared redonda).
- `parts::tests::ca21_a_bend_is_a_torus_sector_between_its_mouths` (45°, 90°, 135°, 22,5°, con y sin
  radio): «90° radius Some(0.16): 0 triangles on the torus».
- `parts::tests::a_bend_radius_that_cannot_be_drawn_never_breaks_the_bend` (FIA: radio 0, negativo,
  NaN, ±∞, 1e6, 1e30; patas a 0°, 0,5°, 180°, 179,9°, −30°, 200°; niveles 0, 1 y 2): con las firmas
  nuevas y el codo viejo, «-30° None lod 0: reaches 0.3537 m, mouth 0.3520 m». En la primera versión
  del cuerpo curvo también falló, por un signo del espejo («-30° None lod 0: reaches 0.7029 m, mouth
  0.5760 m»), arreglado.
- `a_bend_says_the_radius_it_is_drawn_with_when_it_is_not_its_own` (`piezas_de_respaldo`): C1 sin
  radio daba `[]`.
- `ca21_the_bend_ax001_is_a_torus_sector_of_its_bend_radius` (`respaldo_visual`, cadena sin hornear):
  escrita después del código; vista en rojo devolviendo a mano la rama `"codo"` a las dos barras:
  «0 triangles of AX-001 on its torus». Mide sobre `view::pieza_con_detalle(…, 2)`: ≥ 144 triángulos
  en el toro del radio declarado (0,16 m), normales radiales al arco (± 1°), arco de 90° (± 0,5°),
  bocas a 0,256 m de la esquina (tangente 0,16 + embocadura 0,096) como dice `fitting_leg_m`, y
  ningún vértice de TB-201 ni TB-202 dentro del cuerpo curvo.

En verde desde el principio: `a_bend_of_any_angle_draws_its_pipes_to_its_curved_mouths` (45°, 90° y
135°, con y sin radio, a izquierda y derecha, en cuatro rumbos: cada tubo se recorta en la boca que da
`fitting_leg_m` y toca el cuerpo).

AX-001 declara 0,16 m, que es justo 1 DN, la proporción: en la cadena el radio declarado y la
proporción dibujan igual. Por eso la mutación «el codo ignora `radio_curvatura`» se detecta con la
prueba de `parts` (45° con 0,4 m), no con la de AX-001.

## Pruebas existentes que cambian
- `ca02_the_near_pipe_wall_is_lit_radially_and_its_joints_flat` (`respaldo_visual`, listada en la
  spec): la pared del anillo es redonda y caía en el grupo «junta plana» («a joint corner is lit
  15.25° off its face»). Ahora la pared del anillo se clasifica aparte (radio 1,12 × el del tubo,
  dentro de su tramo) y se le exige la normal radial (± 1°); el resto de triángulos planos debe ser
  cara de anillo perpendicular al eje de su tramo (± 1°). Así comprueba también CA-22 en el nivel
  cercano de la GPU sobre la cadena. Las demás aserciones no cambian.
- `a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes` (`piezas_de_respaldo`, **no
  listada en la spec**): exigía que todo vértice a más de 0,2 m del centro estuviera a menos de 20° de
  una pata. El codo curvo de DN 110 a 45° tiene la boca a 0,112 m (tangente 0,046 + embocadura 0,066)
  y el borde de su boca queda a 29,6° de la pata. Pasa a comprobar que el centro de cada boca (los
  vértices donde la malla llega más lejos en esa dirección) está a menos de 0,5° de 180° y 45° (y de
  180° y −45° en espejo): la misma intención, más estricta en el ángulo. Ver Dudas 1.
- `every_pipe_touches_its_fitting` (ayudante del 03) exige un cuerpo por partes: el codo se dibuja
  en tres partes y el ayudante no cambió.

No cambió ningún conteo de `scene3d.rs` ni las demás de `respaldo_visual.rs`; `las_juntas_dependen_del_material`
sigue en verde sin tocarla.

## Huellas (CA-19)
Solo cambia el `.glb`, y solo por CA-21: la exportación dibuja los tubos en el nivel 1, que no tiene
juntas, así que el anillo de CA-22 no la mueve; los codos AX-001 y AX-003 son curvos y sus tubos se
recortan en bocas más cercanas (0,256 m en vez de 0,352 m). `GLB_DEBUG` = `726a16e7…` (resembrado en
`b4ba476d`) y `GLB_RELEASE` = `54e80a7c…` (en `450274ec`);
`ca05_output_fingerprints_of_the_unbaked_chain` en verde en depuración y en release. El snapshot
`huellas_salidas` (cantidades, despiece, DXF, GeoJSON, perfiles, `validar`, `proyecto info`, journal)
no cambia.

## Banco (REN)
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```
Dos corridas seguidas sobre `5ac599f2` (antes) y dos sobre el código de `d670f4d6` (después), en la
misma sesión de la máquina; una primera corrida «antes» de la mañana dio cifras parecidas (malla 3D
314,5 ms). Cifras de este archivo (`evidencia/09-despues.md`).

| Medida (release) | Antes (`5ac599f2`) | Después | Tope |
|---|---|---|---|
| Armar la escena GPU de 20 000 tramos (`malla3d`) | 306,4 / 308,0 ms | 389,0 / 395,1 ms | < 1 000 ms: cumple |
| Bytes por objeto | 2 215,4 | 2 215,4 | < 4 000: cumple |
| Escena GPU de 20 000 tramos | 42,7 MB | 42,7 MB, sin aviso | 512 MB: cumple |
| 20 000 × 11 tramos, recta: armado | 2 238,3 / 2 231,8 ms | 2 761,2 / 2 729,3 ms | — |
| 20 000 × 11 tramos, quebrada: armado | 2 366,0 / 2 337,7 ms | 2 821,3 / 2 847,5 ms | ≤ 1,5 × la recta: cumple (×1,03) |
| GPU pedida, recta / quebrada | 303,8 / 349,8 MB | 303,8 / 349,8 MB, sin aviso | ≤ 512 MB: cumple |
| `Scene::build`, 8 000 accesorios | 123,5 / 123,2 ms | 144,1 / 142,8 ms | < 1 000 ms: cumple |
| `RejillaSeleccion::nueva`, 8 000 accesorios | 14,9 / 13,8 ms | 12,5 / 13,4 ms | < 100 ms: cumple |

`4 passed; 0 failed; 5 ignored` en las cuatro corridas. La subida viene de la junta: la escena arma
al cargar el nivel cercano de cada tramo para contar sus triángulos por celda
(`Builder::count_near_cells`, ticket 01), y cada junta pasa de 10 a 48 triángulos. La memoria de la
GPU no cambia: la malla cercana no se sube al cargar. La primera versión, que armaba cada anillo con su
trigonometría, daba 533,1 / 524,0 / 526,0 ms de malla 3D (corridas de este ticket,
`evidencia/09-despues.md`); armar el anillo una vez por tramo recto la bajó a la tabla. Los bancos no tienen codos: el coste del codo curvo (216 triángulos de cerca en vez
de 96) no está medido en una red con muchos.

## Capturas (CA-23)
```
redes proyecto cadena --salida <dir>\cadena.redes
$env:REDES_PROJECT = "<dir>\cadena.redes"
redes-app --snap out\respaldo-visual\09-ax001-iso.png --scene validar --objeto AX-001 --sin-terreno --distancia 3
redes-app --snap out\respaldo-visual\09-vl110-junta-12m-gpu.png --scene validar --objeto VL-110 --sin-terreno --distancia 12
```
Cada una con su `.commit` (`450274ec…`), vista GPU (NVIDIA GeForce RTX 3060 Laptop, Dx12). Reemplazan
a `03-ax001-iso.png` y `02-vl110-junta-12m-gpu.png`, que siguen en la carpeta con las formas viejas.

- `09-ax001-iso.png` («2772 malla»): el codo crema se ve curvo, un cuarto de toro liso entre sus dos
  embocaduras; TB-201 y TB-202 llegan a sus bocas y se cortan ahí, sin tubo asomando por el cuerpo.
- `09-vl110-junta-12m-gpu.png` («1788 malla»): las juntas de TB-110/TB-111 se ven, ampliando la
  imagen, como collares cortos coaxiales con el tubo, con su arista viva y el tubo liso entre ellas.
  A 12 m son pequeñas en el encuadre completo (el anillo es más corto a lo largo del tubo que la caja
  de antes, 0,6 × DE frente a 1,25 × DE de alto).

Pendiente: aprobación de Jonnathan.

## Mutaciones (`scripts/mutar.ps1 -Solo`, una por una)
Nuevas, las cinco detectadas (cero sobrevivientes):
- `junta-de-respaldo-vuelve-a-caja` (la junta vuelve a la caja alineada con el mundo): por
  `ca22_a_joint_is_a_ring_coaxial_with_its_pipe`.
- `anillo-de-junta-no-orientado` (el anillo queda vertical): por la misma.
- `codo-ignora-radio-curvatura` (siempre 1 DN): por `ca21_a_bend_is_a_torus_sector_between_its_mouths`.
- `boca-del-codo-fuera-de-la-funcion-compartida` (el cuerpo pone su boca a tangente + 0,05 m y no en
  `layout.mouth_m`): por `ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend`.
- `pared-del-codo-facetada` (la pared del codo con la normal de su cara): por
  `ca21_a_bend_is_a_torus_sector_between_its_mouths`.

`accesorio-sin-dato-recorta` (del 03) dejó de ser única porque la nota del radio repetía su condición;
reescrita la condición de la nota, vuelve a aplicar y la detecta
`a_fitting_drawn_as_the_sin_dato_symbol_keeps_its_pipes_at_its_centre`. `mutar.ps1 -Comprobar`: solo
quedan sin aplicar `tubo-sin-inclinar` (conocida, ajena) y `celda-cercana-armada-al-cargar`, que ya
no aplicaba en `5ac599f2` (ningún cambio de este ticket en `scene3d.rs`).

## Check
`scripts/check.ps1` (rápido) en verde sobre el árbol del commit de esta evidencia: formato, documentos
(16 problemas, todos de la línea base), registro de hallazgos, clippy sin errores en los tres crates y
pruebas de redes-core, redes-cli y redes-app sin fallos (duración: sin verificar fuera del registro
local). `python tools/fabrica/documentos.py mediciones`: «documentos en orden».

## Dudas
1. `a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes` no estaba en «Tests existentes
   que cambian» y cambió (arriba). Recomiendo añadirla a esa lista de la spec: su intención (las
   patas del codo a 45° van a lo largo de sus tubos, también en espejo) se conserva más estricta.
2. Radio declarado menor que el radio del cuerpo (p. ej. 0,02 m en DN 160): el toro se dibuja con ese
   radio y se cruza sobre sí mismo cerca de la esquina; no hay pánico ni vértices no finitos, pero se
   ve mal. No lo corregí: sería cambiar un dato declarado. Recomiendo dejarlo así y que `validar` lo
   señale si se quiere, fuera de este ticket.
3. Tope de 3 DN por brazo: lo tomé de la receta del codo (`max_arm_dn`) para el radio enorme y la
   vuelta en U, con nota. Es una regla de forma ya existente en el proyecto, no nueva; queda a la
   vista de Jonnathan por si prefiere otra.
4. Un tubo que no va a lo largo de ninguna pata sigue llegando al centro (la esquina, regla H1 del
   03). Con el codo curvo la esquina queda fuera del tubo cuando la desviación es grande: a
   radio × (1/cos(δ/2) − 1) del arco, 0,41 × radio a 90° y 1,61 × radio a 135°. Pasa solo cuando el
   ángulo declarado no es el de los tubos (D45, ya es una discrepancia). Sin cambiar en este ticket.
