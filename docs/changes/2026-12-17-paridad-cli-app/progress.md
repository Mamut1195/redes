# Progreso: Paridad CLI–app

Rama de integración: `cambio/paridad-cli-app`
Estación actual: revisar, ronda 2: arreglo de B1, B2 y observaciones 1–4 construido (verify.md)
Siguiente paso: ronda de cierre de revisar con un revisor nuevo sobre verify.md y el diff del arreglo · lanza: agente · puerta pendiente: ninguna hasta la 3
Ronda de revisión: 2

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido | cambio/paridad-cli-app | 4a13335b |
| 02 | construido | cambio/paridad-cli-app | (este commit) |
| 03 | construido | cambio/paridad-cli-app | (este commit) |
| 04 | construido | cambio/paridad-cli-app | (este commit) |
| 05 | construido | cambio/paridad-cli-app | (este commit) |
| 06 | construido | cambio/paridad-cli-app | (este commit) |
| 07 | construido | cambio/paridad-cli-app | (este commit) |
| 08 | construido | cambio/paridad-cli-app | 2c6ddf05 + (este commit) |
| 09 | construido | cambio/paridad-cli-app | (este commit) |
| 10 | construido | cambio/paridad-cli-app | (este commit) |
| 11 | construido | cambio/paridad-cli-app | (este commit) |
| 12 | construido (prueba de feature `cli/paridad_cli_app.rs`, demo `demos/paridad-cli-app.tape`, capturas de CA-25 en `out/paridad-cli-app/final/`, CA-29 en `check -Completo`, spec con la lista cerrada, D154 y documentos) | cambio/paridad-cli-app | af8a36cd y 7741c5b0 (prueba, demo y check), 438525fe y 1133d9f6 (prueba de CA-25) y los commits de documentos |

## Notas
- Entrada: inventario `docs/audits/2026-12-15-paridad-cli-app/auditoria.md` (102 filas) más lo que
  añadió «Vista de cerca» (notas de colocación del elemento y discrepancia de apoyo en el inspector,
  `cinta-halo`, `btn-acercar`, preferencia D152).
- Decisiones abiertas en la spec: D-1 (nombres de `red`) y D-2 (enmienda de D148 para leer el rescate).
- Para el plan: hoy `writes_files_while_running` (CLI) trata toda suborden de `proyecto` salvo
  `info` y `aprobar` como escritora; `historial` y `rescate` deben entrar como de solo lectura (CA-27).
- Para el plan: varias filas del inspector (Este, Norte, Desde, Hasta, cotas…) se arman con
  `value_row` sin clave; la guardia PARIDAD necesita claves nuevas (CA-24, CA-25).
- Para el plan: `piece_lines`/`adaptable_lines` (app, `piece_labels.rs`), `weight_row`,
  `flume_function_text`, `survey_density_row` y `history_rows` viven en la app; bajan al núcleo
  detrás de `api` para que la CLI los use.
- La auditoría dice que el árbol pone `comun.*` en la red de sus tramos; el código de hoy
  (`NetworkLayer::of`) clasifica solo por el prefijo de la familia. La spec sigue el código (D-1).

## Bitácora
### 2026-12-17
- Hecho: spec en borrador (CA-01…CA-29, dos decisiones abiertas con recomendación).
- Verificado: `python tools/fabrica/documentos.py spec docs/changes/2026-12-17-paridad-cli-app/spec.md`.
- Siguiente: puerta 1.
- Bloqueos: ninguno.
- Hecho: puerta 1 aprobada (D-1 (a), D-2 (a)); plan.md y 12 tickets (en serie de 01 a 12; tres dudas
  para la puerta 2 en plan.md: `--fichas` en `objeto ver`, tope del historial en la ficha, rechazo
  frente a recorte en `terreno aspecto`).
- Verificado: `python tools/fabrica/documentos.py spec docs/changes/2026-12-17-paridad-cli-app/spec.md
  --tickets docs/changes/2026-12-17-paridad-cli-app/tickets/`; `codegraph impact` de los símbolos
  del núcleo que se tocan (cifras en plan.md, Calidad). Sin compilar.
- Siguiente: puerta 2.
- Hecho (ticket 01): `piece_labels` baja entero de la app al núcleo (`crates/redes-core/src/piece_labels.rs`,
  reexportado en `api::inspector`); la app (pieza horneada, despiece, `cli_equals_app`) lo llama por
  `api`. Sus 11 pruebas viajan sin cambiar lo que afirman. Prueba nueva `tests/lineas_de_pieza.rs`
  (CA-06 base: AX-001 con catálogo, TB-112 sin catálogo, AF-001 con peso) contra los textos del
  `--tree` de la app de `main` (`tests/fixtures/inspector_pieza_main.json`). `mutar.ps1`: 15
  mutaciones reapuntadas al núcleo, `inspector-peso-despiece-oculto` a `api::inspector` y 3 nuevas.
- Capturas CA-25 «antes» (binario de `main` 8c2d4fbc, worktree temporal ya quitado) en
  `out/paridad-cli-app/antes/`, con `.tree.json` y `.commit`: VL-111, TB-112, sin selección
  (cadena con VL-111 fijada), AX-001 (catálogo PVC importado) y AF-001, y las tres con el inspector
  bajado 500 y 1000 (la pieza y el despiece quedan bajo el pliegue). Las rehace
  `pwsh -NoProfile -File out/paridad-cli-app/capturas.ps1 -Bin <carpeta con redes.exe y redes-app.exe> -Destino <carpeta> -Commit <sha>`;
  las compara `python out/paridad-cli-app/comparar.py <A> <B>` (píxeles y árbol). Dos pasadas de
  `main` salen idénticas (determinista).
- Verificado (ticket 01): `scripts/check.ps1` VERDE; `mutar.ps1 -Comprobar` (1224 patrones
  aplican) y `-Solo` de las 19 mutaciones del código tocado, todas detectadas; capturas «después» con
  el binario de la rama en `out/paridad-cli-app/despues-01/`: `comparar.py antes despues-01` da las 11
  iguales píxel a píxel y con el mismo árbol (CA-25 para el 01).
- Siguiente: ticket 02.
- 17/12, orquestador: la línea de `cli_equals_app.rs` del ticket 01 (solo cambia la ruta del import, no lo que afirma) se acepta como parte de mover el módulo; va a la lista «Tests existentes que cambian» de la spec en el cierre. Las dependencias reales de `piece_labels` en el núcleo (bake, biblioteca, breakdown, catalogue, model) se aceptan: `capas-sin-ciclos` en verde.
- Hecho (ticket 02): bajan al núcleo, reexportados en `api`: `inspector_values` (módulo nuevo:
  `flume_function`, `object_history` + `history_label` + `history_line` + `HISTORY_ROWS` +
  `NO_HISTORY`, `terrain_counts` → `TerrainCounts { points, grid_nodes }` con `rows()`,
  `survey_density_text`), `cantidades::node_weight_text`, `perfil::collector_through`,
  `NetworkLayer::key`/`from_key` (`agua|saneamiento|comun` desde `Category::key`, D-1 (a)) y
  `terrain_quality::survey_density_at` + `SPARSE_MASK_SIDE`. La densidad en un punto cuenta los
  puntos de su hectárea en una pasada y, si no hay ninguno, mira solo los triángulos del índice de
  `z_at` alrededor de la celda (`Terrain::triangles_near`); la máscara y la consulta comparten
  `MaskGrid` (mismas cuentas). La app (inspector, tira de perfil, barra lateral) los usa por `api`.
  Pruebas que viajan de la app al núcleo con el mismo nombre (solo cambia la llamada, para la spec
  «Tests existentes que cambian»): `the_inspector_weighs_only_with_a_declared_density` (→
  `cantidades.rs`, gana una línea: densidad sin fuente), `the_inspector_counts_the_grid_nodes_of_the_terrain`
  y `a_flume_shows_the_function_the_design_declares_or_a_dash` (→ `inspector_values.rs`, ahora
  `terrain_counts(t).rows()` y `flume_function`). Las pruebas nuevas de la densidad van en
  `terrain_quality/point_density/tests.rs` (archivo nuevo, `#[path]`): `terrain_quality/tests.rs` no cambia.
  `regresion.py diff` sobre el commit f51ed193 marcó ese archivo como modificado; el commit siguiente lo devuelve a
  como estaba.
