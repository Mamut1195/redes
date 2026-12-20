# Tanda 1 (tickets 05, 06 y 07): adversario corto

Fecha: 19/12/2026. Código revisado: `96f648fa` (HEAD `cb072877`, rama `cambio/respaldo-visual`),
diff `c5650ba6..96f648fa`. Solo sondas: dos pruebas temporales en `crates/redes-core/tests/`
(`adv_t1.rs` y `adv_escena.rs`), un worktree temporal de `c5650ba6` con su propio `target/`, tres
mutaciones propias aplicadas a mano y restauradas con `git checkout`, y scripts en `out/adv-tanda-1/`
(ignorado por git). Todo se borró al terminar salvo `out/adv-tanda-1/`. Los tiempos son de reloj de
pared de una sola corrida en esta máquina (evidencia/tanda-1-adversario.md).

Reproducción común: `CARGO_TARGET_DIR=<raíz>\target`, `CARGO_INCREMENTAL=1`, `CARGO_BUILD_JOBS=2`,
`cargo nextest run -p redes-core --test adv_t1 --no-capture`. Los proyectos sintéticos de las sondas
de válvula son los de `tests/trazado.rs` (`redes.plan/1` por `ingest::import_plan`, sin catálogo):
`U1 —TB-01→ VL-01 (compuerta) —TB-02→ U2`, TB-01 de 10 m hacia +E y TB-02 girado lo que diga el caso.

## Hallazgos

### ADV-T1-01 · bloqueante de documento · ARQ/DAT · la escena de Blender cambia también en RJ-001 y en dos cámaras
CA-19 dice que la escena de `redes exportar blender` de la cadena sin hornear cambia «solo por el codo
de CA-21 y su recorte», y el ticket 07 dice «de las huellas solo cambia el `.glb`». La evidencia de la
tanda resembró `BLENDER_SCENE` y dejó «solo RJ-002, CL-307 y CL-308» sin verificar. Comparada objeto
por objeto contra `c5650ba6` (`api::demos::cadena()` → `blender_scene(…, BlenderSceneRequest::default(), …)`
en cada commit, `python out/adv-tanda-1/diff_escena.py antes después`), cambian:

| Clave | Qué cambia |
|---|---|
| `objetos/RJ-002` | la malla: el marco suelto (bbox x ±0,84, y ±0,04 m) pasa a canal con losa y muros (x ±1,5, y ±1,0 m), 120 → 142 triángulos |
| `objetos/CL-307`, `objetos/CL-308` y sus `revision.ejes` | el recorte de CA-16: CL-307 termina en (−570,4727; 524,0) en vez de (−570,3205; 524,3219); CL-308 empieza en −571,5 en vez de −570,75 |
| `objetos/RJ-001` | **no lo nombra nadie**: la reja de la bocatoma (agua, `gruesos_manual`) también pasa a canal (x ±1,5, y ±0,8 m), 120 → 142 triángulos |
| `camaras/obra · RJ-001`, `camaras/obra · RJ-002` | posición y `radio_eje_m` (0,0068 → 0,0118 y 0,0071 → 0,0118) porque la pieza encuadrada creció |

Las otras 155 claves de objetos y cámaras no cambian. Que la exportación a Blender lleve el recorte lo
aprobó Jonnathan (plan, Dudas 2), pero el canal en Blender, RJ-001 y las cámaras no están en la spec
ni en el ticket, y RJ-001 no tiene prueba ni captura. Cambio mínimo: o la spec (CA-19) y el ticket 07
dicen que la escena de Blender y el `.glb` cambian por el canal de toda reja de respaldo (RJ-001
incluida) y sus cámaras, con una captura de RJ-001; o la escena de Blender dibuja la reja de antes.
(RJ-002 en Blender va bien orientada: la malla sale ya girada 180°, con las cabezas de las barras en
x medio −0,15 m, aguas abajo hacia CL-308; `giro_deg` sigue en 0.)

### ADV-T1-02 · observación · ING/UX · un quiebre solo de pendiente en una válvula dice «entran de costado» y tiñe los dos tubos
`TB-02` recto en planta y con 1 m de caída en 10 m (`cota_solera_fin` 2499): `validar` da `aviso`
`["VL-01","TB-01","TB-02"]`, `medido` 5,71°, mensaje «giro de 5.7° (en planta 0.0°, vertical 5.7°) …
entra de costado TB-01 y TB-02», la nota de dibujo dice «los tramos TB-01 y TB-02 entran de costado»
y los dos tubos llevarían el ámbar. Ninguno entra de costado: los dos van por el eje del cuerpo.
`routing::side_links` devuelve los dos tanto si ninguno va por el eje (lo que pide la spec) como si
los dos van por él (lo que la spec no dice). En la cadena no pasa (los 7 giros tienen componente en
planta). Cambio mínimo: cuando los dos tubos van por el eje, la nota y el mensaje dicen «quiebre de
pendiente» y la marca decide (o no marca); y una prueba lo fija. La mutación propia
`adv-costado-sin-respaldo-de-ambos` (abajo) muestra que ninguna prueba mira ese caso.

