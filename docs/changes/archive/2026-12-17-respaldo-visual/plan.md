# Plan: Respaldo visual — tubo de primer plano en la GPU, accesorio con bocas, válvula en un quiebre y reja en su canal

Spec: ./spec.md (aprobada por Jonnathan el 17/12, puerta 1: D-1 (a), D-2 (a); la marca ámbar se ve
siempre, sin pulsar Validar)

## Diseño
Cuatro frentes (VR-04…VR-07) que comparten el mismo camino de dibujo del tubo de respaldo: el eje
dibujado (`pipe_layout::drawn_axis`, que recorta en la pared o el ancla de cada nodo) → la malla del
tubo (`parts::tuberia_de_material`, niveles 0/1/2) → la geometría estática (`gltf::push_static_pipes`,
hoy niveles 1 y 0) → las celdas de la escena GPU (`scene3d`, malla fina y gruesa por celda) y, en
paralelo, el pintor (`view::dibujar_tramo`, que ya tiene el nivel 2). Nada es un `op`, nada toca el
`.redes`, el journal ni `redes esquema`.

### VR-04 · Tubo de respaldo de primer plano en la GPU — tickets 01 y 02
- **Tercer nivel de celda.** `Batch` gana `near` (los tubos estáticos a nivel 2: 12 caras y la junta
  a `separacion_juntas(material)`), junto a `mesh` (nivel 1) y `coarse` (nivel 0). Lo arma
  `build_with_pipes` con una tercera pasada de `push_static_pipes` a nivel 2 (lo que no es tubo, calles
  y manzanas, va igual que en `mesh`), repartida por la misma rejilla 16 × 16 que ya reparte `mesh` y
  `coarse`, así que cada celda tiene sus tres mallas sobre el mismo `bounds`.
- **Elección.** `draw_at` hoy da `coarse` en `LOD_BOX` y `mesh` en lo demás; pasa a dar `near` en
  `LOD_FULL`, `mesh` en el intermedio y `coarse` en `LOD_BOX`. La regla de nivel por tamaño en
  pantalla, la histéresis (`LodMemory`) y el presupuesto de triángulos con el peso del pivote
  (`weigh_by_focus`) son los que ya usan objetos y celdas (F21-12): solo cambia qué malla corresponde
  a cada nivel y que la celda cuente los triángulos de sus tres mallas. `DrawPlan` gana el conteo de
  celdas cercanas (para la línea «Rendimiento» y las pruebas). La app (`gpu3d`) sube las tres mallas
  en los mismos búferes; si `DrawPlan` ya devuelve `MeshRange`, no cambia el pase.
- **Normales lisas (02).** `parts::Tri` gana normales por vértice opcionales (hoy solo hay dos
  literales de `Tri`). Las superficies de revolución del respaldo (`bar_sides`, `cilindro`,
  `barra_tapada` en su pared) las rellenan radiales a su eje en el nivel 2; tapas, discos, anillos,
  bridas y losas quedan sin normales (la del triángulo: arista viva). La escena (`add_indexed` de
  piezas y celdas) y `glb::Triangulo` usan la normal por vértice cuando la hay; el pintor sigue
  por cara (18/12, Jonnathan: la vista lisa es solo de la GPU). Es dibujo (D21): cantidades y despiece no leen normales.

### VR-05 · Respaldo de accesorio con bocas — tickets 03 y 04
- **Cuerpo con bocas (03).** `parts::accesorio` (codo, tee, cruz, reducción, unión) recibe, además
  del DN, el radio exterior dibujado del tubo de cada pata y hace el cuerpo de cada pata algo más
  grueso que ese radio (proporción de dibujo, no `Dato`; GLOSSARY «Pieza de respaldo»). El largo de
  cada pata sigue siendo el de hoy (`largo`, función del DN) salvo que haga falta alargarlo para que
  el cuerpo cubra la junta: lo dice el CA-06 (distancia en planta al nodo igual al largo de la
  pata). `ConnectedPipes` ya trae `largest_outer_mm`; la reducción necesita el de cada lado, que sale
  de los tubos emparejados por el marco de puertos (`port_frame`).