- Pruebas nuevas: densidad en un punto igual a la máscara (rejilla de sondas, umbral estricto y laxo,
  máscara fina y gruesa), en cada nodo de la cadena, celda a celda igual a `mark_triangle`, y REN
  (cuántos triángulos examina); colector por nodo/tramo/inexistente; historial (orden, etiquetas,
  tope, borrado); nombres de red; en la app, la red de cada objeto de la cadena = su capa del árbol.
- Verificado (ticket 02): `mutar.ps1 -Comprobar` (1234 patrones); `-Solo` de las 14 del código
  tocado (4 reapuntadas: `terreno-sin-malla`, `aforador-funcion-deducida`, `inspector-peso-sin-fuente`,
  `inspector-sin-historial`; 10 nuevas), todas detectadas (`densidad-punto-sin-centroide` sobrevivió
  la primera vez: prueba nueva `a_spot_is_marked_by_the_same_cells_as_the_mask`). Capturas CA-25 con el release de la rama: las 11 de `capturas.ps1` en
  `out/paridad-cli-app/despues-02/` y tres más con la capa Densidad (`--densidad 50` y `10` con
  VL-111, `10` con AF-001) tomadas también con el binario de `main` (`bin-main`, 8c2d4fbc) en
  `antes-02/` y con la rama en `despues-02-densidad/`: `comparar.py` da las 14 iguales píxel a
  píxel y con el mismo árbol. `scripts/check.ps1` VERDE (el paso documentos pedía evidencia de la
  cifra de duración de la línea «Verificado (ticket 01)»: se quitó la cifra).
- Siguiente: ticket 03.
- 17/12, orquestador: las tres pruebas del ticket 02 que pasan de la app al núcleo con el mismo nombre y lo mismo que afirman (`the_inspector_weighs_only_with_a_declared_density`, que además gana una afirmación; `the_inspector_counts_the_grid_nodes_of_the_terrain`; `a_flume_shows_the_function_the_design_declares_or_a_dash`) se aceptan como movidas; el ticket 12 las añade, con la línea de `cli_equals_app.rs` del 01, a «Tests existentes que cambian» de la spec. La densidad con 5 millones de puntos la mide el ticket 11.
- Hecho (ticket 03): primer paso, el `--tree` de `inspector-latitud` es un grupo con la clave y
  tres etiquetas (rótulo, número, unidad); sin una clave, una fila de `value_row` sale como tres
  etiquetas sueltas. Se fija sin tocar Rune: el texto de una fila es lo que sigue al rótulo, el
  número y la unidad unidos por un espacio (o el número solo), inverso exacto de `split_unit`
  (prueba `a_value_parted_for_painting_reads_back_whole`). Claves nuevas en la app (inspector.rs y
  `piece_line_rows` en main.rs), listadas en docs/04: geometría del nodo y del tramo, medidas
  (`inspector-medida-<clave>`), `inspector-dibujo`, `pieza-valor-<i>` y `pieza-forma-<i>` (por
  orden: `PieceLine` no trae su parámetro y añadírselo cambiaría las pruebas movidas en el 01;
  además «tipo de junta» sale en las dos listas de TB-112), `inspector-atributos` (encabezado en
  mayúsculas, como se pinta), `historial-<revisión>` y `historial-ninguno`, filas del proyecto y del
  terreno y `proyecto-procedencia-<i>` (dos fuentes dan la misma clave `fuente` en
  `provenance_rows`). Ninguna clave existente cambia.
- Pruebas nuevas en `crates/redes-app/src/inspector/value_keys_tests.rs` (archivo nuevo;
  `inspector/tests.rs` no cambia): CA-24 base para VL-111 (con su pieza y dos entradas de
  historial en memoria), TB-112, TB-112 sin referencia de Z (`inspector-dibujo`) y sin selección;
  cada una compara el texto bajo cada clave con el de la función del inspector, y exige que todo
  texto de la tarjeta esté bajo una clave, sea el rótulo de un valor con clave o sea presentación
  (encabezados, panel de observaciones, ayuda) y que ninguna clave se repita. Ninguna prueba ajena
  cuenta claves del `--tree` de forma que cambie (`the_card_keeps_everything_the_panel_showed` mira
  un subconjunto): ninguna prueba existente cambia.
- Verificado (ticket 03): `mutar.ps1 -Comprobar` (1238 patrones); `-Solo` de las 4 nuevas
  (`inspector-desde-sin-clave`, `inspector-historial-clave-compartida`,
  `inspector-pieza-clave-compartida`, `inspector-terreno-sin-clave`) y de 3 existentes en las
  funciones tocadas (`inspector-tramo-sin-atributos`, `inspector-pierde-atributos`,
  `inspector-latitud-otra-fila`): todas detectadas (`out/paridad-cli-app/mutar-03.log`). CA-25
  con el release de la rama (árbol de trabajo sobre df468d61): las 11 de `capturas.ps1` en
  `despues-03/` y una más sin selección (`--scene planta`, filas del proyecto) en
  `antes-03/` (binario de `main`) y `despues-03-planta/`. `comparar.py` da píxeles iguales en las 11
  y árbol distinto (ganan claves); `comparar-claves.py A B` (nuevo en `out/paridad-cli-app/`) da las
  12 iguales salvo claves nuevas: mismos elementos en el mismo orden (solo cambian `key` y el `#n`
  del `path` que pasa a nombrarse por su clave), mismas hojas de accesibilidad (rol, nombre, caja),
  y cada clave de antes con los mismos textos. La captura «sin-seleccion» de `capturas.ps1`
  muestra BC-001 (la escena `iso` elige el primer nodo); la de `--scene planta` es la que muestra el
  proyecto. `scripts/check.ps1` VERDE (`out/paridad-cli-app/check-03.log`; incluye
  `versioned_scripts::every_script_in_the_repo_is_replayed`); documentos.py `agents` y
  `mediciones` en orden tras escribir esta bitácora.
