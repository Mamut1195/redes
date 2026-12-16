# Plan: Vista de cerca — bocas al eje, clic que elige lo que se ve, cadena horneada y halo que se apaga

Spec: ./spec.md (aprobada por Jonnathan el 16/12, puerta 1, con D-1…D-4 en la opción (a))

## Diseño
Cuatro frentes independientes entre sí (VR-01, VR-02, VR-03, VR-08). Cada uno se parte en un
ticket de núcleo o de datos y otro que lo lleva a la app o a la CLI, para que cada ticket se pueda
demostrar solo y quepa en una ventana. Nada de esto es un `op` nuevo; el único cambio del proyecto
es el horneado de la cadena, que va por el `op` existente `asignar_piezas_horneadas` (D16, D64).

### VR-03 · Cadena de la vitrina horneada (D151, D-3 (a)) — tickets 01 y 02
- **Paso reproducible.** Un guion nuevo del repo hornea la cadena demo versionada con el mismo
  bucle que `scripts/empaquetar.ps1` (`redes proyecto cadena` → `redes biblioteca hornear --receta
  <cada receta> --sin-blend --sin-compartida`, el pozo primero y el tubo al final) pero sobre
  `demo/` y con la caché en `demo/biblioteca/horneado/` (`.glb` y `.despiece.json`, sin `.blend`).
  `empaquetar.ps1` no cambia (fuera de alcance).
- **Rehornear sin cambios no hace `commit`.** Hoy `session::presentation::apply` llama a
  `p.commit(AsignarPiezasHorneadas …)` siempre (`session/presentation.rs:36`): rehornear desde la
  caché sumaría una entrada al journal y subiría la revisión, y CA-13 («`.redes` idéntico byte a
  byte») no podría cumplirse. El plan cambia el `op` existente: si ningún objeto cambia de pieza y
  la biblioteca es la que ya tenía el proyecto, no hay `commit` ni sube la revisión (igual que
  `asignar_elemento` en F25-06, CA-11). `aplicados` del `Efecto` sigue diciendo cuántos objetos
  tienen pieza. Es una precisión del comportamiento, no del contrato (`COMMAND_SPECS` y el sobre no
  cambian). Ver Dudas 1.
- **Guardia sin Blender (CA-13).** Prueba de la CLI con el binario real que copia
  `demo/cadena-completa.redes` y su carpeta de piezas a una carpeta temporal, con `REDES_BLENDER`
  apuntando a un ejecutable inexistente (como `hornear_paquete.rs`), corre `biblioteca hornear` con
  cada receta y compara bytes. Si una receta, un módulo compartido o el driver cambian sin rehornear
  la cadena, la clave de caché cambia, Blender hace falta y la prueba falla: la cadena versionada
  queda atada a las recetas como el piloto.
- **Misma red (CA-15).** Prueba de la CLI que compara la versionada con la de `redes proyecto
  cadena` sin hornear por `proyecto diff`, `validar`, `proyecto info` y `cantidades`. Esto ata
  además la versionada al generador `demo_cadena`: si alguien cambia el generador sin regenerar la
  cadena, falla.
- **Vista (CA-16).** Prueba de la escena (núcleo) que abre la cadena versionada con sus piezas y
  comprueba que los tubos de VL-110 se dibujan con su segmento horneado (F17-04) y no con el tubo
  estático de respaldo.

### VR-01 · Elemento en línea: bocas al eje (D149, D-1 (a)) — tickets 03 y 04
- **Colocación (`library_placement`).** `base_height` invierte el orden: primero las conexiones
  emparejadas en el eje dibujado de sus tubos (promedio), después el `apoyo` (solera − z del
  apoyo), después la solera. `ElementPlacement` gana cómo quedó colocado y la diferencia con el
  apoyo, sin calcular nada nuevo: las dos alturas ya existen (D4).
  `model_placement` (`bake`), que comparten la vista, el pintor (`modelos.rs`), la revisión
  (`review_view.rs`) y la escena de Blender (`blender_scene`), no cambia de firma: recibe la altura
  nueva por `element_placement`. Las anclas (`<conexión>__<tramo>` y `solera`) conservan sus nombres.