- **Recorte en la boca (03).** `fallback_wall_offset` deja de dar 0 a `Family::Fitting`: da el largo
  de la pata del accesorio de respaldo (la misma función que lo dibuja, para que boca y recorte no
  se separen). Válvulas, llaves e hidrantes siguen en 0 (RD-M10b, CA-09); un accesorio con pieza
  horneada sigue usando su ancla de boca (el `wall_offset` mira las anclas antes que el respaldo). El
  tope de recorte de hoy (`MAX_TRIM_SHARE`) se conserva (FIA).
- **Rótula (04).** En `push_static_pipes` (niveles 1 y 2, no el 0) y en el pintor, por cada vértice
  interno del eje dibujado de un tramo sin segmento horneado donde el tubo gira más de 0,5° (el mismo
  umbral `STRAIGHT_DEG` de `routing`, expuesto como constante del núcleo en vez de copiado), una
  esfera del diámetro exterior dibujado centrada en el vértice. Una función del núcleo da esos
  vértices; la usan la geometría estática y el pintor. `redes exportar blender` no la dibuja (fuera de
  alcance).

### VR-06 · Válvula en un quiebre sin codo (D150, D-1 (a)) — tickets 05 y 06
- **Una sola función (05).** Nueva en `routing` (debajo de `validar` y de `view`, sin arista nueva
  entre ellos): los giros en una pieza recta con bocas (válvula) que `judge` no puede juzgar
  (`Verdict::NotEvaluable`), cada uno con la válvula, sus dos tramos, el giro medido, lo que faltó y
  **el tramo que entra de costado**: el que no está alineado con el eje dibujado de la válvula (el
  rumbo que ya da `ConnectedPipes.turn` a su respaldo, D45), o los dos si ninguno lo está. El rumbo
  de la válvula vive en `piece_inputs`; si `routing` no puede depender de él sin ciclo, la función
  vive en `piece_inputs` (que ya usan `validar` y `view`) y llama a `routing::turns`/`judge`.
- **Aviso (05).** `validar::change_of_direction` usa esa función: en vez de `no_evaluable` para esos
  giros, un `aviso` con `objetos` [válvula, tramo que llega, tramo que sale], `medido` el giro en °,
  `umbral` 0,5 °, `unidad` «°», fuente «referencia de Redes, no norma: una válvula es una pieza recta
  (D150)» (por `threshold_source`, que hoy da a toda la regla `CATALOGUE_LIMIT`: gana el caso de la
  válvula) y un mensaje que dice que la válvula es recta, que el diseño no trae codo, que no se
  corrige y qué faltó para saber si una junta lo absorbe. Cuenta como incumplimiento en el
  `resumen`. La descripción de la regla en `REGLAS` gana «una válvula en un quiebre sin codo es aviso
  (D150)». Lo que el catálogo juzga, los vértices y los accesorios no cambian (CA-11).
- **Nota de dibujo (05).** `validar::element::drawing_notes` (la que ya usan el inspector y
  `objeto ver`, D154) añade a la válvula la nota «el tramo X entra de costado: la válvula es recta y
  el diseño no trae codo (D150)». La misma cadena llega a `redes objeto ver` sin tocar la CLI.
- **Marca ámbar (06).** Al armar la escena (no por cuadro) y el dibujo del pintor, el último tramo
  recto del tubo de costado hasta la válvula lleva el color de aviso de la app. En la GPU es color de
  los triángulos de ese tramo en `push_static_pipes` (los tres niveles); en el pintor, el color del
  tramo antes de `selected_line_colour` y del tinte de selección, que ganan. La capa apagada no dibuja
  el tubo ni la marca. La marca tiene su clave en `--tree` y su fila «presentación» en `PARIDAD` con
  el motivo «marca del aviso `cambio_direccion` de `validar`» (D154).