### ADV-T1-03 · observación · FIA · una cota NaN da un aviso con «giro de NaN°» y `medido` nulo
Con las cotas del eje de TB-02 a NaN después de la ingesta (o la `z_invert` de la válvula), `validar`
da `aviso` con `medido` NaN (sale `"medido":null` en el JSON) y el mensaje «giro de NaN° en una
válvula…», contado como incumplimiento. Antes del cambio ese giro era `no_evaluable` sin medida
(lectura de `change_of_direction` en `c5650ba6`). La ingesta no deja entrar NaN, así que solo llega con
un `.redes` dañado: no bloquea, pero `straight_piece_kink` debería exigir `turn.angle_deg.is_finite()`
(o el aviso decir qué falta). La regla «No reintroducir NaN» de AGENTS.md apunta en esa dirección.

### ADV-T1-04 · observación · FIA/UX · con un vértice repetido en la boca de la válvula el tramo marcado mide 0 m
`TB-02` de U2 a VL-01 con eje `[U2, (E0+10, N0+3), VL-01, VL-01]` (la ingesta lo acepta, sin
descartes): aviso y nota correctos, pero la marca cae en el tramo 2 de 3, de 0,000 m; el tramo visible
que llega a la válvula (3,000 m) no lleva ámbar. CA-12 pide el ámbar en «el último tramo recto»;
`MarkedStretches::marks` cuenta ventanas del eje dibujado sin saltar las de largo cero (en
`gltf::runs_of` y en `view::dibujar_tramo`). Cambio mínimo: contar el último tramo con largo.

### ADV-T1-05 · observación · UX/PARIDAD · el árbol nombra las marcas que no están detrás de la cámara, no las que se ven
Las 7 marcas de la cadena son TB-004, TB-005, TB-102, TB-105, TB-106, TB-109 y TB-110 (una por
válvula: VL-001 5,79°, VL-002 4,29°, VL-101 20,39°, VL-104, VL-105, VL-108 y VL-109 a unos 90°). El
árbol de `06-vl108.tree.json` (`--seleccion VL-108 --tree`, cámara az −55°, el 60°, d 6 m) trae 4
claves con estos `bounds`: TB-105 (−2608,2; −506,7), TB-106 (−723,5; −551,9), TB-109 (636,4; 507,4) y
TB-110 (1443,4; −459,9). Solo TB-109 cae en el lienzo. La causa: `side_pipe_mark::marks` filtra con
`validacion::on_screen`, que solo descarta lo que queda detrás del plano de la cámara
(`Proyector::proyectar`, `z <= 0.05`), así que TB-004, TB-005 y TB-102 faltan por estar detrás y
TB-105, TB-106 y TB-110 salen con coordenadas fuera de la ventana. CA-14 se cumple (la clave está y
tiene fila), pero lo que el árbol nombra depende del semiespacio de la cámara. Cambio mínimo: nombrar
solo las que caen en el área visible del lienzo (`view_room::is_clear`, como el anillo), o todas.
Responde la duda 2 de `tanda-1.md`: no son «las que están en pantalla».

### ADV-T1-06 · observación · ING · el agua de CL-307 entra al canal aguas abajo de la reja
Medido en el marco del canal de RJ-002 (along aguas abajo positivo): las barras y el marco ocupan
along ∈ [−0,161; 0,161] m más 0,04 m de medio marco (`ScreenChannel::bar_run_m`, `altura` 1,2 m a
75°); el eje de CL-307 cruza el muro sur en along +0,4727 m, across 1,0000 m, con diámetro exterior
0,332 m, o sea along ∈ [0,31; 0,64] m: entero aguas abajo de la reja. Lo que entra por CL-307 sale
por CL-308 sin cruzar las barras, y la mitad aguas arriba del canal no recibe ningún tubo. Es la
geometría del diseño (CL-307 y CL-308 forman unos 115° de giro de flujo en la reja) con la regla
aprobada el 18/12 (canal con el colector de salida, cada colector en la cara que cruza): con un giro
de flujo mayor de 90° la entrada queda aguas abajo; alinear con la entrada dejaría la salida aguas
arriba. No contradice CA-15, CA-16 ni CA-18 a la letra (la reja sí va atravesada en el canal), pero
la captura `07-reja-planta.png` enseña una reja que el agua no atraviesa. Para Jonnathan: aceptarlo
como discrepancia del diseño que no se acomoda, o pedir que `objeto ver`/el inspector lo diga.

### ADV-T1-07 · observación · PRU · dos decisiones de la tanda sin prueba que las vea
Mutaciones propias, aplicadas a mano, suite entera de `redes-core` y `git checkout` (abajo):
`adv-marca-en-tubo-horneado` (quitar `&& !pipes.by_link.contains_key(&l.id)` de
`view::side_pipe_marks`) y `adv-gris-gana-al-ambar` (en `view::dibujar_tramo`, el gris de «sin cotas»
antes que el ámbar). «Sin ámbar en tubos horneados» y «el ámbar gana al gris» son decisiones del 06
(Dudas) que ninguna prueba fija. Resultado en la tabla de mutaciones.