- **Regla de `validar` (CA-03).** Regla nueva de elementos `elemento_apoyo` junto a
  `elemento_conexion` y `elemento_parametro` (`validar/element.rs`), aviso, `medido` = |altura por
  el apoyo − altura por las bocas| en m, `umbral` = el del usuario. Umbral: clave nueva
  `elemento_apoyo_tolerancia_m` en `ReglasValidacion` (`base/validation_rules.rs`), valor por
  omisión 0,01 m con fuente «referencia de Redes, no norma» (D6), ajustable con `--reglas` y
  guardable en el proyecto como las demás. Un nodo cuyo apoyo coincide cuenta como «cumple»; uno sin
  apoyo o sin tubos emparejados no se evalúa para esta regla (no hay dos alturas que comparar).
- **Notas del inspector (CA-04).** Función nueva del núcleo que da las notas de dibujo de un nodo:
  si el nodo tiene elemento fijado y colocado, las del elemento («bocas en el eje de TB-111 y
  TB-112», o «sobre su apoyo», o «en la solera del nodo») más la discrepancia con su valor en m si
  pasa el umbral; si no, las de la pieza de respaldo de hoy (`fallback_drawing_notes`, que no
  cambia). La app (`drawing_note_rows`) llama a la nueva por `api::escena`.

### VR-02 · Clic que elige lo que se ve, con «Acercar» — tickets 05 y 06
- **Candidatos por segmento (`seleccion`).** Cada tramo da un candidato por segmento de su
  polilínea, proyectado con la exageración de la cámara (`Camera::z_scale` sobre `target[2]`, como
  `Contexto::local` de `view`) y recortado al plano cercano con la misma regla que el dibujo
  (`in_front_range`, F20-04; se sube a una función compartida de capa baja o se reexpone en `view`
  sin arista nueva: `seleccion` ya depende de la cámara de `view`). Los nodos se proyectan también
  con la exageración.
- **Nodo frente a tramo.** Un nodo gana solo si el clic cae dentro del radio de lo que se dibuja del
  nodo (su radio en pantalla, como el de `view.rs:1968`, con el alcance de 18 pt como mínimo de
  toque); fuera de él, a igual o menor distancia gana el tramo. Se conservan 14 pt y 18 pt (F14-07).
- **Rejilla.** Igual estructura; cada candidato‐segmento se reparte en las celdas que roza. La
  igualdad con `elegir_lineal` (que pasa a medir igual) se conserva. Para no duplicar un tramo en
  una celda, el candidato guarda el código y se desempata por distancia; el conteo de examinados
  pasa a contar segmentos (spec, «Tests existentes que cambian»).
- **App.** `State::pick` no cambia (sigue usando la rejilla y el filtro). La tarjeta del inspector
  gana **Acercar** (`btn-acercar`) que llama a `State::enfocar`, lo mismo que **Foco** y la
  búsqueda; sin selección no se muestra.

### VR-08 · Halo que se apaga (D-2 (a), D-4 (a)) — tickets 07 y 08
- **Estado y botón.** `State` gana `halo: bool` (encendido por omisión). `selection_glow::glow`
  devuelve solo el anillo cuando está apagado; la luz cálida (`LAMP_KEY` = `luz-seleccion`) cuelga
  del halo, así que se apaga con él. Botón `cinta-halo` en la pestaña Vista, grupo Capas, con su
  estado (encendido/apagado) y alcanzable con teclado como los demás. `--sin-halo` lo apaga al
  arrancar.
