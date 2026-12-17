# Progreso: Vista de cerca (VR-01, VR-02, VR-03, VR-08)

Rama de integración: `cambio/vista-de-cerca` (sale de `fabrica/retro-2026-12-16`; se entregan juntas)
Estación actual: revisar, arreglo de la ronda 2 hecho (B1–B5 y observaciones 1–4); falta la ronda de cierre
Siguiente paso: ronda de cierre de revisar con un revisor nuevo sobre verify.md y el diff del arreglo · lanza: agente · puerta pendiente: ninguna hasta la 3
Ronda de revisión: —

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido (cadena horneada con Blender 5.1; tiempo y tamaño en `evidencia/01-tamano-y-horneado.md`) | cambio/vista-de-cerca | 39743f39 |
| 02 | construido (pruebas CA-15 y CA-16 y dos mutaciones; sin código de producción; dudas de CA-15 y CA-16 abajo) | cambio/vista-de-cerca | este commit (… VR-03, ticket 02) |
| 03 | construido (bocas al eje, D149; pruebas CA-01, CA-02, FIA y CA-05 con el binario real; 7 mutaciones; captura `out/vista-de-cerca/03-vl111-bridas.png`) | cambio/vista-de-cerca | este commit (… VR-01) |
| 04 | construido (regla `elemento_apoyo` y notas del inspector con el mismo umbral; pruebas CA-03 núcleo y CLI con el binario real, CA-04 núcleo y app, DAT; 7 mutaciones; capturas `out/vista-de-cerca/04-*.png`) | cambio/vista-de-cerca | este commit (… VR-01) |
| 05 | construido (selección por segmentos del eje dibujado, recortados y con la exageración; marca dibujada del nodo; pruebas CA-07, CA-08, CA-09, CA-10, CA-12 y FIA; 7 mutaciones nuevas; armado de la rejilla antes y después en `evidencia/05-rejilla-seleccion.md`) | cambio/vista-de-cerca | este commit (… VR-02) |
| 06 | construido (**Acercar** `btn-acercar` en la tarjeta, llama a `State::enfocar`; el alcance del tramo se mide desde el borde del tubo dibujado; pruebas de la app CA-06, CA-09, CA-11 y `F` = Acercar, núcleo CA-08 de cerca; 5 mutaciones; capturas `out/vista-de-cerca/06-*.png`) | cambio/vista-de-cerca | este commit (… VR-02) |
| 07 | construido (botón **Halo** `cinta-halo` en Vista › Capas, dice encendido/apagado; `H` hace lo mismo; `--sin-halo` al arrancar; apagado quita halo y luz cálida y deja anillo, color y rótulo; pruebas de la app CA-17, CA-18, `H` = Halo y ARQ; 7 mutaciones; capturas `out/vista-de-cerca/07-*.png`) | cambio/vista-de-cerca | este commit (… VR-08) |
| 08 | construido (el halo se recuerda en `%APPDATA%\Redes\preferencias.json`, `REDES_PREFERENCIAS` lo mueve; núcleo `preferences` por `Storage` (`api::preferencias`), app `preferences` solo arma la ruta; capturas sin preferencia guardada y `--preferencias <archivo>` a mano; ilegible → con halo y aviso en la barra; pruebas núcleo CA-19 y SEG, app CA-18, CA-19 y FIA; 11 mutaciones; captura `out/vista-de-cerca/08-preferencia-ilegible.png`) | cambio/vista-de-cerca | este commit (… VR-08) |
| 09 | construido (prueba de feature `versioned_scripts.rs::feature_vista_de_cerca_…` que reproduce `demos/vista-de-cerca.guion.json` paso a paso; demo `scripts/demo.ps1 vista-de-cerca` con el campo `preparar` nuevo en `demo.ps1`; video `~/.fabrica/demos/redes/2026-12-16-vista-de-cerca/vista-de-cerca.mp4` y `vista-de-cerca-union-tb111.mp4` (CA-16, `--video` a mano) y capturas de CA-04, -05, -06, -11, -16, -17 y -19 rehechas en `out/vista-de-cerca/`, todo con el release de 6e8a147 (el 6e8a147 solo cambia la prueba y el guion: `cargo build --release` no recompiló) y su `.commit`; docs/02, 04, 18 (VR-11…VR-17), 21 §4.43, 22 (D149 y D151 cerradas, D152, D153), 23, `docs/fabrica/features.md`, AGENTS.md (Trampas) y el hallazgo `2026-12-16-vista-de-cerca-r0-UX-01`; `check -Completo` VERDE en 9,5 min en `evidencia/09-check-completo.txt`; `regresion.py diff` «sin regresión escondida» y `documentos.py tests` «documentos en orden», sin avisos, en `evidencia/09-*.txt`; `mutar.ps1` completo del bloque no se corrió: cada ticket corrió `-Solo` sin sobrevivientes, queda para `revisar`) | cambio/vista-de-cerca | 7323ade0 y 6e8a147 (prueba y demo) y este commit (documentos) |