### VR-07 · Reja de respaldo dentro de su canal (D-2 (a)) — ticket 07
- **Canal.** `parts_cadena::reja` dibuja losa y dos muros (ancho interior `ancho`, muros
  `espesor_pared`) del largo del canal, con el marco y las barras atravesados al flujo e inclinados
  `inclinacion` con el sentido de la receta horneable (`build_plant_screen`), dentro del canal. El eje
  del canal en planta es el de sus colectores (el rumbo de `ConnectedPipes.turn`).
- **Largo del canal, una sola fuente.** El valor `channel_length_m` de la receta (3,0 m, «forma de
  la receta, sin fuente»). Para no leer disco en `parts` (io-por-puertos), el núcleo lo toma de la
  receta en tiempo de compilación (como `familias.json`), y una prueba compara las dos copias de la
  receta (herramientas y biblioteca oficial) con ese valor. Ver Dudas 4.
- **Recorte.** `fallback_wall_offset` da a `comun.reja` la mitad del largo del canal (no el radio de
  un pozo + 0,15). Una reja sin tramos dibuja su canal sin recortar nada.
- **Notas.** `fallback_drawing_notes` dice qué medida es proporción de dibujo (lo que falte de
  `inclinacion`, `espesor_pared`, `ancho`) y el largo del canal con su origen de D-2. No se rellena
  ningún atributo (D16, D22).

### Formas del respaldo (18/12) — ticket 09
- **Codo curvo (CA-21).** La rama `"codo"` de `parts::accesorio` deja las dos barras tapadas y dibuja
  un sector de toro del ángulo declarado entre dos bocas cortas. Radio de eje: `radio_curvatura`
  (atributo requerido del codo en `familias.json`, en m) cuando está; si no, una proporción del DN
  rotulada en `fallback_drawing_notes`. La boca sale de la misma función que usa el recorte
  (`parts::fitting_leg_m` o su sucesora, que pasa a recibir el radio y el ángulo), así que boca y
  extremo del tubo no se separan. La pared lleva normales por esquina (`round_tri`, como el 02).
- **Junta en anillo (CA-22).** En `parts::tuberia_de_material`, la `caja` de cada junta pasa a ser un
  anillo coaxial (cilindro corto con tapas, 12 caras en el nivel cercano) orientado con el eje del
  tubo. GPU y pintor leen la misma malla, así que la paridad del CA-01 se mantiene. Cambian la huella
  del `.glb` y los conteos de triángulos que la nombran.
- **Capturas (CA-23).** AX-001 a 3 m y VL-110 a 12 m; reemplazan a las del 02 y del 03 que mostraban
  las formas viejas.

### Diagrama (no generado; describir para archify en `construir` si se pide)
Flujo «dibujar un tubo de respaldo»: `drawn_axis` (recorte por ancla → boca del accesorio de
respaldo / extremo del canal de la reja / pared del pozo / 0 en válvula) → `tuberia_de_material`
(nivel 0/1/2, normales lisas en 2) + rótulas en vértices que giran + color ámbar si es el tramo de
costado → `push_static_pipes` → celdas `coarse`/`mesh`/`near` → `plan_with` elige por tamaño en
pantalla. Y la función de giros en piezas rectas → tres lectores: `validar` (aviso), escena y pintor
(marca), `drawing_notes` (inspector y `objeto ver`). No cambian módulos ni capas.

## Arquitectura
Sin desviaciones.
- `fachada-unica`: lo nuevo que lean la app o la CLI sale por `api` (p. ej. el conteo de celdas
  cercanas si la línea «Rendimiento» lo muestra). La guardia nueva `reexportacion-con-uso` exige que
  cada nombre reexportado lo use la CLI o la app: nada se reexporta «por si acaso».
- `capas-sin-ciclos`: la función de giros en piezas rectas vive debajo de `validar` y de `view`
  (`routing` o `piece_inputs`); `view` no importa `validar`.