- **Preferencia.** Primera preferencia de la app. Formato cerrado `redes.preferencias/1`
  (`{ "schema": …, "halo": bool }`), tamaño acotado (4 KiB), lo que no se entiende se ignora.
  Lectura y escritura en el núcleo por el puerto `Storage` (módulo nuevo de capa baja, sin E/S
  propia), reexportado en `api`; la app arma la ruta con el entorno ya leído:
  `REDES_PREFERENCIAS` si está, si no `%APPDATA%\Redes\preferencias.json` (junto a la capa de
  usuario de D142). Así no entra ningún archivo nuevo de la app a `EDGE_FILES_ON_THE_DISK`
  (`fs-en-los-bordes`) ni el núcleo lee el entorno (`io-por-puertos`). Con `--snap`, `--video` o
  `--script` la app no lee ni escribe la preferencia. Ilegible → arranca con halo y la barra de
  estado lo dice.

### Diagrama (no generado; describir para archify en `construir` si se pide)
Flujo «colocar un elemento fijado»: `element_placement` → (pares conexión–tubo) → altura por bocas /
por apoyo / solera → `ElementPlacement{base_m, colocado_por, discrepancia}` → tres lectores:
`model_placement` (vista, pintor, revisión, Blender), `validar::element::support` (hallazgo) y las
notas del inspector. No cambian módulos ni capas; no cambia el esquema `.redes` (sí gana una clave
opcional `reglas_validacion.elemento_apoyo_tolerancia_m`, ver Dudas 2).

## Arquitectura
Sin desviaciones.
- `fachada-unica`: lo nuevo que usan la app y la CLI (notas de dibujo del nodo, lectura y escritura
  de preferencias, la constante de la regla nueva si la CLI la nombra) se reexporta en `api`.
- `capas-sin-ciclos`: `seleccion` ya depende de `view`/`screen`; el recorte al plano cercano se
  comparte desde `view` o baja a `screen`/`geom`, nunca al revés. `validar` ya depende de
  `library_placement`. El módulo de preferencias va en el fondo (solo `serde` y `storage`).
- `io-por-puertos`: preferencias por `Storage`; el núcleo no lee `APPDATA` ni `REDES_PREFERENCIAS`.
- `canal-unico-de-cambios`: la selección, el halo y su preferencia no cambian el proyecto; el
  horneado va por la CLI y su único `save`. El cambio de `asignar_piezas_horneadas` (no `commit` sin
  cambios) refuerza el canal, no lo rodea.
- `claves-de-familia-en-tabla`: sin tocar.
- `fs-en-los-bordes`: ningún archivo nuevo de la app o la CLI abre el disco; la lista no sube.
- `error-tragado`: la preferencia ilegible se convierte en aviso con su causa, nunca `let _ =` ni
  `.ok()` descartado; escribir la preferencia que falla da aviso en la barra de estado.

## Interfaces
Núcleo (inglés, D13; la fachada sigue la costumbre de `api`):
- `library_placement::ElementPlacement` gana `placed_by: PlacedBy` (`PipeAxes(Vec<String>)` con los
  códigos de los tramos, `Support`, `Invert`) y `support_offset_m: Option<f64>` (altura por el apoyo
  − altura por las bocas, solo si hay apoyo **y** tubos emparejados).
- `piece_inputs` o `library_placement`: `pub fn drawing_notes(p: &Project, n: &Node, rules:
  &ReglasValidacion) -> Vec<String>` (las del elemento si está colocado; si no,
  `fallback_drawing_notes`). Reexport `api::escena::drawing_notes`.
- `base::ReglasValidacion::elemento_apoyo_tolerancia_m: f64` (por omisión 0,01), en `comprobar` y en
  `claves`; `validar::element::SUPPORT = "elemento_apoyo"` en `REGLAS` y en `element_rules`;
  `threshold_source` con su fuente.
- `seleccion`: `Forma::Segmento` por segmento; `candidatos` con exageración y recorte; regla de
  nodo dibujado; `RejillaSeleccion::nueva(p, cam)` y `elegir_lineal(p, cam, at)` no cambian de firma.