## Lo que aguantó
- **Aviso de la válvula (CA-10, CA-11):** 0,5° exacto y 0,5000001° no dan aviso; 0,51° da `aviso` con
  `umbral` 0,5, «°» y la fuente «referencia de Redes, no norma: una válvula es una pieza recta (D150)»
  (D40 respetado: sin norma incrustada). Vértice repetido en la boca: aviso a 90° correcto. Tubo
  vertical (sin largo en planta), válvula con un solo tubo y válvula con tres tubos: sin hallazgo y sin
  nota, como dice la FIA. Válvula entre dos quiebres (VL-A y VL-B): cada una juzga su tubo de costado y
  la escena marca el primer tramo de TB-02 y el de TB-03, como dicen los avisos.
- **Ningún `no_evaluable` con válvula** en la cadena: los 7 giros de válvula de la cadena son avisos y
  `straight_piece_kinks` da los mismos 7 que la escena GPU marca (`sonda_marcas_cadena_y_versionada`).
- **El `.glb` no lleva ámbar:** el binario exportado de la cadena no contiene la cifra `0.867`.
- **Reja (CA-15, CA-16, FIA):** girando CL-307 0°, 30°, 65°, 90°, 115°, 180° y −90° alrededor de RJ-002,
  girando CL-308 45°, 90° y 180°, quitando CL-308 y quitando los dos: cada extremo de colector queda en
  una cara exterior del canal con `max(|along|/1,5; |across|/1,0)` = 1,00000 (± 1 mm de sobra), ninguno
  dentro ni suelto, todo finito. Sin salida, el canal sigue a CL-307 (64,7°); sin tramos no gira. Un
  colector que llega justo por la esquina termina en la esquina (−1,5; −1,0): medio tubo fuera del
  canal, aceptable como caso de dibujo.
- **Mutaciones de la tanda corridas otra vez** (`scripts/mutar.ps1 -Solo`), las cuatro detectadas:
  `marca-en-el-otro-extremo` (14 s), `fuente-de-la-valvula-pisada` (11 s), `reja-canal-sin-girar`
  (16 s) y `reja-inclinacion-al-reves` (140 s), todas por la prueba que dice `tanda-1.md`
  (tiempos de esta corrida, evidencia/tanda-1-adversario.md).

## Mutaciones propias

Script: `out/adv-tanda-1/mutar_propias.ps1` (aplica el cambio, `cargo nextest run -p redes-core
--no-fail-fast`, restaura con `git checkout`). En las tres la única prueba en rojo fue la sonda
temporal `adv_escena` (sin su variable `ADV_ESCENA`), ajena al producto: **las tres sobreviven**.

| Mutación | Cambio | Suite de `redes-core` | Resultado |
|---|---|---|---|
| `adv-costado-sin-respaldo-de-ambos` | `routing::side_links`: cuando 0 o 2 tubos van por el eje, devuelve `side` (vacío o los dos) en vez de los dos | 1421 de 1422 en verde, 561 s (evidencia/tanda-1-adversario.md) | sobrevive (ADV-T1-02) |
| `adv-marca-en-tubo-horneado` | `view::side_pipe_marks` sin `&& !pipes.by_link.contains_key(&l.id)` | 1421 de 1422 en verde, 528 s (evidencia/tanda-1-adversario.md) | sobrevive (ADV-T1-07) |
| `adv-gris-gana-al-ambar` | `view::dibujar_tramo`: el gris de «sin cotas» antes que el ámbar | 1421 de 1422 en verde, 572 s (evidencia/tanda-1-adversario.md) | sobrevive (ADV-T1-07) |

No se corrieron las suites de `redes-app` ni `redes-cli` con estas mutaciones: la de la marca en el
tubo horneado podría verse en el árbol de la ventana, sin verificar.

## Lo que no se corrió
- `check -Completo` y la suite de `redes-app`/`redes-cli`: solo `redes-core` (las sondas y las
  mutaciones propias). La guardia PARIDAD no se volvió a correr.
- Las capturas no se rehicieron; ADV-T1-05 y ADV-T1-06 leen las de la tanda (`06-vl108.tree.json`,
  `07-reja-planta.png`) y las cifras del núcleo.
- La paridad pintor/GPU en el caso del vértice repetido (ADV-T1-04) se dedujo del código: el pintor
  usa el mismo `marks(i, stretches)` sobre su `traza`; no se midió.
- La sonda NaN pone el NaN después de la ingesta: no se probó abrir un `.redes` con NaN.

## Recursos
El worktree de `c5650ba6` compiló `redes-core` con su propio `target/` en 290 s y ocupó 0,79 GB; se
borró al terminar (evidencia/tanda-1-adversario.md).