- `io-por-puertos`: el largo del canal entra en tiempo de compilación; `parts` no abre disco.
- `canal-unico-de-cambios`: nada cambia el proyecto.
- `claves-de-familia-en-tabla`: accesorios, válvulas y reja por `Family` (`family_key`), sin cadenas.

## Interfaces
Núcleo (inglés, D13):
- `scene3d::Batch` gana `near: MeshRange`; `DrawPlan` gana `near_batches: usize`; `draw_at` elige la
  malla por nivel. `Scene::build`/`build_with_pipes` no cambian de firma.
- `gltf`: `push_static_pipes` acepta el nivel 2; función nueva para la malla cercana de los tubos
  estáticos (hermana de `coarse_static_pipes`).
- `parts::Tri` gana `normals: Option<[[f32; 3]; 3]>`; `Mesh` conserva su API.
- `parts::accesorio(tipo, dn_mm, branches_angle_deg, lod)` gana los radios exteriores dibujados de sus
  patas (un solo llamador, `view.rs`, más la caché de piezas); función nueva que da el largo de la
  pata, compartida por el dibujo y `fallback_wall_offset`.
- Función nueva del núcleo: los vértices de rótula de un tramo (eje dibujado, umbral 0,5°).
- `routing` (o `piece_inputs`): `StraightPieceKink { valve, links: [&Link; 2], side_links, angle_deg,
  missing }` y `straight_piece_kinks(p) -> Vec<StraightPieceKink>` (nombres a confirmar en 05).
- `validar`: sin regla ni código `W_` nuevos; `REGLAS` cambia solo la descripción de
  `cambio_direccion`; `threshold_source` da la fuente de D150 al aviso de la válvula.
- `parts_cadena::reja(n, lod)` dibuja el canal; constante del largo del canal tomada de la receta.

CLI: sin órdenes ni banderas nuevas. App: una clave de `--tree` para la marca (nombre en 06) y su
fila en `PARIDAD`; sin botones nuevos.

## Puntos de prueba
- **Huellas de las salidas (01, CA-05 y CA-19).** Prueba nueva del núcleo sobre la cadena sin hornear
  (`demo_cadena::cadena()` sin biblioteca) con la huella (hash) de `cantidades`, despiece, DXF,
  GeoJSON, `perfil`, `validar`, `proyecto info`, journal y `.glb`, sembrada sobre `main` antes de
  tocar código. Cada ticket que debe cambiar una salida la cambia de forma explícita y lo dice
  (glTF: 03, 04, 07; `validar`: 05); las demás no se mueven nunca.
- Núcleo `scene3d` (pruebas internas) y `tests/escena.rs` o un archivo de la feature
  `respaldo_visual.rs`: CA-01, CA-02, CA-06, CA-07, CA-09, CA-12, CA-15, CA-16, CA-17; las dos pruebas
  de `scene3d` listadas en la spec cambian solo sus conteos por nivel.
- Núcleo `tests/banco.rs` (release, `--test banco`): CA-04.
- Núcleo `tests/piezas_de_respaldo.rs`: CA-06 (las dos pruebas listadas en la spec, solo si cambian
  sus medidas), CA-17.
- Núcleo `validar` y `routing`: CA-10 en memoria, CA-11.
- CLI con el binario real (archivo de la feature): `validar` y `--solo cambio_direccion` sobre una
  copia sin hornear y sobre la versionada (CA-10), `objeto ver` (CA-13, CA-17).
- App (`--script`, `--tree`, guardia PARIDAD): CA-13, CA-14; capturas `--snap`: CA-03, CA-08, CA-13,
  CA-18, CA-20.
- Prueba de feature `respaldo-visual` (guion de la app con `--video` + orden de la CLI): 08.
- Mutación `scripts/mutar.ps1 -Solo` por ticket sobre el código tocado: cero sobrevivientes.