- `session::presentation::apply`: sin `commit` cuando nada cambia (firma igual).
- Módulo nuevo `preferences` (capa baja): `AppPreferences { halo: bool }`,
  `read_preferences(storage: &dyn Storage, path: &Path) -> Result<AppPreferences, RedesError>` y
  `write_preferences(storage, path, &AppPreferences) -> Result<(), RedesError>`; reexport
  `api::preferencias`.

CLI: sin órdenes nuevas; `redes validar` gana la regla `elemento_apoyo` (y `--solo elemento_apoyo`).
App: `--sin-halo`; claves `btn-acercar` (tarjeta del inspector) y `cinta-halo` (pestaña Vista); el
halo conserva `luz-seleccion` y el anillo la suya.
Guion nuevo del repo para hornear la cadena versionada (nombre propuesto: `scripts/hornear-cadena.ps1`).

## Puntos de prueba
- Núcleo `library_placement/tests.rs`: CA-01 (solera 0,6 m bajo el eje, bocas en el eje ± 1 mm,
  anclas con nombre, proyecto sin cambios por serialización igual), CA-02 (apoyo sin tubos, ni apoyo
  ni tubos). `the_support_goes_to_the_invert_and_names_its_anchor` pasa a un elemento sin tubos
  emparejados (listado en la spec).
- Núcleo `bake.rs`/`blender_scene` y `tests/escena.rs`: CA-05 (misma altura en `model_placement`;
  extremo dibujado del tubo en su boca ± 1 mm).
- Núcleo `validar` (`tests/validar.rs` o `validar/element.rs`): CA-03 en memoria; CLI con el binario
  real (`crates/redes-cli/tests/validar.rs` o archivo de la feature): CA-03 sobre VL-111 fijada.
- Núcleo `seleccion.rs` y `tests/escena.rs`: CA-07, CA-08, CA-09 (núcleo), CA-10, CA-12 con el lineal
  de referencia y el banco de 20 000 tramos (`--test banco` en release para la cifra).
- Núcleo `session/tests.rs`: rehornear sin cambios no hace `commit` (precondición de CA-13).
- Núcleo `preferences`: ausente, vacío, ilegible, grande, desconocido, ida y vuelta (CA-19).
- CLI, archivo nuevo de la feature `vista_de_cerca.rs` (binario real, sin Blender): CA-13, CA-14,
  CA-15.
- App sin ventana (`--script`, `--tree`, `--snap`), pruebas en el módulo de la app que toca cada
  ticket (como `element_picker/tests.rs`): CA-04, CA-06, CA-09, CA-11, CA-17, CA-18, CA-19.
- Prueba de feature `vista-de-cerca` (guion de la app con `--video`, `scripts/demo.ps1
  vista-de-cerca`), recorre CA-04, CA-05, CA-06, CA-09, CA-11, CA-16, CA-17.
- Mutación (`scripts/mutar.ps1 -Solo`) por ticket sobre el código tocado: cero sobrevivientes.

## Calidad
- **ARQ** — ver Arquitectura. Radio de impacto (codegraph `impact`): `element_placement` 12
  símbolos (`bake::model_placement`, `piece_anchors`, `element_placement_of`, `validar::element::
  connections`, 4 pruebas de `library_placement`, 1 de `library_pin`, `api`); `model_placement` 16
  (vista, `modelos.rs`, `review_view.rs`, `blender_scene`, 2 pruebas de `bake`, 4 de `modelos`): no
  cambia de firma, cambia la altura de los elementos fijados con apoyo y tubos (ninguno en los demos
  versionados: la cadena no trae elementos fijados). `RejillaSeleccion` 835 símbolos alcanzables
  (casi todo `redes-app/src/main.rs` por `State`), pero sus llamadores directos son `State::pick`,
  `seleccion.rs` (2 pruebas) y `tests/escena.rs` (1); `elegir_lineal` 3. `fallback_drawing_notes` 14
  (pruebas de `piezas_de_respaldo.rs`, `familias_rd_m9.rs`, `demo_cadena`): no cambia; la app pasa a
  la función nueva. `ReglasValidacion` 67 (pruebas de `validar`, `integridad`, `referencia_z`,
  `threshold_source`, `redes-cli::validar::resolver_reglas`): un campo nuevo con valor por omisión.