## Notas
- Diagnóstico de partida: `out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2 y 6).
- Ningún proyecto versionado trae un tramo DN 110: CA-08 necesita un proyecto de prueba propio.
- La capa oficial del repo solo tiene `valvulas/valvula-bridada@1.0`; docs/18 VR-01 dice «`@1.1`»:
  la spec usa `@1.0`, la que existe.
- Hornear la cadena (VR-03) necesita Blender 5.1: instalado en
  `C:\Program Files\Blender Foundation\Blender 5.1` (según el encargo del plan; sin comprobar que
  hornee). No hay `out/paquete/cache` en esta máquina: el 01 hornea todas las recetas desde cero.
- Plan (16/12): hoy `asignar_piezas_horneadas` hace `commit` siempre (`session/presentation.rs:36`);
  CA-13 exige que rehornear sin cambios no toque el `.redes` (plan, Dudas 1).
- 01 (16/12): `asignar_piezas_horneadas` ya no anota nada si ningún objeto cambia de pieza y la
  biblioteca es la misma. `scripts/hornear-cadena.ps1` hornea en `out/hornear-cadena/` y solo toca
  `demo/` si todo sale bien y algo cambió (ignora la hora del journal). El journal cita las recetas
  relativas al repo (`biblioteca-oficial\…`), sin carpetas de esta máquina. Mediciones «antes» y
  «después» de abrir y del primer cuadro: `evidencia/01-rendimiento-cadena.md`.
- Orden recomendado en serie: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08 → 09. El 01 no puede correr a la
  vez que una compilación.
- 16/12, orquestador: duda 1 del ticket 01 pasa al 02 (CA-16): comprobar si los tubos se dibujan con su segmento horneado o con el de respaldo; si es el respaldo, diagnosticar por qué y arreglarlo aquí solo si cabe en CA-16, si no parar y preguntar (VR-04 está fuera de alcance).
- 02 (16/12), diagnóstico de la duda 1: los tubos de VL-110 **sí** se dibujan con su segmento
  horneado (`crates/redes-core/tests/vista_de_cerca.rs`, CA-16: en la cadena sin hornear la misma
  prueba falla con el tubo de respaldo a 0,0787 m del eje; en la versionada dibuja la campana a
  0,0844 m y ningún triángulo del respaldo). No se ve unión a 2,5 m porque el segmento mide 6 m
  (ancla `salida` del `.glb`, receta: Plastigama Wavin, ficha Presión E/C, p. 2) y se tiende desde
  la boca de VL-110: la primera campana de TB-111 cae a unos 6 m, fuera del cuadro, y TB-110 llega
  a la válvula con un cuerpo cortado (las capturas a 2,5 m y a 8 m no muestran ninguna unión). La campana solo sobresale 5,7 mm del cuerpo (0,0844 frente a
  0,0787 m). Con `--objeto TB-111 --distancia 1.5` se ven campana y espiga. El tubo no trae anillo
  de junta: la receta solo lo dibuja si un catálogo declara su material (`gasket_material` nulo,
  D16). Sin cambio de código: nada que arreglar en la escena.
- 02 (16/12): `redes proyecto diff` clasifica `modelo` (la pieza horneada) como `clase: "diseno"`:
  la prueba de CA-15 exige que el único cambio sea `modelo` de «—» a una pieza (71 nodos; los
  tramos no se comparan por `modelo`) y que nodos y tramos sin `modelo` sean idénticos.
- 16/12, respuestas del orquestador a las dudas del ticket 02:
  1. (a)+(b): la captura de CA-16 es la de TB-111 a 1,5 m; la spec queda enmendada con la razón (a 2,5 m de VL-110 no cae ninguna unión).
  2. La junta no se inventa (D16): CA-16 la exige solo si un catálogo declara su material. Ticket aparte para el cierre: catálogo de la cadena demo que declare la junta como dato de ejemplo con fuente de demo, y rehornear.
  3. Aceptada la lectura de CA-15 (el único cambio es la pieza que dibuja cada objeto). Ticket aparte para el cierre: `proyecto diff` clasifica `modelo` como diseño y no compara el `modelo` de los tramos.
- 03 (16/12): `library_placement::base_height` pone primero las bocas emparejadas en el eje
  dibujado de sus tubos (promedio; un tubo sin cota o una boca sin Z no entran), después el `apoyo`
  y después la solera (D149). `ElementPlacement` gana `placed_by` (`PlacedBy::PipeAxes(tramos)`,
  `Support`, `Invert`, reexportado en `api::biblioteca`) y `support_offset_m` (altura por el apoyo
  − altura por las bocas, solo con apoyo y tubos): VL-111 fijada a la bridada oficial da −0,50 m,
  sin aplicarlo. La prueba existente `the_support_goes_to_the_invert_and_names_its_anchor` pasa a
  `ca02_…` con un elemento sin tubos emparejados (listada en la spec). CA-05 va en
  `crates/redes-cli/tests/vista_de_cerca.rs` (fija con el binario real sobre una copia de la
  cadena y compara el extremo dibujado de TB-111/TB-112 con su boca por `model_placement`). La
  escena de Blender (`blender_scene::add_nodes`) dibuja por `modelo`, no por el elemento fijado:
  comparte `model_placement`, pero hoy no exporta VL-111 como elemento. Orquestador (16/12):
  ticket aparte, fuera de este cambio (la escena de Blender exporta el elemento fijado).
- 04 (16/12): umbral `elemento_apoyo_tolerancia_m` (0,01 m, fuente «referencia de Redes, no norma»)
  en `ReglasValidacion`, en `comprobar` y en `claves`, sin subir el esquema. La regla y las notas
  comparten una sola comparación (`validar::element::support_discrepancy_m`, `>` estricto: igual al
  umbral cumple). `drawing_notes(p, n, reglas)` vive en `validar::element` (no en
  `piece_inputs`/`library_placement` como decía el plan) porque la nota da la fuente del umbral, que
  calcula `validar::threshold_source`, y `validar` ya depende de los dos; reexport
  `api::escena::drawing_notes`. La app pasa las reglas del proyecto o las de referencia, como su
  panel de validación. En la cadena versionada VL-110 y VL-111 traen pieza horneada (`modelo`), así
  que las notas de respaldo de VL-110 son hoy vacías: la prueba de la app compara además VL-110 en la
  cadena sin hornear (`demos::cadena`), donde la nota «centrado en el eje dibujado…» sigue igual.
- 05 (16/12): `seleccion` mide cada tramo por los segmentos de `pipe_layout::drawn_axis` (la cota
  llevada al eje y recortada en la pared del nodo de respaldo: la rejilla no tiene las anclas de las
  piezas horneadas, que la firma de `RejillaSeleccion::nueva` no trae), alzados con la exageración
  de la cámara y recortados al plano cercano con `Proyector::segmento`, el recorte del tubo dibujado
  como línea. El nodo es su marca dibujada: el recorrido de la tapa a la solera, tan ancho como su
  pieza en pantalla y nunca menos que el rombo lejano (`view::FAR_NODE_PX`, ahora `pub(crate)`);
  su alcance es 18 pt o su marca si es mayor. Regla: el nodo cuya marca toca el clic; si no, el
  segmento de tramo más cercano a 14 pt; si no, el nodo más cercano a su alcance. Sin arista nueva:
  `seleccion` ya dependía de `view` y ahora también de `pipe_layout` (sin ciclo). Pruebas en
  `tests/escena.rs` (CA-07 ×3, CA-08, CA-09 ×2, CA-10, FIA); la cadena no tiene tramos de dos
  vértices, así que CA-07 (L), CA-08 y FIA enderezan el tramo más largo en un proyecto propio. En la
  cadena TB-101 se aparta de su cuerda en alzado (no en planta): la prueba lo mira de lado. Banco
  `banco_rejilla_seleccion`: el armado con 20 000 tramos sube de ~5 a ~12 ms encuadrada y de ~0,2 a
  ~5–6,5 ms de cerca (`evidencia/05-rejilla-seleccion.md`).
- 16/12, respuestas del orquestador a las dudas del ticket 05: el coste de armar la rejilla (5 → 12 ms encuadrada con 20 000 tramos, una vez por cámara al primer clic) se acepta: un clic sigue por debajo de un cuadro y la evidencia está en `evidencia/05-rejilla-seleccion.md`. Un tubo cercano más gordo que 14 pt: el «trazo» de la spec es el tubo dibujado, así que el ticket 06 mide la tolerancia desde su borde en pantalla (radio dibujado + 14 pt), con su prueba, si no cambia lo que elige CA-08/CA-09.
- 06 (16/12): la tarjeta gana **Acercar** (`btn-acercar`, `inspector::ZOOM_KEY`) en la fila de
  **Reabrir**, solo con algo seleccionado; llama a `State::enfocar`, el mismo encuadre que **Foco**,
  `F` y la búsqueda (no lo duplica). CA-06 ya pasaba con el 05 (sin causa extra). Tolerancia desde
  el borde (respuesta a las dudas del 05): cada segmento de tramo guarda el radio dibujado de su
  tubo a 1 m (`diametro_exterior_m / 2 · focal`, 0 si se dibuja como línea) y `1/profundidad` en
  cada extremo (el recortado, en el plano cercano), que en pantalla varía lineal a lo largo del
  segmento; el alcance es 14 pt más ese radio donde el clic cae más cerca (profundidad mínima 1 m,
  como `view::pipe_px`). El orden entre candidatos sigue por distancia al eje. CA-08 (200 m) y CA-09
  siguen igual. La app sin ventana a 1280 × 800 deja el medio de CL-403 (40 m a 3,3 km, 7 pt) sobre
  el rombo de TF-001, que gana como marca del nodo: la prueba de la app de CA-09 usa 1920 × 1080
  (la del núcleo, 1280 × 800 de lienzo). Los botones de la tarjeta no toman el foco con `Tab`
  (ninguno es `focusable`); el teclado llega a lo que hace **Acercar** con `F`.- 16/12, respuestas del orquestador a las dudas del ticket 06:
  1. CA-09 en 1920 × 1080 se acepta: a 1280 × 800 y 3,3 km el rombo de TF-001 tapa el medio de CL-403 (7 pt) y gana el nodo por la regla de la spec. Ticket aparte para el cierre, con F24-12 (nivel símbolo): de lejos la marca de un nodo no debe tapar un tramo corto.
  2. «Acercar» con teclado: se cumple con `F` (probado). Que toda la tarjeta sea alcanzable con `Tab` es un ticket aparte (afecta a todos sus botones).
  3. El tubo elegido no cambia de color en la GPU de cerca: preexistente, al registro de hallazgos y ticket aparte en el cierre.
- 07 (16/12): `State.halo` (encendido por omisión; `selection_glow::halo_at_launch` lee `--sin-halo`
  en `State::open_window`, así que vale igual para `--snap`, `--video`, `--script` y la ventana).
  `selection_glow::glow` dibuja solo el anillo con el halo apagado y `lamp` devuelve `None`: Rune
  sigue dando el rect de un elemento que sale (`presented` cuenta los que salen), así que la luz
  pregunta al interruptor y no solo a la clave. El botón va en la lista de la cinta (Vista › Capas,
  `toggle_halo`); los botones de **Capas** dicen además encendido o apagado a la tecnología de apoyo
  (`checked`: Nodos, Edificios y Halo). Ningún botón de la cinta toma el foco con `Tab` (como la
  tarjeta, ticket 06): el teclado llega con `H`, como a **Foco** con `F` (`keyboard::HALO_KEY`).
  Capas cabe con tres botones a 1280 × 800 (la prueba de la cinta pasa sin cambios); ninguna
  prueba ajena cambió. Capturas con `--sin-terreno` (como las del 06: el terreno tapa el tubo
  enterrado): `07-con-halo`, `07-sin-halo-boton` (guion que pulsa `pestana-vista` y `cinta-halo`) y
  `07-sin-halo-arranque` (`--sin-halo`), con su `.tree.json` (sin `luz-seleccion`, con
  `anillo-seleccion`). El «color de selección» que conserva CA-17 es el de `sel` (rótulo verde,
  fila del árbol, perfil); que la GPU no tiña TB-112 de cerca es el hallazgo 3 del 06.
- 16/12, respuestas del orquestador a las dudas del ticket 07: tecla `H` aceptada como acceso por teclado (mismo criterio que `F`; `Tab` en toda la cinta y la tarjeta va al ticket aparte del 06); el «encendido/apagado» para lectores de pantalla en todo el grupo Capas se acepta (mejora de accesibilidad pequeña, va a `revisar`).
- 08 (16/12): módulo del núcleo `preferences` (`redes.preferencias/1`, tope `PREFERENCES_MAX_BYTES` del plan, ignora claves
  que no conoce, escribe solo `schema` y `halo`, por `Storage`; ilegible, grande u otro `schema` es
  `E_FMT_PARSE` con el archivo y la causa, sin código nuevo). La app (`preferences.rs`, sin disco
  propio: usa `api::DiskStorage`) arma la ruta: `--preferencias <archivo>`, si no nada en una
  captura (`--snap`, `--video`, `--script` y también `--tree`, que es una captura del árbol), si no
  `REDES_PREFERENCIAS` (vacía no cuenta), si no `%APPDATA%\Redes\preferencias.json`. Las pruebas
  unitarias de la app nunca leen el archivo del usuario (`cfg!(test)` en `Remembered::at_launch`):
  el ciclo apagar–cerrar–abrir se prueba con la carpeta temporal y `Remembered::read`. Al arrancar
  solo se lee; un archivo ilegible no se toca hasta que se pulsa **Halo** (entonces se reescribe
  entero). Con `--preferencias` una captura lee el archivo y lo escribe al pulsar **Halo** en un
  guion: es el archivo que se le pasó, no el guardado.
- 16/12, respuestas del orquestador a las dudas del ticket 08: (1) `--tree` tampoco lee la preferencia guardada: aceptado; (2) con `--preferencias <archivo>` la captura puede escribir ese archivo si un guion pulsa Halo: aceptado, es el archivo que se pasó; (3) el aviso de preferencias ilegibles se acorta y lo reemplaza el siguiente mensaje: ticket aparte en el cierre (con la observación UX-03 de la auditoría, barra que no pierde avisos); (4) de acuerdo.
- 09 (16/12): la demo de la app (`demos/vista-de-cerca.app.json`) abre en el hallazgo `elemento_apoyo` de VL-111 (CA-03, CA-05), busca VL-111 (notas de CA-04), elige TB-112 con un clic (CA-06), apaga y enciende el halo (CA-17), pulsa **Acercar** (CA-11) y en isométrica deselecciona y elige CL-403 con clics (CA-09); CA-16 va en un segundo video. La vista de revisión tras una búsqueda queda más cerca en `--video` que en la prueba (3 m frente a 4,5 m en VL-111; 12 m frente a 18 m en CL-403; la prueba dibuja con el pintor, el video con la GPU; sin verificar por qué): los clics tras una búsqueda están donde los dos eligen lo mismo, comprobado con `--snap --tree` del guion recortado. Por eso el guion no hace clic en la marca de PZ-403 (CA-09 de nodo sigue en `inspector/tests.rs`).
- 16/12, traspaso antes de reiniciar la PC: revisar ronda 1 en curso. Revisores de spec, ARQ/REN/DAT y UX/ING/SEG terminados (posibles bloqueantes: CA-09 a 1280 × 800, rejilla rehecha en cada clic, preferencias que sobrescriben un archivo ajeno; observaciones: grupo Capas desbordado, aviso en inglés, copias del pintor en seleccion, api con reexportaciones sin uso, dos dueños de la preferencia). Compuerta parcial en evidencia/r1-compuerta-parcial.txt: faltan 9 mutaciones, -Comprobar, regresion.py comparar y el release. Después: adversario, juez Sonnet, verify.md y arreglo de la ronda 2.
- 16/12, arreglo de la ronda 2 (implementador nuevo), código y pruebas: rojo de cada prueba nueva en
  `evidencia/r2-rojo-*.txt` (núcleo, app y `hornear-cadena`). B1: el núcleo no escribe sobre un archivo
  que no se lee como `redes.preferencias/1` (`write_preferences` lo lee antes); la app no guarda en un
  archivo ilegible (la sesión queda sin archivo y la barra dice «no se guarda»); `--preferencias` exige
  un archivo que no sea otra opción (si no, sale con 2 y dice cómo usarla) y su valor nunca es el
  proyecto (`requested_project`). Un solo dueño de la preferencia en la app (`preferences.rs`:
  `PREFERENCES_ENV`, `--sin-halo`, `toggle_halo`, `Remembered::apply`); sin `cfg!(test)`: solo el
  binario (`State::launch`, el `init` de `app_spec`) lee la preferencia, las pruebas abren con
  `State::new`/`open`. Recuperar un rescate conserva el halo y su archivo. Observación 1: causa en
  español con línea y columna, sin copiar el valor ajeno, y la ruta al final del aviso (el final es lo
  que la barra deja entero). B2: el símbolo lejano de un nodo (`r_px < SYMBOL_BELOW_PX`, el mismo
  umbral del pintor) cede al tramo más cercano al clic; la prueba de la app de CA-09 pasa a
  `WINDOW_SIZE`. B3: la rejilla guarda la cámara y el proyecto para los que se armó (`GridKey`) y
  `rebuild` ya no la tira; `candidates` descarta con la caja del tramo (`Proyector::may_see_box`)
  antes de `drawn_axis`; `elegir_lineal` no descarta nada (la referencia). Observación 2: `seleccion`
  usa `exaggerated_local`, `pipe_px`, `nodo_en_pantalla`/`node_radius_px`, `SYMBOL_BELOW_PX` y
  `NEAR_CUT_M`/`NEAR_KEPT_M` del pintor (`pub(crate)`). Observación 3: fuera de `api` las
  reexportaciones sin uso (`codegraph impact`). Observación 4: `-0.0` como umbral de apoyo se rechaza.
  B4: «Capas» corre 120 pt antes de partir la fila (Nodos y Edificios arriba, Halo abajo). B5:
  `hornear-cadena.ps1` comprueba que cada pieza citada (`.glb` y despiece) esté en la caché antes de
  tocar `demo/` y que `demo/` las tenga iguales para decir «no cambia». Mutaciones reapuntadas y 19
  nuevas en `scripts/mutar.ps1` (1221 patrones aplican). `check` rápido VERDE.
- 16/12, arreglo de la ronda 2, mutaciones y medidas: `mutar.ps1 -Solo` de 57 mutaciones del código
  tocado (`evidencia/r2-mutar.txt`): sobrevivieron `caja-visible-sin-lados` (la prueba de CA-12 gana
  una cámara en medio de la red mirando abajo) y `hornear-cadena-sin-mirar-las-piezas` (la comparación
  de piezas del guion ya no se cae sola si falta la horneada); repetidas, detectadas; `-Comprobar`:
  1221 patrones aplican. Release del arreglo: los escenarios del adversario en
  `evidencia/r2-binario.txt` (CA-09 elige CL-403 a 1280 × 800; ningún archivo ajeno cambia;
  `--preferencias` sin archivo sale con 2; aviso sin U+202E; «Capas» dentro de la cinta). Rejilla
  antes y después en `evidencia/r2-rejilla-seleccion.md` y docs/21 §4.43. Capturas rehechas con su
  `.commit`: `out/vista-de-cerca/r2-09-iso-cl403`, `07-*`, `08-preferencia-ilegible`.
- 16/12, arreglo de la ronda 2, cierre: demo regrabada con `scripts/demo.ps1 vista-de-cerca -Cambio
  2026-12-16-vista-de-cerca` y el video de la unión de TB-111 (`--video … --scene validar --objeto TB-111
  --sin-terreno --distancia 1.5 --duration 6`), los dos con su `.commit`, en
  `~/.fabrica/demos/redes/2026-12-16-vista-de-cerca/`; `check -Completo` en
  `evidencia/r2-check-completo.txt`. Queda para VR-17: a 1280 × 800 la barra corta el final del aviso de
  preferencias ilegibles si la ruta es larga (el aviso entero va en el estado y en `--tree` sale acortado
  a 72 caracteres, con la ruta al final).
