# Ticket 09 · formas del respaldo: adversario corto

Fecha: 18/12/2026. Código revisado: `c6267432` (HEAD `d0324889`, rama `cambio/respaldo-visual`),
diff `5ac599f2..c6267432`. Solo lectura: las sondas fueron una prueba temporal
(`crates/redes-core/tests/zz_adv09.rs`, copia de `piezas_de_respaldo.rs` con seis pruebas `adv09_*`
añadidas), corrida en release y borrada al terminar. Toda cifra de tiempo de este archivo sale de esas
corridas (`evidencia/09-adversario.md`) en esta máquina; no son medianas de varias sesiones.

## Hallazgos

### ADV-09-01 · bloqueante (o decisión de Jonnathan que cambie la FIA) · el tubo que no sigue ninguna pata ya no termina dentro del cuerpo
La FIA de la spec dice que el tubo que no va a lo largo de ninguna pata (más de 4°, D45) llega al
centro «dentro del cuerpo». Con el codo curvo la esquina (el centro del nodo) queda fuera del toro
cuando radio × (1/cos(δ/2) − 1) pasa del radio del cuerpo (1,15 × el radio exterior del tubo). Medido
con la distancia real a los triángulos (DN 110, codo de respaldo, tubos a nivel):

| Codo declarado | Giro de los tubos | `radio_curvatura` | Fin del tubo desviado a la superficie del codo | ¿Lo toca su eje a menos de su radio (0,055 m)? |
|---|---|---|---|---|
| 90° | 45° | — | 0,026 m (dentro: a 0,046 m del eje curvo, cuerpo de 0,063 m) | sí |
| 90° | 60° | 0,30 m | 0,052 m, fuera | sí, el extremo asoma fuera del codo |
| 90° | 135° | 0,33 m | 0,064 m, fuera | desde 0,01 m del extremo: asoma |
| 135° | 90° | — | 0,107 m, fuera | **no** en el primer metro: hueco de unos 0,05 m entre tubo y codo |

Reproducción: un `comun.accesorio` `codo` DN 110 con `angulo` 135 en (0, 0), un tubo desde (−10, 0)
y otro hacia (0, 10); se mide `pipe_layout::drawn_axis` del segundo contra `view::pieza_con_detalle(…, 2)`.
Código: `piece_inputs::fallback_fitting_mouth_m` (devuelve `None` y `pipe_layout::fallback_wall_offset`
deja 0) frente a `parts::bend_body`, que ya no pasa por la esquina. El implementador lo anota como
Duda 4 y no lo cambia; contradice el texto de la FIA y la prueba que debía verlo no lo ve (ADV-09-02).
Solo pasa cuando el ángulo declarado no es el de los tubos, que `validar` ya señala, pero el hueco se
ve en la vista.

### ADV-09-02 · observación · el ayudante «el tubo toca su cuerpo» da falso dentro con el codo curvo
`every_pipe_touches_its_fitting` usa `distance_to_body` (`tests/piezas_de_respaldo.rs`), que tiene un
punto por «dentro» de una parte si queda del lado del centroide de cada uno de sus triángulos: vale
para partes convexas (barras, bocas), no para el sector de toro. En los cuatro casos de ADV-09-01 el
ayudante da 0,0000 m (dentro), incluido el de 135°, cuyo extremo está a 0,107 m del codo. Hoy las
pruebas del 09 lo usan con tubos que terminan en las bocas (parte recta, convexa), así que sus
conclusiones se sostienen, pero el ayudante no detectaría un hueco junto al cuerpo curvo.