## Calidad
- **ARQ** — ver Arquitectura. Radio de impacto (codegraph `impact`): `wall_offset` 12 símbolos
  (`drawn_axis`, `drawn_axis_local`, `push_static_pipes`, 4 pruebas de `pipe_layout`; la prueba
  `pipes_run_into_unbaked_fittings_but_stop_at_chamber_walls` mira solo una válvula y un pozo, no
  cambia); `drawn_axis` 35 (geometría estática, pintor, selección D153, búsqueda, sección, revisión,
  `blender_scene`, pruebas de escena, referencia z, tubo horneado, vista de cerca): el recorte nuevo
  llega a todos, incluida la exportación a Blender (Dudas 2); `tuberia_de_material` 11 (pintor,
  `push_static_pipes`, `blender_scene`, 2 pruebas); `accesorio` 1 (`view.rs`); `coarse_static_pipes` 6
  (`build_with_pipes`, `build`, `gpu3d::load_with_models`, 1 prueba); `routing::turns` 3
  (`change_of_direction`, `validar`); `validar::element::drawing_notes` 7 (`object_card`, 3 pruebas;
  la app en `main.rs`); `fallback_drawing_notes` 21 (pruebas de igualdad exacta en
  `piezas_de_respaldo.rs`, `familias_rd_m9.rs`, `demo_cadena`, `objeto_ver.rs`): solo la reja gana
  notas.
- **SEG** — sin entradas nuevas. `ancho`, `inclinacion`, `espesor_pared` no finitos o fuera de rango
  → proporción de hoy, sin pánico (prueba en 07).
- **DAT** — sin cambio de esquema, journal, sobre ni `redes esquema` (golden igual, CA-14). La escena
  GPU crece por el nivel cercano: se mide (CA-04). `.glb` cambia de geometría, no de formato.
- **REN** — banco de 20 000 tramos: armar < 1 000 ms, < 4 000 B por objeto, presupuesto GPU sin
  aviso, primer cuadro `--snap --scene iso` ≤ +20 %. Antes (01, sobre `main`, en release) y después
  (01 al cerrar y 08 con todo). La marca y las rótulas se calculan al armar la escena.
- **FIA** — accesorio sin DN ni tubos: símbolo «sin dato» de hoy; codo con ángulo declarado distinto
  (D45): el tubo que no va por ninguna pata (más de 4°) llega al centro y el que sí se recorta en su boca (18/12, H1); nodos muy cercanos: tope de recorte; válvula con ≠ 2 tramos: no
  se juzga; reja sin tramos: canal sin recorte; valores no finitos: proporción.
- **PRU** — un test por CA que lo nombra; huellas de salidas desde el 01; mutaciones por ticket.
- **ING** — el aviso lleva `medido`, `umbral`, unidad y fuente (D6, D-1); las proporciones nuevas no
  se muestran como número; el largo del canal va con su origen «forma de la receta, sin fuente».
- **UX** — capturas `--snap` sobre la cadena **sin hornear** (`redes proyecto cadena` en una carpeta
  temporal), cada una con su `<nombre>.commit`, en `out/respaldo-visual/`: VL-110 de cerca GPU y
  `--cpu` (CA-03), AX-002 iso y planta, AX-001, quiebre de TB-003 (CA-08), VL-108 iso y planta con la
  nota (CA-13), RJ-002 iso y planta (CA-18); y la cadena **horneada** de `demo/` en VL-110 (CA-20).
  Las de aprobación se rehacen en el 08 con el binario del commit que se revisa.

## Riesgos
- **Memoria del nivel cercano en el banco de 20 000 tramos (alto, sin verificar).** El nivel 2 tiene
  12 caras por segmento y una junta (caja de 12 triángulos) cada 6 m: un tubo de 50 m pasa de ~12 a
  ~120 triángulos, unas diez veces el nivel 1, y la celda guarda las tres mallas. Puede pasar el tope
  de 4 000 B por objeto o el presupuesto GPU, y alargar el primer cuadro. → El 01 mide **antes** de
  escribir código (release sobre `main`) y después de la primera versión; si pasa un tope, se
  detiene y pregunta (Dudas 5) en vez de subir el umbral. Las pruebas del banco no se tocan.