- Siguiente: ticket 04.
- 17/12, orquestador sobre el ticket 03: las capturas con sello «df468d61+ticket03» valen como evidencia del ticket; las de aprobación se rehacen en el ticket 12 con el commit que se revisa. Para el 10: la ficha de la CLI numera las líneas de pieza igual que `pieza-valor-<i>`/`pieza-forma-<i>`, y la guardia compara `inspector-atributos` sin distinguir mayúsculas.
- Hecho (ticket 04): `redes objeto ver --codigo X` (módulo `crates/redes-cli/src/objeto_ver.rs`,
  `command` `objeto.ver`) publica la ficha de D-0 que arma el núcleo (`object_card`, módulo nuevo,
  reexportado en `api::inspector`): cabecera (`codigo`, `tipo`, `familia`, `subtipo` por clave como
  `objeto lista`, `estado`, `red` `agua|saneamiento|comun`, y `desde`/`hasta` en un tramo) y las
  secciones `geometria`, `funcion`, `datos_importados`, `peso`, `atributos` y `sin_dato`, con la clave
  del inspector en cada fila. Las filas salen de las funciones del inspector (`node_measures`,
  `link_lengths`, `link_fields`, `node_attributes`, `imported_data`, `node_weight_text`,
  `flume_function`, `latitude_longitude`); detrás de cada texto, el número que guarda el modelo con
  su unidad y su fuente (Este, Norte, cotas, DN y diámetro interior citan la entrega de la red, como
  los atributos, D63; latitud y longitud, «Este y Norte en <CRS> llevados a <datum>»; el peso, la
  fuente de la densidad). `height_reference_row` y el texto de `length_note` bajan de la app a
  `object_sheet` y la app los llama por `api` (mismo texto). Pruebas: binario real
  `crates/redes-cli/tests/objeto_ver.rs` (CA-01, 02, 03, 08, 11, 27, más ING y `ok:false` ⇔ salida
  ≠ 0 en cada llamada), núcleo `object_card/tests.rs` (en memoria: «—», sin CRS, orden de atributos,
  peso, función) y app `inspector/card_parity_tests.rs` (cada fila de la ficha de TB-112, TB-112 sin
  DN ni referencia, PZ-201, VL-111 y AF-001 con datos, peso y sin `funcion` es igual, texto a texto,
  al `--tree` del inspector bajo la misma clave). Ninguna prueba existente cambia. Golden de
  `redes esquema`: gana solo `objeto ver` con `--codigo` (11 líneas). `mutar.ps1`:
  `inspector-referencia-sin-fuente` se reapunta a `object_sheet.rs` (el código bajó) y 10 nuevas
  (`ficha-*`, `objeto-ver-otro-command`).
- Para la spec y el 10: sin `--codigo` la orden no corre con código 2 y el error de clap en stderr,
  sin sobre (como toda opción requerida de la CLI); CA-11 dice «ok:false con código 2» (duda al
  orquestador). La marca `attr-sin-dato` («sin dato en el origen» entre los atributos) no va en la
  ficha: es un rótulo; los atributos sin valor llevan `valor:null`. La cabecera (`inspector-codigo`,
  `-familia`, `-subtipo`, `-estado`) va en los campos de `data`, no como filas.
- Verificado (ticket 04): `mutar.ps1 -Comprobar` (1248 patrones aplican); `-Solo` de las 11 del
  código tocado, todas detectadas (`out/paridad-cli-app/mutar-04.log`). `scripts/check.ps1` VERDE
  (`out/paridad-cli-app/check-04.log`). Ejemplo de sobre de docs/04 tomado del binario sobre una
  copia de la cadena (TB-112: VL-111 → VL-112, DN 150).
- Siguiente: ticket 05.
- 17/12, orquestador sobre el ticket 04: CA-11 enmendado en la spec (sin `--codigo` sale 2 con el error de uso, como toda opción obligatoria; el sobre para errores de uso es UX-06, épica 14). Notas para el 10 anotadas: cabecera en `data`, `subtipo` por clave, `attr-sin-dato` fuera de la ficha.
- Hecho (ticket 05): la ficha de `objeto ver` se completa en el orden del inspector: `inspector-densidad`
  en la geometría (si hay terreno: pts/ha con el lado máximo de `vista_terreno.densidad` vigente,
  nombrado en `fuente`; fuera de la superficie `null` y «—»), `dibujo` (`dibujo-nota-<i>`; la
  discrepancia del apoyo con `valor` en m con signo y su fuente, D149, sin corregir), `fichas`
  (`ficha-archivo`, `ficha-tema-<archivo>`, con `--fichas` y la carpeta por omisión de `redes ficha`),
  `elemento` (filas del inspector y `data.elemento`: `encontrado` true/false con lo pedido, `null`
  sin elemento; un tramo no lleva el campo), `despiece` (cantidad y peso con los 6 decimales de
  `cantidades --grupo despiece`), `pieza` (`pieza-biblioteca`, `valor` el modelo), `catalogo`
  (solo con catálogos; accesorios y tramos), `pieza_horneada` (`pieza-valor-<i>`, `pieza-forma-<i>`,
  `pieza-fuente`), `procedencia` (`procedencia-<i>` y `procedencia-sin-dato`, que deja la sección
  `sin_dato` del 04) e `historial` (6 entradas, `historial-<rev>` o `historial-ninguno`). El núcleo
  gana `CardContext` (carpeta de fichas y lado de la densidad; `object_card` recibe `ctx`),
  `CardElement`, `NO_ELEMENT` y los textos que antes armaba la app (`element_source_line`,
  `drawing_note_line`, `catalogue_title_line`, `no_catalogue_line`, `piece_source_line`,
  `delivery_line`); `SheetLine` y `topic_sheets` bajan de `sheet_link` a `family_sheet`; `validar`
  expone `support_discrepancy` y `SUPPORT_DISCREPANCY_SOURCE`. La app los usa por `api` (mismos textos).
- Pruebas nuevas: binario real `objeto_ver.rs` CA-04, 05, 06, 07, 09, 10; núcleo `object_card/tests.rs`
  (elemento no encontrado, catálogo solo con catálogos, historial, densidad con lado vigente sobre
  un terreno de 4 esquinas, filas del despiece); app `card_parity_tests.rs` (VL-111 fijada, VL-110 con
  y sin pieza, elemento no encontrado, AX-001 con y sin catálogo, capa Densidad encendida). Las
  pruebas de `sheet_link` no cambian (usan `SheetLine` reexportado). Cambian pruebas del 04 (mismo
  cambio): la regla «valor null ⇒ el texto empieza por —» pasa a «contiene —» en
  `assert_every_figure_sourced` (CLI) y en `every_figure_of_the_chain…` (núcleo), porque la línea del
  despiece sin cantidad dice «descripción: — u (motivo)»; las llamadas a `object_card` ganan `ctx`.
- Datos: la cadena ya trae su terreno (malla GLO-30) y el catálogo PVC para agua; CA-07 y CA-10 se
  prueban sobre ella sin importar nada. VL-110 en la cadena horneada no tiene notas de respaldo: las
  pruebas le quitan la pieza en la copia para verlas.
- Golden de `redes esquema`: gana solo `--fichas` de `objeto ver` (5 líneas).
- REN (para el 11): `objeto ver` en release sobre una copia de la cadena, 5 corridas de punta a
  punta: PZ-201 mediana 22 ms, VL-111 21 ms, TB-112 21 ms (out/paridad-cli-app/evidencia/ren-05.txt).
- Verificado (ticket 05): `mutar.ps1 -Comprobar` (1261 patrones aplican); `-Solo` de las 13 nuevas
  (`ficha-discrepancia-*`, `ficha-elemento-*`, `ficha-catalogo-sin-catalogos`, `ficha-densidad-*`,
  `ficha-fichas-*`, `ficha-despiece-otro-redondeo`, `ficha-peso-despiece-sin-fuente`,
  `ficha-sin-dato-perdido`, `ficha-historial-otro-objeto`) y de 3 reapuntadas al núcleo
  (`inspector-ficha-callada`, `inspector-tema-callado`, `app-fuente-vacia`): todas detectadas
  (`out/paridad-cli-app/mutar-05.log`). `scripts/check.ps1` VERDE (`out/paridad-cli-app/check-05.log`).