### ADV-09-03 · bloqueante de documento · `redes exportar blender` sí cambia: lleva el codo curvo
El ticket dice «Lo ven la GPU, el pintor, la selección (D153) y la exportación glTF; `redes exportar
blender` no», y la evidencia dice «Blender sin cambio». Solo el tubo sigue igual
(`blender_scene::fallback_link` → `tuberia_con_juntas_de_caja`); el accesorio de respaldo sale de
`fallback_node` → `CachePiezas::pieza(…, PIECE_LOD = 2)`, que ya es `parts::bend_body`. Medido sobre
la cadena sin hornear (`api::demos::cadena()` → `blender_scene(…, BlenderSceneRequest::default(), …)`):
el objeto AX-001 es `malla` de 216 triángulos (el codo curvo de 90° de cerca; las dos barras eran 96)
y AX-003 de 144. Además, sus tubos se recortan en la boca nueva (0,256 m en vez de 0,352 m, según la
evidencia del 09), así que también cambian los vértices de TB-201/TB-202 en esa escena y en el IFC
(`blender_scene_whole_terrain`). Ninguna huella guarda la escena de Blender de la cadena sin hornear,
por eso nada falló. Hay que decidir: o la spec y el ticket aceptan el codo curvo en Blender (y la
evidencia lo dice), o `fallback_node` dibuja el codo de antes.

### ADV-09-04 · observación · el tope de 3 DN se aplica a un radio declarado, y la receta no lo hace
La evidencia dice que el tope sale de la regla de la receta del codo. `tools/blender/build_elbow.py`
(líneas 62-73) aplica `max_arm_dn` solo a su propio radio de forma (`bend_radius_dn` × DN); nunca
recibe un radio declarado. `parts::bend_layout` lo aplica también a `radio_curvatura`: un codo de 90°
DN 110 que declara 0,50 m se dibuja con 0,33 m, y uno de 22,5° que declara 2,00 m con 1,66 m
(con nota: «radio de curvatura de dibujo 0.33 m: el declarado (0.50 m) alargaría cada brazo más de
3 DN»). No se edita el dato y la nota lo dice, pero es una regla nueva sobre un dato declarado, y los
codos de radio largo son reales (no verifiqué catálogos). Recomiendo que Jonnathan decida si un radio
declarado se dibuja tal cual (quizá con aviso de forma) en vez de apretarse; es la Duda 3.

### ADV-09-05 · observación · un `radio_curvatura` menor que el radio del cuerpo se dibuja mal sin nota
`radio_curvatura` 0,03 m en DN 160 (cuerpo de 0,092 m): `BendRadius::Declared`, ninguna nota
(`fallback_drawing_notes` solo trae «centrado en el eje dibujado…»), el toro se cruza sobre sí mismo
y, a 135°, 6 de 112 triángulos de pared (nivel 0 y 1) y 8 de 264 (nivel 2) quedan mirando hacia el
eje, y la malla pasa 0,016 m del plano de su boca. A 45° y 90° la sonda no vio caras al revés. Sin
pánico ni vértices no finitos. Es la Duda 2 del implementador; no se corrige el dato, pero tampoco se
marca. Lo mínimo sería la nota de dibujo («radio declarado menor que el cuerpo dibujado») o un aviso
de `validar`, a decisión de Jonnathan. Código: `parts::bend_layout` / `piece_inputs::push_bend_radius_note`.

### ADV-09-06 · observación · la spec se tocó después de aprobada para cubrir una prueba que cambió
`a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes` cambió sin estar en «Tests
existentes que cambian»; `d0324889` la añadió a esa lista de la spec. La prueba nueva
(`mouths_point_along`, 0,5°) es más estricta en el ángulo y conserva la intención, así que el cambio
es razonable; solo queda que Jonnathan ratifique esa línea de la spec.