- **Primer cuadro +20 %.** La subida es más malla que subir a la GPU, no más dibujo (lejos se dibuja
  `mesh`/`coarse`). → misma medida; si la culpa es la subida, la opción de Dudas 5.
- **Salidas que no deben cambiar (CA-05, CA-19).** El recorte nuevo cambia `drawn_axis`, que también
  leen la selección, la sección, la revisión y la escena de Blender; ninguno es cantidades ni
  exportación de datos, pero el `.glb` sí cambia. → huellas desde el 01; cada ticket que cambia una
  huella lo justifica con su CA; cantidades, despiece, DXF, GeoJSON, `perfil`, `proyecto info` y
  journal no se mueven nunca.
- **`validar` cambia más que los avisos.** La descripción de `cambio_direccion` va en el `resumen` de
  la salida, así que `validar` difiere también en esa línea (además de los avisos de CA-10). → el
  05 lo dice y Dudas 3 lo pide ratificar.
- **Guardia PARIDAD con la marca ámbar.** Una clave nueva en `--tree` sin fila falla `paridad`
  (`ca22_every_key_of_the_window_has_its_row`); la nota de la válvula debe ser idéntica en el
  inspector y en `objeto ver` (`ca24`). Las pruebas de la app corren el `redes.exe` recompilado por
  el paso «binario redes» de `check` (revisar r1 B2 de Paridad). → el 06 añade la clave y su fila
  «presentación» con motivo en el mismo commit, y la nota sale de `drawing_notes` (una función).
- **Zonas sensibles.** `pipe_layout` (03, 07), escena GPU (01, 02, 04, 06), `validar` (05),
  `redes-app/src/` (01 si toca la línea «Rendimiento», 06). → cada uno de esos tickets cierra con un
  **adversario corto** (subagente de contexto limpio que intenta romperlo con la sonda de su zona)
  antes de marcarlo construido; los estados de la app tienen su captura.
- **Cadena horneada (CA-20).** Nada de esto toca recetas; si un ticket cambia una receta por error,
  la guardia de la cadena horneada falla en `check` y pide Blender. → ninguna receta se edita; la
  prueba de escena de la cadena horneada (VR-03) sigue en verde en cada ticket.
- **Pruebas de igualdad exacta de notas.** `fallback_drawing_notes` tiene pruebas que comparan la
  lista entera; la reja gana notas y la válvula en quiebre gana una en `drawing_notes`. → si una
  prueba ajena cambia, se para y se añade a «Tests existentes que cambian» antes de tocarla.
- **`mutar.ps1` lleva BOM UTF-8** y lo tocan todos los tickets: conservarlo; en serie no hay
  conflictos.

## ADRs
- Ninguno. D150, D151, D153, D154 ya están; D-1 y D-2 y las precisiones (nivel cercano de celda,
  rótula, recorte en la boca, largo del canal en compilación) van a docs/22 en el 08.

## Tickets
| # | Título | Bloqueado por | Modo | Tamaño | Zona sensible |
|---|---|---|---|---|---|
| 01 | Tubo de respaldo de primer plano en las celdas GPU | — | AFK | L | escena GPU |
| 02 | Normales lisas en el tubo cercano y las piezas redondas de respaldo | 01 | AFK | M | escena GPU |
| 03 | Accesorio de respaldo con bocas y el tubo recortado en ellas | 01 | AFK | M | `pipe_layout` |
| 04 | Rótula en los quiebres de un tramo de respaldo | 01, 03 | AFK | S | escena GPU |
| 05 | Aviso de la válvula en un quiebre sin codo y su nota | 01 | AFK | M | `validar` |
| 06 | Marca ámbar del tubo de costado, inspector y PARIDAD | 05 | AFK | M | escena GPU, app |
| 07 | Reja de respaldo dentro de su canal | 01 | AFK | M | `pipe_layout` |
| 08 | Cierre: demo, cifras, salidas sin cambios, cadena horneada y documentos | 02, 04, 06, 07, 09 | AFK | S | — |
| 09 | Formas del respaldo: codo curvo y junta en anillo (18/12) | 03, 04 | AFK | M | escena GPU, `pipe_layout` |