- Siguiente: ticket 06.
- 17/12, orquestador sobre el ticket 05: aceptados `data.elemento` (aditivo en la cabecera del nodo), la ficha con la ruta en `valor` y el estado en `texto`, y la densidad publicada siempre que hay terreno (la guardia del 10 compara con la capa Densidad encendida). Los cambios en pruebas del ticket 04 son de esta misma feature.
- Hecho (ticket 06): `redes proyecto historial [--codigo X] [--limite N]` (módulo
  `crates/redes-cli/src/historial.rs`, `command` `proyecto.historial`): `data.entradas` del journal,
  la más nueva primero, cada una con `revision`, `cuando`, `usuario` (`null` si el journal no lo
  anotó, D2), `op` y `comando` (el `Comando` serializado como lo guarda el journal), más `codigo`,
  `total` (todas las que corresponden) y `truncado`. `--limite` 100 por omisión; 0 o negativo
  (`--limite -1` se admite como número) → `E_ARG_INVALID`, código 2. Con `--codigo` usa
  `api::inspector::object_history` (el predicado del inspector, bajado en el 02) sin tope y recorta
  con `--limite`; lee solo el journal, así que un código ya borrado lista sus entradas.
  `writes_files_while_running` nombra `Historial` como de solo lectura y la pista de
  la orden sin cerrojo la nombra. El error del límite sale de `ErrorCode::ArgInvalid` (guardia
  `codes_in_their_table`). Ningún cambio en el núcleo.
- Pruebas nuevas: binario real `crates/redes-cli/tests/historial.rs` (CA-12 con la copia de la cadena
  observada, cerrada, aprobada y fijada, y el tope de 100 con 120 entradas; CA-13 contra
  `object_history`, lista vacía, código renombrado fuera del proyecto; CA-14 el `comando` de
  `asignar_elemento` en un lote sobre otra copia deja el mismo `elemento` del nodo, `elementos` y
  entrada; CA-27 en carpeta de solo lectura; SEG usuario solo si el journal lo trae, con escape de
  terminal, y ruta de otra máquina emitida como texto) y app `card_parity_tests.rs`
  (`the_object_history_of_the_cli_is_the_inspector_s`: el binario con `--codigo VL-111 --limite 6`
  y el `--tree` del inspector dan las mismas claves `historial-<rev>` en el mismo orden, con 8
  cambios de VL-111 y uno de TB-112 en medio). Ninguna prueba existente cambia.
- Golden de `redes esquema`: gana solo `proyecto historial` con `--codigo` y `--limite` (16 líneas).
- Para el 12/docs/22: D154 (las órdenes de lectura no son `op` nuevos) aún no está en docs/22; el
  `--codigo` del historial distingue mayúsculas (mismo predicado que el inspector), a diferencia de
  `objeto ver`.
- Verificado (ticket 06): `mutar.ps1 -Comprobar` (1271 patrones aplican); `-Solo` de las 10 nuevas
  (`historial-*`: orden, truncado, límite 0, escritora, command, usuario, total, código ignorado,
  tope de 100, comando recortado), todas detectadas (`out/paridad-cli-app/mutar-06.log`).
  `scripts/check.ps1` VERDE (`out/paridad-cli-app/check-06.log`).
- Siguiente: ticket 07.
- 17/12, orquestador sobre el ticket 06: D154 («las órdenes de lectura no son `op` nuevos») entra en el ticket 12. `proyecto historial --codigo` debe tratar el código como el resto de la CLI, sin distinguir mayúsculas (D11): si el objeto está vivo se usa su código canónico y la igualdad con el inspector se mantiene; si no, se compara sin mayúsculas contra el journal. Lo hace el ticket 11 (entradas), con su prueba.
- Hecho (ticket 07): `redes terreno aspecto` (grupo nuevo `terreno`, módulo
  `crates/redes-cli/src/terreno.rs`, `command` `terreno.aspecto`). Sin opciones: `data.aspecto` con
  todos los campos de `vista_terreno` (también los por omisión; `rampa_cota_min`/`max` como `"auto"`
  cuando siguen al terreno) y `data.densidad` (`lado_max_m` vigente y `triangulos_largos`, `null` sin
  terreno). Con opciones (las 17 de la spec) parte de `effective_terrain_look`, cambia solo lo pedido,
  valida y, si difiere, aplica un `aspecto_terreno` por `api::aplicar`; guarda el único `save` de
  `run`. Igual → `cambiado:false`, sin revisión ni journal; `--dry-run` da el aspecto resultante.
  `si|no` es un `ValueEnum` (mal escrito: error de uso de clap, código 2 sin sobre, como CA-11);
  `--rampa` y `--rampa-min/max` se leen como texto para que una rampa desconocida o una cota ilegible
  den `E_ARG_INVALID` en el sobre. `writes_files_while_running` nombra `Terreno` como no escritora
  (sin cambios corre sin cerrojo; un cambio sin cerrojo se rechaza como toda orden que guarda); la
  pista de `W_SIN_CERROJO` la nombra.
- Núcleo: una sola tabla de rangos en `base/terrain_look.rs` (`LookRange`, `LOOK_RANGES`, una
  constante por campo); `sanitised` (saneo al leer, sin cambio de comportamiento) y la nueva
  `TerrainLook::validated` (estricta: rechaza fuera de rango, NaN/inf y `rampa_cota_min` >
  `rampa_cota_max`, con `LookOutOfRange { field, value, admitted }`) leen de ella. Exportados en
  `api::terreno::rangos`. `terrain_quality::long_triangle_count` cuenta con el mismo predicado
  (`is_long`) que `SparseMask::build` sin armar la máscara (`api::terreno::calidad`).
- Pruebas nuevas: binario real `crates/redes-cli/tests/terreno_aspecto.rs` (CA-15 con el conteo igual
  al de `SparseMask` con 50 y 10 m; CA-16 CLI; CA-17 iguales, `--dry-run` y 13 rechazos con su rango
  en la pista; CA-27 en carpeta de solo lectura), corridas primero en rojo (las 4 fallaban sin la
  orden); núcleo `base/terrain_look/tests.rs` (archivo nuevo: rechazos y bordes de cada rango, rampa
  invertida, propiedad «lo saneado lo admite la validación y lo admitido no lo toca el saneo», nombres
  de la tabla = los del `.redes`) y `ca_15_the_long_triangles_are_the_legend_s` en
  `terrain_quality/point_density/tests.rs` (archivo del ticket 02); app `cli_equals_app.rs`
  (`ca_16_the_contours_chip_and_terreno_aspecto_leave_the_same_project`: chip `curvas-si` y guardar =
  `--curvas si`, mismo comando y documento salvo fechas; el aspecto leído = `terrain_look` del panel; y
  con Densidad a 10 m, los textos de la leyenda = `lado_max_m` y `triangulos_largos` de la CLI).
  Ninguna prueba existente cambia (en `cli_equals_app.rs` solo se añade una prueba y dos ayudantes).
- Golden de `redes esquema`: gana solo `terreno aspecto` con sus 17 opciones (91 líneas).
- Verificado (ticket 07): `mutar.ps1 -Comprobar` (1283 patrones aplican); `-Solo` de las 12 nuevas
  (`aspecto-*`: dos ajustes, guarda sin cambio, opacidad recortada, `auto` como 0, otro umbral, escritora,
  otro command, guardado en `--dry-run`, rango sin opacidad, rampa invertida, saneo con otro rango,
  todos los triángulos), todas detectadas (`out/paridad-cli-app/mutar-07.log`).
  `scripts/check.ps1` VERDE (`out/paridad-cli-app/check-07.log`). Una corrida anterior cayó en
  `atomic_file::tests::a_chain_of_short_project_holds_does_not_time_out` (`E_IO_LOCKED` del mismo
  dueño, prueba de tiempos ajena a este ticket; sola pasa 3 de 3 y la corrida siguiente salió verde;
  log en `out/paridad-cli-app/check-07-flaky.log`): candidata a hallazgo de fiabilidad.
  Tras el check se corrigió la ayuda del grupo `terreno` (un carácter de control en lugar de la v de `vista_terreno`; el golden no lista la ayuda de los grupos): formato, `golden_esquema`, `esquema`, `contrato` y `terreno_aspecto` de nuevo en verde.