- **SEG** — preferencia: tamaño acotado, forma cerrada, ignora lo desconocido, nunca guarda rutas ni
  datos del proyecto; `REDES_PREFERENCIAS` solo mueve el archivo. Hornear: solo recetas de la
  oficial, `--sin-compartida`, nunca en la app (D16, D138). El clic no lee entradas externas.
- **DAT** — `.redes` sin cambio de esquema; `reglas_validacion` gana una clave opcional (Dudas 2).
  La cadena versionada cambia de contenido y gana `demo/biblioteca/horneado/`. Invariante (CA-15):
  hornear no cambia vértice, cota, dato ni revisión. Rehornear sin cambios no toca el `.redes`.
- **REN** — rejilla con 20 000 tramos: tiempo de armar **antes** (se mide primero, en el 05, sobre
  `main`) y después, en release; cotas de examinados (< 10 % encuadrada, < 50 de cerca). Cadena
  horneada: tiempo de abrir y de un cuadro en la GPU antes (en el 01, antes de reemplazar) y después.
  Tamaño en el repo de la cadena y sus piezas. Todo a docs/21 en el 09. Ninguna cifra existe hoy:
  sin verificar.
- **FIA** — elemento con bocas que no coinciden: promedio, sin fallar; sin tubos: apoyo o solera;
  preferencia ilegible no corta la app; receta sin dato: respaldo y `W_PARAMETRO_FALTANTE` (D16);
  clic fuera del lienzo o NaN no elige.
- **ING** — la discrepancia es la diferencia de dos alturas que ya existen, con `medido`, `umbral`,
  fuente y unidad; ni el demo ni la válvula oficial se tocan (D149); el horneado no rellena nada.
- **UX** — cada estado con captura `--snap` y su `.commit` (retro 16/12): inspector en el eje, con
  discrepancia, de respaldo (CA-04); VL-111 en sus bridas (CA-05); tarjeta con y sin **Acercar**
  (CA-11); halo encendido y apagado de cerca (CA-17); preferencia ilegible (CA-19); vitrina horneada
  (CA-16). Capturas en `out/vista-de-cerca/` sobre la cadena demo (red realista), cada una con un
  `<nombre>.commit` del binario que la hizo; las de aprobación se rehacen en el 09 con el binario
  del commit que se revisa.

## Riesgos
- **CA-13 y el `commit` de rehornear** (sin verificar hasta escribir la prueba): si no se cambia
  `asignar_piezas_horneadas`, la guardia de la cadena nunca pasa. → el 01 escribe primero la prueba
  de sesión (rehornear sin cambios no hace `commit`) y luego la de CLI; mutación «siempre hace
  commit». Zona sensible `session`: propiedad `comando-fallido-intacto` sigue en verde. Dudas 1.
- **Blender en el 01**: hornear todas las recetas desde cero (no hay `out/paquete/cache` en esta
  máquina) puede tardar mucho (sin verificar) y usa CPU y memoria como una compilación. → el 01 no
  corre a la vez que ninguna compilación ni `check`; compila el `redes` una vez antes de hornear; si
  falta Blender 5.1 o una receta falla, se detiene y lo dice (no rellena).
- **Tamaño del repo**: la cadena horneada trae decenas de `.glb` y despieces (los 80 `.glb` ya
  versionados pesan 3,1 MB; la cadena: sin verificar). → el 01 mide antes de hacer commit; si pasa
  de 10 MB, se detiene y pregunta (Dudas 3). Sin `.blend`.