Registros centrales: `scripts/mutar.ps1` (todos); huellas de salidas (las siembra 01; cambian 03,
04, 05, 07 con su CA); `api.rs` (01 si la app muestra las celdas cercanas, 05/06 si hace falta);
`REGLAS` y `threshold_source` de `validar` (05); `PARIDAD` (06); `docs/21` (miden 01 y 08, escribe
08). Nadie toca el golden de `redes esquema` ni recetas.

Orden recomendado, **en serie** (una compilación a la vez; cada agente comprueba > 8 GB libres antes
de compilar): 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08. El 01 va primero porque siembra las huellas y
mide el «antes» sobre `main`, y porque el 04 dibuja la rótula en el nivel cercano. 05 y 07 no
dependen de 02–04 en código; el orden solo evita compilaciones paralelas.

## Dudas para la puerta 2
1. **CA-12, «con VL-108 seleccionada su tubo lleva el color de selección».** En el pintor el color de
   selección es del tramo elegido (`sel = selected == l.code`), no de los tubos de un nodo elegido; y
   en la GPU el tubo elegido de cerca no se tiñe (VR-16, fuera de alcance). El plan lee CA-12 como
   «con el tubo de costado (TB-108) seleccionado, el pintor lo pinta con el color de selección y no
   ámbar; en la GPU la selección se ve como hoy (anillo y halo)». ¿De acuerdo, o se quiere que elegir
   la válvula tiña su tubo?
2. **Exportación a Blender y el recorte nuevo.** `blender_scene` usa el mismo `drawn_axis`: con el 03
   y el 07 el tubo exportado a Blender también termina en la boca del accesorio y en el extremo del
   canal (sin rótulas, como pide la spec). Recomendación: aceptarlo (un eje dibujado para todo, D153);
   la alternativa es que la exportación a Blender conserve el recorte de hoy con un parámetro.
3. **`validar` y la descripción de la regla.** La descripción nueva de `cambio_direccion` sale en el
   `resumen` de `validar`: la salida cambia también en esa línea, no solo en los avisos (CA-19).
   Recomendación: leerlo como parte del cambio de CA-10 y anotarlo en la spec.
4. **Largo del canal sin leer disco (D-2 (a)).** El núcleo toma `channel_length_m` de la receta de
   herramientas en tiempo de compilación y una prueba exige que la copia de la biblioteca oficial
   diga lo mismo; ninguna receta cambia. Alternativa: constante del núcleo + prueba que compara con
   las dos recetas. Recomendación: compilación (una sola cifra escrita en un sitio).
5. **Si el nivel cercano pasa un tope del banco.** Opciones: (a) parar y preguntar con las cifras
   (recomendado); (b) armar la malla cercana solo de las celdas a menos de N m del pivote, al mover la
   cámara (cambia el pase de la app); (c) juntas como instancias de un prototipo en vez de triángulos
   por celda. El plan no sube ningún umbral del banco.

## Respuestas de la puerta 2 (17/12)
Desglose aprobado tal cual (8 tickets en serie; adversario corto al cerrar 01–07). Dudas, con la recomendación:
1. CA-12 se lee así: con el tubo de costado seleccionado gana el color de selección; elegir la válvula no tiñe su
   tubo (el color del tubo elegido en la GPU es VR-16, fuera de alcance).
2. Sí: la exportación a Blender se recorta igual en la boca del accesorio y en el canal, sin rótulas.
3. Sí: la descripción nueva de `cambio_direccion` en el `resumen` de `validar` entra como parte de CA-10.
4. El largo del canal se toma de la receta al compilar, con una prueba que exige que la copia de la biblioteca
   oficial diga lo mismo.
5. (a): si el nivel cercano pasa un tope del banco, el ticket para y pregunta con las cifras.