- Siguiente: ticket 08.
- 17/12, orquestador sobre el ticket 07: aceptados el error de uso de clap para `si|no` mal escrito (criterio de CA-11) y los campos `densidad.triangulos_largos`, `cambiado`, `guardado`, `dry_run` (el 10 los fija en PARIDAD); azimut [0, 360) al validar. La prueba inestable de `atomic_file` va al registro como preexistente (`…-r0-FIA-01`).
- Hecho (ticket 08): primer paso, commit 2c6ddf05: `contrato.rs` gana
  `ca26_objeto_lista_y_proyecto_info_keep_their_fields`, que fija nombres, tipos y orden (el de
  salida, que es alfabético: serde_json sin `preserve_order`; se leen con un `Ordered` que conserva
  el orden escrito) de `objeto lista` (nodo y tramo) y `proyecto info` (con `revision_objetos`,
  `terreno`, `catalogos[0]` y `fuentes[0]`); verde sobre el código de hoy, igual al de `main` en
  esas dos órdenes. Después se le añadieron los campos nuevos en su sitio (`red` entre `nota` y
  `subtipo`/`referencia_z`, `capas` entre `bbox` y `catalogos`, `nodos_malla` entre `huecos` y
  `nombre`) y el contrato de `capas`. Ninguna afirmación existente de `contrato.rs` cambia.
- `objeto lista` baja a `crates/redes-cli/src/objeto_lista.rs` (mismos campos, más `red` =
  `NetworkLayer::of(familia).key()`); `--red agua|saneamiento|comun` (sin distinguir mayúsculas;
  otra → `E_ARG_INVALID`, código 2, la pista nombra las tres) y `--codigo-prefijo` (trim +
  minúsculas, como `search.rs` de la app), combinables con `--familia` y `--estado`; `total`
  cuenta lo filtrado. `proyecto info` gana `capas` (`NetworkLayer::counts`, núcleo, nuevo: la app
  llama a él desde su `network_counts`, que queda como envoltorio y conserva su prueba) y
  `terreno.nodos_malla` (`terrain_counts(t).grid_nodes`). `perfil --colector X` resuelve con
  `collector_through` y sigue el camino de `--tramos`; con `--tramos` o `--desde/--hasta` →
  `E_ARG_INVALID`, código 2, en el sobre (no `conflicts_with` de clap como decía el plan: el ticket
  pide `ok:false`); la pista de `perfil` nombra ahora las tres formas.
- Pruebas nuevas: binario real `crates/redes-cli/tests/lista_info_perfil.rs` (CA-18, CA-19 con la
  cadena y con `proyecto demo`, terreno sin malla → `null`; CA-20 con CL-303 y PZ-304; CA-27 en
  carpeta de solo lectura), corridas primero en rojo (las 4 fallaban: `out/paridad-cli-app/rojo-08.log`);
  app `cli_reads_as_app.rs` (códigos por red = árbol, `capas` = `capa-*-cuenta`, `nodos_malla` =
  fila `terreno-nodos-malla`, `--colector` = tira de perfil al elegir el tramo y el pozo); núcleo
  `the_layers_count_only_the_live_objects` (añadida al final de `view.rs`, módulo de pruebas).
- Golden de `redes esquema`: gana solo `--red` y `--codigo-prefijo` de `objeto lista` y
  `--colector` de `perfil` (15 líneas). Las opciones de antes conservan su ayuda (vacía).
- Para el 10/12: PZ-202 de la cadena no tiene tramos (`perfil --colector PZ-202` da
  `E_STATE_NOT_FOUND`, «el nodo no tiene tramos»; la tira de la app no muestra perfil). Con
  `--colector X --desde P` sin `--hasta` sale el error de uso de clap (`--desde` exige `--hasta`).
- Verificado (ticket 08): `mutar.ps1 -Comprobar` (1294 patrones aplican; `cli-lista-longitud-siempre-en-planta`
  reapuntada a `objeto_lista.rs`, el código se movió sin cambiar); `-Solo` de las 11 nuevas
  (`lista-*`, `info-*`, `capas-cuentan-borrados`, `perfil-colector-*`) y de la reapuntada, todas
  detectadas (`out/paridad-cli-app/mutar-08.log`). `scripts/check.ps1` VERDE
  (`out/paridad-cli-app/check-08.log`).
- Siguiente: ticket 09.
- 17/12, orquestador sobre el ticket 08: aceptados la exclusión de `--colector` resuelta en el sobre (no con clap), `red` en orden alfabético del JSON, `--red` sin distinguir mayúsculas y la pista de `perfil` con las tres formas.
- Hecho (ticket 09): `redes proyecto rescate` (módulo `crates/redes-cli/src/rescate.rs`, `command`
  `proyecto.rescate`, sin opciones: la ruta sale de `api::ruta_de_rescate` del `.redes` abierto).
  Lee con `api::leer_rescate` (la validación de un `.redes`); `data`: `existe`, `archivo`,
  `revision_base`, `revision_redes`, `recuperable`, `cambios` (revisiones sobre la base) y
  `diferencias` con la forma de `proyecto diff` (`a` el `.redes`, `b` el rescate, `Opciones` por
  omisión). Sin rescate: `existe:false`, nulos y `ok:true`; ilegible: `ok:false` con el código de
  leerlo (`E_FMT_PARSE`, `E_PROJ_SCHEMA`), salida ≠ 0. Un rescate de otra revisión también lleva
  sus `diferencias` frente al `.redes` vigente. `writes_files_while_running` lo nombra como de
  solo lectura y la pista de `W_SIN_CERROJO` lo cita. Núcleo: la regla de la ventana baja a
  `RescueFile::recoverable` (`rescue.rs`); `rescue_window::on_opening` la llama (se quita
  `is_current`). `diff.rs` de la CLI separa `comparison(Side, Side, &Opciones)` de la lectura de
  los dos archivos; `api::diferencias` exporta `Diff`. D148 enmendada en docs/22 (D-2 (a)).
- Pruebas nuevas: binario real en `crates/redes-cli/tests/rescate.rs` (archivo existente; su
  prueba CA-08 no cambia, solo el comentario del módulo): CA-21 recuperable (rescate escrito por
  `api::escribir_rescate` con una observación y una aprobación; `diferencias` = `proyecto diff` del
  `.redes` contra el proyecto rescatado guardado aparte), de otra revisión, ausente, ilegible (dos
  casos); SEG sin opción de ruta (`--archivo` → uso, código 2); CA-27 en carpeta de solo lectura;
  huella de todos los archivos de la carpeta (sin el cerrojo) antes y después en cada una. Núcleo:
  `ca21_a_rescue_is_recoverable_only_from_the_revision_on_disk`. Corridas primero en rojo (5 de 7
  fallaban: subcomando desconocido). Ninguna prueba existente cambia.
- Golden de `redes esquema`: gana solo `proyecto rescate` sin argumentos (5 líneas).
- Verificado (ticket 09): `mutar.ps1 -Comprobar` (1299 patrones aplican); reapuntadas
  `rescate-abrir` (las dos sobre `is_current` → `rescue.rs` del núcleo, pruebas de la app) y
  `historial-escribe` (el `matches!` se partió en líneas); `-Solo` de las 5 nuevas
  (`rescate-recuperable-sin-base`, `rescate-cli-recuperable-sin-base`,
  `rescate-ilegible-como-ausente`, `rescate-diff-consigo-mismo`, `rescate-escritora`), de
  `historial-escribe` y de las 7 `rescate-abrir`: todas detectadas
  (`out/paridad-cli-app/mutar-09.log`, `mutar-09-app.log`). `scripts/check.ps1` VERDE (`out/paridad-cli-app/check-09.log`).