- **La cadena versionada se vuelve frágil**: cualquier cambio futuro de receta o del generador de
  la cadena rompe CA-13 o CA-15 hasta rehornear (con Blender). → es el comportamiento pedido (D-3
  (a)); el mensaje de la prueba dice qué guion correr; docs/04 lo cuenta. AGENTS.md («Trampas»)
  gana una línea en el 09: «si tocas una receta, rehornea la cadena demo».
- **Zona sensible `redes-app/src/`**: `main.rs` tiene 5 095 líneas; inspector, tarjeta, cinta, halo y
  arranque. → cada ticket de app lista sus estados con captura; lo nuevo va en módulos propios
  (`selection_glow`, `ribbon`, `inspector`) y no en `main.rs` salvo el cableado; ninguna función pasa
  de 150 líneas.
- **`library_placement` (D149)**: cambiar el orden cambia la altura de todo elemento con apoyo y
  tubos. → prueba con apoyo y eje en desacuerdo (hueco del diagnóstico); mutación «el apoyo manda»;
  `blender_scene` y la vista comparten `model_placement` (CA-05 lo comprueba).
- **`validar` y su regla nueva con umbral del usuario (D6)**: zona sensible (número sin fuente). →
  `medido`, `umbral`, unidad y fuente en cada hallazgo; prueba con `--reglas` que cambia el umbral y
  nombra el archivo; `ok:true` con hallazgos; `validar` sin `--guardar` no cambia el `.redes`.
- **Selección**: más candidatos por tramo (vértices) puede encarecer la rejilla con calles curvas
  (TB-101 tiene 50 vértices). → medir antes y después; si el armado sube mucho, la cota la decide la
  cifra, no una opinión (se informa en el 09).
- **Pruebas de la app que cuentan claves del árbol** (`--tree`): un botón nuevo en la cinta y en la
  tarjeta puede cambiar conteos de pruebas ajenas (`ribbon.rs` lista de claves). → si una prueba
  ajena cambia, se para y se añade a «Tests existentes que cambian» antes de tocarla.

## ADRs
- Ninguno. D149 y D151 ya están; D-1…D-4 y la precisión del `op` `asignar_piezas_horneadas` (sin
  `commit` cuando nada cambia) se registran en docs/22 en el 09.

## Tickets
| # | Título | Bloqueado por | Modo | Tamaño |
|---|---|---|---|---|
| 01 | Cadena demo horneada y versionada, al día sin Blender | — | AFK (usa Blender) | L |
| 02 | La cadena horneada es la misma red y se ve horneada de cerca | 01 | AFK | M |
| 03 | Elemento en línea con las bocas en el eje de sus tubos | — | AFK | M |
| 04 | Discrepancia apoyo–eje en `validar` y en el inspector | 03 | AFK | M |
| 05 | Selección por el recorrido dibujado | — | AFK | M |
| 06 | Clic en la app y «Acercar» en la tarjeta | 05 | AFK | M |
| 07 | Botón «Halo» en la cinta y `--sin-halo` | — | AFK | S |
| 08 | El halo se recuerda entre sesiones | 07 | AFK | M |
| 09 | Cierre: demo, cifras, decisiones y documentos | 02, 04, 06, 08 | AFK | S |

Registros centrales: `api.rs` (03, 04, 05, 08); `scripts/mutar.ps1` (todos); `redes-app/src/main.rs`
(arranque y cableado: 04, 06, 07, 08); `ribbon.rs` y su lista de claves (07); `ReglasValidacion` y
`REGLAS` de `validar` (04); `docs/21` (cifras: las mide 01, 05; las escribe 09);
`demo/cadena-completa.redes` (01). Ninguno toca el golden de `redes esquema`.

Orden recomendado, **en serie**: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08 → 09. La cadena va primero
(D151) para que las capturas de aprobación de los demás tickets salgan sobre la vitrina horneada
(red realista); el 01 corre Blender y no puede coincidir con ninguna compilación.