## Qué aguantó
- **Codo, forma y orientación.** Desviaciones de 11,25°, 22,5°, 45°, 90°, 135° y 179°; radio ausente,
  0,16 m, 0,50 m, 0, −1 y NaN; niveles 0, 1 y 2; sin girar, en espejo, girado 2 rad y en espejo girado
  −1,1 rad: ningún triángulo de pared mirando hacia el eje, normales redondas de acuerdo con la cara,
  cada cara de boca mirando a lo largo de su pata (± 8°) y la malla llega a la boca de `fitting_leg_m`
  a menos de 1 mm. Solo fallan los casos de ADV-09-05 y, a 179°, la malla pasa la boca por 1,5 mm (el
  «nudo» apretado, dentro de la tolerancia que la prueba del implementador ya declara).
- **Boca compartida.** `fitting_leg_m("codo", …)` y `bend_body` leen el mismo `bend_layout`; los
  tubos que siguen sus patas se recortan en esa boca en todos los casos probados.
- **Radios no dibujables** (0, negativo, NaN, ±∞) caen a la proporción con la nota correcta; enorme
  se aprieta con nota (ADV-09-04 discute si debe).
- **Junta en anillo.** El código arma un `barra_tapada` coaxial por tramo recto (`PipeRun`) y lo
  traslada; nada alineado con el mundo salvo con el tubo; la caja solo queda en
  `tuberia_con_juntas_de_caja`. Los tramos quebrados reinician la separación en cada tramo recto, como
  antes. La prueba del implementador cubre tubo a nivel, con pendiente y oblicuo, vertical y DN chico.
  El `.glb` dibuja los tubos en el nivel 1 (`gltf::push_static_pipes(…, 1)`), sin juntas: la huella del
  `.glb` no puede moverse por el anillo.
- **Huellas.** `ca05_output_fingerprints_of_the_unbaked_chain` en verde en release sobre `c6267432`.
- **Coste** (release, corridas de este archivo, `evidencia/09-adversario.md`; mediana de 5):
  - 8 000 accesorios en escalera de 90° (cada uno un codo de respaldo), 7 920 tramos DN 110:
    `Scene::build` 184,4 ms; la misma malla con uniones, 156,9 ms. GPU pedida 11,3 MB frente a 11,0 MB,
    sin aviso. Todas las celdas cercanas: 74,7 ms (codos) y 83,2 ms (uniones).
  - 20 000 tramos de 30 m del banco: 429,2 ms sin material (junta cada 6 m) y 597,5 ms con
    `material` «hormigón» (junta cada 2,5 m, 11 por tramo); 42,7 MB y 2 215,4 B por objeto en ambos,
    sin aviso. Dentro del tope de 1 000 ms, pero el hormigón se lleva el 60 % del tope (cifra de este
    archivo): el banco del 09 no mide ese caso.
- **Mutaciones** (`scripts/mutar.ps1 -Solo`, una por una, sobre `c6267432`): las tres detectadas.
  `codo-ignora-radio-curvatura` por `ca21_a_bend_is_a_torus_sector_between_its_mouths`;
  `boca-del-codo-fuera-de-la-funcion-compartida` por
  `ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend`; `anillo-de-junta-no-orientado`
  por `ca22_a_joint_is_a_ring_coaxial_with_its_pipe`. El árbol quedó como estaba después de cada una.
  Nota: el patrón de `pared-del-codo-facetada` (`mesh\.round_tri\(p, n, m\);`) solo alcanza la primera
  de las dos ramas de `push_outward_wall`; la otra (caras con el orden invertido) sigue redonda en el
  mutante. Se detecta igual, pero es una mutación parcial.

## Qué no pude probar
- Capturas GPU y pintor (CA-23) ni paridad GPU/pintor en píxeles: no abrí la app.
- La escena de Blender en Blender (solo el JSON de la escena).
- La huella del `.glb` antes y después (no compilé `5ac599f2`): me apoyo en que los tubos van en el
  nivel 1 sin juntas y en `ca05` en verde.
- Codo en perfil (curva vertical): el codo de respaldo es siempre plano en planta; un tubo que sube más
  que su diámetro exterior en la boca va al centro (`pipe_layout::rises_off_its_leg`, del 03), sin
  cambio en este ticket.