- Para el orquestador: SEG del ticket pide rechazar un rescate «más grande que el límite de un
  `.redes`», pero abrir un `.redes` no tiene límite de tamaño (`project_io::load_from` lo lee
  entero); no se inventó uno. Y `proyecto rescate` toma el cerrojo de lectura como `info` e
  `historial` (crea `.cerrojo` si no existe; sin poder tomarlo corre con `W_SIN_CERROJO`, CA-27).
- Siguiente: ticket 10.
- 17/12, orquestador sobre el ticket 09: el criterio SEG del límite de tamaño del rescate se quita de este cambio (abrir un `.redes` no tiene límite hoy; inventar uno solo para el rescate afectaría a la app y a D148): ticket aparte para la épica 14, un límite común para `.redes` y rescate. Aceptado que `proyecto rescate` tome el cerrojo como `info` e `historial` (lo exige CA-27); rescate y `.redes` quedan idénticos byte a byte.
- Hecho (ticket 10): guardia PARIDAD en la app, solo pruebas (`crates/redes-app/src/paridad.rs` y
  `paridad/tests.rs`). Tabla `PARIDAD` de 206 filas (165 claves exactas, 40 prefijos de familias de
  claves como `attr-`, `historial-`, `perfil-pozo-`, y una para los códigos de objeto del árbol):
  20 `op`, 23 órdenes que hacen lo del botón, 22 filas de `objeto ver` (fila de la ficha con la misma
  clave, «fuente: …» de esa fila, o la cabecera de `data` dicha con las palabras de la ventana), 15 de
  `proyecto info` con puntero JSON, 4 decididas (deshacer y rehacer, `docs/25 §2.2`) y 122
  presentaciones con su motivo (30 son los diez «⌄» de la cinta con su disparador y su panel).
  `OP_COMMANDS` da a cada uno de los 17 `op` de `COMMAND_SPECS` su orden propia (ninguno solo lote).
  Estados de referencia: sin selección; VL-111 fijada; TB-112 con una observación abierta (para
  `btn-cerrar-obs-1`); AX-001 con catálogo; AF-001; la capa Densidad a 10 m con VL-111; la búsqueda
  abierta; y «todo encendido» (`proyecto cadena --ortofoto-sintetica 5
  --superficie-proyectada-sintetica`, curvas, densidad, suavizado y ortofoto con `terreno aspecto`,
  umbral de validación guardado, «Validar» y «Obras: todas» pulsados), que hace falta para que
  existan los desplegables de superficies, ortofoto, curvas, densidad, suavizado, obras y hallazgos.
  Cada estado con sus cuatro pestañas y la tabla del perfil; sin selección y «todo encendido», además
  cada «⌄» de `ribbon::DROPS`. Atajos: se pulsan todas las letras, cifras y teclas con nombre con y
  sin Ctrl, Mayús y Alt sobre `keyboard::on_key`, y cada una que toma tiene fila (`tecla-ctrl+s`…).
- Pruebas (8): `ca22_every_key_of_the_window_has_its_row` (y una lista de claves que cada estado debe
  haber puesto en pantalla), `ca22_a_new_button_without_its_row_fails_the_guard` (la ventana con un
  botón más), `ca23_every_route_of_the_table_exists` (`redes esquema` una sola vez, D# de docs/22 y
  apartado de docs/25 leídos del repo), `ca23_the_guard_sees_a_broken_route`,
  `ca23_an_op_without_its_own_command_fails_the_guard`, `ca24_every_datum_of_the_window_is_its_command_s_text`
  (corre `objeto ver --codigo` y `proyecto info` sobre el mismo `.redes` y compara carácter a carácter;
  `inspector-atributos` contra la ficha en mayúsculas), `ca24_no_value_of_the_inspector_escapes_the_comparison`
  (dentro del inspector, un texto que no se compara se nombra con su clave exacta) y
  `ca24_the_guard_sees_a_different_text`. Ninguna fila pendiente; ningún hueco de paridad: todo
  botón, atajo y dato tiene camino. `scripts/check.ps1` gana el paso «guardia PARIDAD» cuando cambian
  `redes-cli` o docs/22–25 sin `redes-app` (la guardia lee `redes esquema` y las decisiones). Ninguna
  prueba existente cambia.
- Siembra: un botón `cinta-sembrada` en la cinta y la fila Este con dos decimales; la guardia falló
  en `ca22_every_key_of_the_window_has_its_row` y `ca24_every_datum_of_the_window_is_its_command_s_text`
  (`out/paridad-cli-app/siembra-10.log`), retirada con `git checkout` (fila en determinismo.md).
- Verificado (ticket 10): `mutar.ps1 -Comprobar` (1309 patrones aplican); `-Solo` de las 10 nuevas
  (`paridad-*`: salta un hijo del árbol, salta una clave, presentación sin motivo, texto sin mayúsculas,
  texto sin espacios, `op` solo lote, decisión inventada, pendiente que pasa, clave sin fila que pasa,
  prefijo que gana a la exacta), todas detectadas (`out/paridad-cli-app/mutar-10.log`); cada una
  compila y la tumba una prueba de la guardia (`mutar-10-pruebas.log`). CA-25 con el release de la
  rama: las 11 de `capturas.ps1` en `despues-10/`; `comparar.py antes despues-10` da píxeles iguales
  en las 11 y `comparar-claves.py` «TODO IGUAL (solo ganan claves)». Tiempo de la guardia: sus 8
  pruebas tardan 7,8 s en depuración, con `redes esquema` corrido una vez
  (out/paridad-cli-app/evidencia/paridad-10.txt). `scripts/check.ps1` VERDE
  (`out/paridad-cli-app/check-10.log`); con `-Crates redes-cli` corre el paso «guardia PARIDAD» en
  33 s con la compilación del binario (out/paridad-cli-app/evidencia/paridad-10.txt) y sale VERDE.
- Para el orquestador: el paso clippy de `check` rápido cuenta 19 avisos distintos de `clippy::all`
  y la línea base dice 18; ninguno está en `paridad.rs` ni en `paridad/tests.rs` (no se buscó cuál
  subió); `check -Completo` fallaría por eso.
- Siguiente: ticket 11.
- 17/12, orquestador sobre el ticket 10: ratificada la traducción de la cabecera (rótulos de `redes esquema`, red y estado con mayúscula inicial) y las líneas «fuente: …» contra la `fuente` de la ficha; los datos fuera del inspector quedan como presentación con su orden en el motivo (CA-24 solo pide el inspector). El aviso de clippy::all que pasa de 18 a 19 lo busca y arregla el ticket 11 (lo introdujo este cambio; la línea base solo baja).
- Hecho (ticket 11): prueba transversal con el binario real `crates/redes-cli/tests/lectura_hostil.rs`:
  CA-27 (las diez lecturas de CA-27 sobre la cadena, `terreno aspecto --curvas` igual al vigente
  incluido, dejan la carpeta entera igual byte a byte, y en carpeta de solo lectura dan `ok:true` con
  `W_SIN_CERROJO`); CA-28 (PZ-201 con un atributo y una clave con controles y escapes de terminal,
  una nota de 100 000 caracteres como atributo y como observación con su entrada del journal, un
  usuario hostil y dos `receta` del journal: una ruta de otra máquina y un archivo que existe fuera
  del proyecto, retenido sin compartir mientras corren las órdenes; la ficha y el historial dan JSON
  válido, sin controles crudos, con cada texto entero, las rutas como texto y sin el contenido del
  archivo); códigos hostiles (10 000 caracteres, rutas, escapes, letras de ancho completo, acento
  combinado) → `E_STATE_NOT_FOUND` en `objeto ver` y lista vacía en el historial; `--limite`
  `i64::MAX` lista todo, uno más es error de uso (código 2) y 0 o `i64::MIN` `E_ARG_INVALID`; un
  `.redes` anidado un millón de niveles o cortado y un rescate anidado dan `ok:false` con su código
  en las diez lecturas, sin pánico y sin tocar nada. `ok:false` ⇔ salida ≠ 0 y ningún pánico en
  cada llamada.