Paralelo posible, solo con `target/` propio por worktree (que se borra al terminar) y nunca a la
vez que el 01: **03 ∥ 05 ∥ 07** (colocación, selección y halo no comparten código; comparten
`api.rs`, `mutar.ps1` y `main.rs`, y el segundo en integrarse se pone al día). No compensa: esta
máquina admite una compilación a la vez, un `target/` nuevo cuesta una compilación completa (sin
verificar, del orden del release de 865 s de `check -Completo`) y el disco ya se llenó una vez (46 GB).
Recomendación: en serie.

## Dudas para la puerta 2
1. **Rehornear sin cambios y el `commit`.** CA-13 pide el `.redes` idéntico byte a byte tras
   rehornear desde la caché, pero hoy `asignar_piezas_horneadas` hace `commit` siempre
   (`session/presentation.rs:36`): journal y revisión cambian. El plan propone que no haga `commit`
   cuando ningún objeto cambia de pieza y la biblioteca es la misma (como `asignar_elemento`,
   F25-06 CA-11). Cambia el comportamiento de un `op` existente (no su contrato) y puede cambiar una
   prueba de `session/tests.rs` que espere el `commit`: si es así, va a «Tests existentes que
   cambian». ¿De acuerdo? Alternativa: CA-13 compara el `.redes` salvo el journal y la revisión.
2. **Clave nueva en `reglas_validacion`.** El umbral de D-1 es `elemento_apoyo_tolerancia_m` (0,01 m
   por omisión) en `ReglasValidacion`; un `.redes` que guardó sus reglas la leerá con el valor por
   omisión, y al guardar de nuevo la escribirá. No sube `redes.project/11`. ¿Vale el nombre y que no
   suba el esquema?
3. **Tamaño de la cadena horneada en el repo.** Sin medir. El plan propone que el 01 se detenga y
   pregunte si pasa de 10 MB (`.glb` + despiece). ¿Ese tope, otro, o sin tope?
4. **Nota del inspector sin discrepancia.** CA-04 pide la nota de la discrepancia «si la hay». El
   plan solo la muestra cuando pasa el umbral de `validar` (el del proyecto o 0,01 m), para que
   inspector y `validar` digan lo mismo. ¿De acuerdo?
5. **Dónde vive la preferencia.** `%APPDATA%\Redes\preferencias.json`, movible con
   `REDES_PREFERENCIAS` (variable nueva para docs/04). ¿Vale el nombre del archivo y de la variable?
6. **Captura de la preferencia ilegible.** La spec pide su captura `--snap` (UX, CA-19), pero CA-18
   dice que `--snap` no lee la preferencia. Opciones: (a) `--snap` lee la preferencia solo si se
   le pasa a mano un archivo con `--preferencias <archivo>` (nunca la guardada; CA-18 se cumple);
   (b) la captura se toma de la ventana real (gdigrab, sin probar en este repo); (c) sin captura,
   solo la prueba de `--tree` del aviso. Recomendación: (a).

## Respuestas de la puerta 2 (16/12)
Desglose aprobado tal cual (9 tickets, en serie de 01 a 09). Cada duda, con la recomendación del plan:
1. Sí: `asignar_piezas_horneadas` no hace `commit` cuando ningún objeto cambia de pieza (mismo principio que
   CA-11 de F25-06: sin cambio, ni entrada ni revisión). El ticket 01 lo prueba con `comando-fallido-intacto`
   y `guardar-abrir-identidad`, y las pruebas ajenas que cuenten esas entradas van a la spec si cambian.
2. Sí: `elemento_apoyo_tolerancia_m`, 0,01 m por omisión, en `reglas_validacion`, sin subir `redes.project/11`.
3. Sí: el 01 se detiene y pregunta si la cadena horneada con sus piezas pasa de 10 MB.
4. Sí: la nota del inspector usa el mismo umbral que `validar`.
5. Sí: `%APPDATA%\Redes\preferencias.json` y `REDES_PREFERENCIAS`.
6. Sí: opción `--preferencias <archivo>` explícita; `--snap`, `--video` y `--script` nunca leen la preferencia
   guardada.