- Encargo (a), D11: `proyecto historial --codigo` busca el código sin distinguir mayúsculas
  (`api::inspector::typed_code_history`, núcleo, nuevo: con el objeto vivo, su código y el predicado
  del inspector; si no, el journal sin distinguir mayúsculas ASCII, como el índice de códigos);
  `data.codigo` dice el código del objeto vivo o el tecleado. `is_about` recibe el predicado del
  código; `object_history` no cambia de firma ni de resultado. Prueba del núcleo
  `a_typed_code_is_found_without_regard_to_case` y en la CLI `ca28_hostile_codes_…`; corrida
  primero en rojo (`out/paridad-cli-app/rojo-11.log`: el historial con `vl-111` daba `codigo`
  `vl-111`).
- Encargo (b) y CA-29: fases nuevas del banco. `banco_ficha_e_historial_20k` (núcleo, corre en
  `check -Completo`: umbral 100 ms en release, 2 000 en depuración) y
  `banco_densidad_en_un_punto` (ignorada, a mano); `crates/redes-cli/tests/banco_lectura.rs`
  (ignorada, release, el binario de punta a punta con umbral 1 000 ms). Tres corridas
  (docs/changes/2026-12-17-paridad-cli-app/evidencia/11-rendimiento.md): abrir 110–114 ms,
  `objeto ver` nodo y tramo y `historial --codigo` 110–115 ms de punta a punta y menos de 1 ms
  después de abrir, y la densidad en un punto con 5 M de puntos, 26 ms. Nada se optimizó.
- Encargo (c): el aviso 19 de `clippy::all` era `bool_assert_comparison` en
  `crates/redes-cli/tests/objeto_ver.rs` (ticket 04, `assert_eq!(… .is_string(), true)`), pasado a
  `assert!` sin cambiar lo que afirma: vuelven a ser 18 (lista en `out/paridad-cli-app/clippy-11.txt`).
  Es una prueba de esta misma feature.
- Golden de `redes esquema`: no cambia. Ninguna prueba de otra feature cambia.
- Mutaciones: reapuntadas por el cambio de forma (sin cambiar qué rompen) `inspector-sin-historial`,
  `historial-sin-asignar-elemento`, `historial-orden-viejo-primero` y `historial-codigo-ignorado`;
  7 nuevas: `historial-codigo-con-mayusculas`, `historial-vivo-sin-su-codigo`,
  `historial-cli-codigo-tal-cual`, `ficha-texto-recortado` (la nota se corta a un largo fijo),
  `ficha-control-eliminado` (un control se elimina en vez de escaparse), `historial-nota-recortada` y
  `historial-control-eliminado`.
- Verificado (ticket 11): `mutar.ps1 -Comprobar` (1316 patrones aplican); `-Solo` de las 7 nuevas y
  las 4 reapuntadas y de `historial-sin-invertir`: todas detectadas
  (`out/paridad-cli-app/mutar-11.log`; `historial-nota-recortada` comprobada a mano: compila y la
  tumba la prueba CA-28). `scripts/check.ps1 -Completo` VERDE, con clippy::all en 18 y la guardia
  PARIDAD en las pruebas del workspace
  (docs/changes/2026-12-17-paridad-cli-app/evidencia/11-check-completo.txt).
- Para el 12: docs/21 recibe las cifras de evidencia/11-rendimiento.md con sus dos órdenes. El
  `data.codigo` de `proyecto historial --codigo` pasa a ser el código del objeto vivo (antes, lo
  tecleado): va a docs/04 con la nota de D11.
- Siguiente: ticket 12.
- 17/12, orquestador sobre el ticket 11: sí, la prueba de punta a punta de CA-29 (`banco_lectura.rs`) entra en `check -Completo` como paso propio, con su fila en `determinismo.md` (ticket 12). Aceptado `data.codigo` con el código del objeto vivo (igual que `objeto ver`); docs/04 lo dice en el 12.
- Hecho (ticket 12): prueba de feature `crates/redes-cli/tests/paridad_cli_app.rs::feature_paridad_cli_app_the_cli_reads_what_the_window_shows`
  (binario real, copia de la cadena con VL-111 fijada: `objeto lista --red agua --codigo-prefijo vl`,
  `objeto ver` de TB-112 y VL-111, `terreno aspecto` y `--curvas si`, `proyecto historial --codigo
  VL-111`, `perfil --colector PZ-304` y `proyecto rescate` con un rescate escrito por la fachada;
  CA-01, 04, 05, 12, 13, 15, 16, 18, 20, 21) y demo `demos/paridad-cli-app.tape` con los mismos pasos (el
  rescate lo arma como `scripts/demo.ps1` el de una demo de la app). El perfil va por PZ-304 (colector
  de saneamiento, como CA-20) y no por TB-112 como decía la sección Demo de la spec: los dos funcionan.
  Video `file:///C:/Users/Jonnathan/.fabrica/demos/redes/2026-12-17-paridad-cli-app/paridad-cli-app.mp4`
  con su `.commit` 1133d9f6, el último commit de código (la primera grabación, sobre af8a36cd, falló en el último paso:
  `Get-FileHash` no carga en la sesión de vhs; se cambió por una huella SHA-256 propia); fotogramas
  revisados, cada paso con su salida.
- `check -Completo` gana el paso propio «lecturas de punta a punta (CA-29, 20k tramos, release)»
  (`cargo test --release -p redes-cli --test banco_lectura -- --ignored --nocapture`) y su fila en
  `docs/fabrica/determinismo.md`.
- Capturas de aprobación de CA-25 con el release de 1133d9f6 (el último commit de código; desde ac2cc31f solo cambian pruebas) en
  `out/paridad-cli-app/final/`, cada una con su `.commit`: `comparar.py antes final` da las 11 iguales
  píxel a píxel y `comparar-claves.py` «TODO IGUAL (solo ganan claves)» (`evidencia/12-capturas-ca25.txt`).
- Spec: «Tests existentes que cambian» gana, como enmienda del cierre, lo que construir aceptó al
  paso (la línea de import de `cli_equals_app.rs` del 01, las tres pruebas movidas del 02 y las
  pruebas de esta feature que cambiaron en el 05 y el 11).
- Documentos: docs/02 (§4, §12.1 fila Paridad, §12.2 con las 55 órdenes de `redes esquema`), docs/04 (la
  CLI ya no dice «todo» sin excepciones: lo decidido y lo de presentación; `data.codigo` de `proyecto
  historial` con el código vivo, D11), docs/18 §PC (PC-01…PC-06 hechos, PC-07 límite de tamaño común
  para `.redes` y rescate a la épica 14), docs/21 §4.44 (cifras del 11), docs/22 D154, docs/23,
  ROADMAP fila 15 y `docs/fabrica/features.md`.
- CA-25 con prueba (lo pidió `documentos.py tests`: ningún test añadido lo nombraba):
  `inspector/card_parity_tests.rs::ca25_the_keys_of_main_keep_their_texts` compara las claves que la
  tarjeta tenía en `main` bajo `inspector-cuerpo` (VL-111 y TB-112, sacadas del `--tree` de
  `out/paridad-cli-app/antes/` a `inspector/ca25_claves_de_main.json`) con su texto de hoy, sobre la
  cadena copiada con sus piezas horneadas y VL-111 fijada (como `capturas.ps1`); el encabezado
  `historial` solo por presencia (lleva la fecha de fijar). Con un texto cambiado en el fixture falla.
- Verificado (ticket 12): `scripts/check.ps1 -Completo` VERDE sobre 1133d9f6, con la prueba de CA-25 y el
  paso nuevo de CA-29 (`evidencia/12-check-completo.txt`; antes, también VERDE sobre 5819dc02). La primera
  versión de la prueba de CA-25 copiaba archivos desde `card_parity_tests.rs` y la tumbó la guardia `io_ports`
  (`check` rápido): la copia pasó a `inspector/tests.rs` (`evidencia/12-check.txt`, VERDE). `documentos.py tests` «documentos en orden» (`evidencia/12-documentos-tests.txt`).
  `regresion.py diff` da 3 avisos (`evidencia/12-regresion.txt`), todos por la enmienda de la lista:
  (1) «Tests existentes que cambian» cambió después de aprobarse, lo que según la fábrica vuelve a
  la puerta 1; (2) `rescate.rs` modificado (solo el comentario del módulo, ticket 09) y (3) `#[ignore]`
  en `banco.rs` (fase nueva a mano del ticket 11) están ya en la lista enmendada, pero el script juzga
  contra la spec aprobada leída de git. Hasta que Jonnathan ratifique la enmienda, la compuerta de
  `revisar` lo verá en rojo. `mutar.ps1` completo del bloque no se corrió (cada ticket corrió
  `-Solo` sin sobrevivientes): queda para `revisar`.
- Siguiente: ratificar la enmienda de la lista (puerta 1) y revisar.
- 17/12, puerta 1 ratificada de nuevo por el orquestador con la regla de Jonnathan (acepta las recomendaciones): la lista ampliada de «Tests existentes que cambian» (pruebas movidas al núcleo, rutas de import, pruebas de esta misma feature, el comentario de `rescate.rs` y la fase ignorada de `banco.rs`). Los tres avisos de `regresion.py diff` son los esperados de esa enmienda (la herramienta compara con la primera spec aprobada) y `revisar` los trata así.
- 17/12, arreglo de la ronda 2 (verify.md, implementador nuevo):
  - B1: el saneo deja el azimut en [0, 360) también tras el redondeo (`rem_euclid` de `-1e-14` o
    `-1e-300` da exactamente 360: ahora 0; `base/terrain_look.rs`). `terreno aspecto` sin opciones no
    valida lo leído (`asks_nothing`), y con opciones parte del aspecto saneado y valida solo el
    resultado (`asked_look`). Rojo antes: `evidencia/r2-rojo-b1-nucleo.txt` (núcleo, `-1e-14` → 360)
    y `evidencia/r2-rojo-cli.txt` (binario: `terreno aspecto` con `-1e-14` daba `E_ARG_INVALID`).
    Pruebas: `terreno_aspecto.rs::a_read_azimuth_a_hair_under_zero_reads_and_takes_a_change` (binario
    real con `-1e-14`, `-1e-300` y 360: lectura `ok:true` con 0 y el `.redes` intacto, y `--curvas si`
    aplica), núcleo `an_azimuth_a_hair_under_zero_or_at_360_is_read_as_zero` y la propiedad del saneo con
    `-1e-14` y `-1e-300`; unitarias de `terreno.rs`.
  - B2: `scripts/check.ps1` (BOM conservado) gana el paso «binario redes» (`cargo build -p redes-cli`)
    antes de las pruebas siempre que entren `redes-app` o `redes-cli` (rápido y `-Completo`), y la
    «guardia PARIDAD» sin `redes-app` corre `paridad::`, `card_parity`, `cli_reads_as_app` y
    `cli_equals_app`. Siembra (`evidencia/r2-siembra-b2.txt`): con el `redes.exe` de `main` en
    `target\debug` y `deps`, `cargo test -p redes-app paridad::` da 5 de 8 en rojo; `check -Crates
    redes-app` lo recompila y sale VERDE; el binario queda el de la rama. Fila `paridad` y su siembra
    en `docs/fabrica/determinismo.md`.
  - Observación 1: pista en el rechazo de `api::aplicar` de `terreno aspecto` (`APPLY_HINT`);
    `WITHOUT_LOCK_HINT` nombra `objeto ver`; `perfil --colector` con un código que no es tramo ni nodo
    dice «'X' no es un tramo ni un nodo del proyecto» (`collector_through`); `proyecto historial
    --codigo` con un código ni vivo ni en el journal da la lista vacía con `ok:true` y el aviso nuevo
    `W_HISTORIAL_CODIGO_DESCONOCIDO` (tabla `historial::WARNING_CODES`, publicada en `redes esquema`:
    el golden gana 5 líneas), cuya pista nombra `objeto lista`. Rojo antes en `evidencia/r2-rojo-cli.txt`.
  - Observación 2: `api` deja de reexportar `history_label`, `TerrainCounts`, `WeightLine`,
    `LookRange`, `LOOK_RANGES`, `support_discrepancy`, `SUPPORT_DISCREPANCY_SOURCE` y
    `survey_density_at` (`codegraph impact`: ningún uso de producción fuera del núcleo; las pruebas de
    la CLI y `banco.rs` los leen por su módulo del núcleo, que D48 admite en pruebas). `object_card`
    pasa a `object_card_in(&dyn Storage, …)` (la de siempre llama con `DiskStorage`, como `find_sheet`)
    y lee la ficha y las de tema con `SheetLine::of_in` y `topic_sheets_in`; la CLI no cambia de
    llamada. Prueba `the_card_reads_its_sheets_from_the_storage_it_is_given` (fichas solo en memoria).
  - Observación 3: enmienda en la spec («Enmienda de la ronda 2») y en D154.
  - Observación 4: `rescate-ilegible-como-ausente` mutaba también la comparación (en `mutar.ps1` el 4.º
    argumento de `[regex]::Replace` es `RegexOptions`, no un conteo: reemplaza todas): el patrón
    se ancla a la lectura del rescate; compila y la tumba `ca21_an_unreadable_rescue_fails_with_its_code_and_stays`.
  - docs/18 §PC: PC-08…PC-12 (observación 5).
- Verificado (ronda 2): `mutar.ps1 -Comprobar` (1328 patrones aplican); `-Solo` de las 12 nuevas, de la
  arreglada y de las dos reapuntadas (`inspector-tema-callado`, `ficha-fichas-de-tema-perdidas`): todas
  detectadas (`evidencia/r2-mutar-solo.txt`); 30 del código tocado corridas como `mutar.ps1` y leído su
  `cargo`: las 30 compilan y las tumba una prueba (`evidencia/r2-mutacion-detalle.txt`). La UI no
  cambia (ninguna línea de `redes-app`): sin capturas nuevas de CA-25.
- Verificado (ronda 2, sobre 01b7badb): `scripts/check.ps1 -Completo` VERDE en 39,3 min, con el paso nuevo
  «binario redes» (`evidencia/r2-check-completo.txt`). Demo regrabada con `scripts/demo.ps1 paridad-cli-app`:
  `file:///C:/Users/Jonnathan/.fabrica/demos/redes/cambio-paridad-cli-app/paridad-cli-app.mp4`, `.commit`
  01b7badb (el aviso de árbol sucio era solo este archivo de evidencia sin commit); último fotograma revisado
  (`proyecto rescate` y las huellas iguales). El script guarda ahora en la carpeta `cambio-paridad-cli-app`
  (nombre de la rama); el video de 1133d9f6 sigue en `2026-12-17-paridad-cli-app/`.
