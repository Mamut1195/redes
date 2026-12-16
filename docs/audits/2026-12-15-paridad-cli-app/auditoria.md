# Auditoría: paridad CLI ↔ app (2026-12-15)

Pregunta: ¿puede un agente, solo con la CLI `redes`, hacer y consultar todo lo que hace y muestra
`redes-app`? (D23 en docs/22-decisiones.md:29; docs/product/VISION.md, «todo debe poder hacerse con
ellas»; docs/04-guia.md:406 lo afirma: «Todo lo que hace la app lo hace la CLI, y al revés».)

Método: lectura de código con codegraph y grep, sin compilar ni correr nada. Inventario de la app desde
`ribbon::actions()` (crates/redes-app/src/ribbon.rs:298), los grupos ricos de la cinta
(ribbon.rs:547, main.rs:2458), cada `on_press` de crates/redes-app/src, `keyboard.rs`, el inspector
(inspector.rs:30-866 y las filas de main.rs:1397-1672), búsqueda, árbol, barra lateral, perfil,
rescate y acciones del proyecto. Lado CLI: `Cmd` y subórdenes (crates/redes-cli/src/main.rs:87-667),
`COMMAND_SPECS` (crates/redes-core/src/base/command_spec.rs:59-236), los sobres de cada orden y
docs/04-guia.md.

Estados: **igual** (misma operación o mismo dato por el núcleo), **parcial** (existe, falta algo),
**falta** (sin camino en la CLI), **no aplica** (solo presentación o estado de la ventana).
«Leer el `.redes`» no cuenta como camino: es el archivo, no el contrato del sobre (`redes.envelope/1`).

## Tabla

Rutas cortas: `app/` = crates/redes-app/src, `cli/` = crates/redes-cli/src, `core/` = crates/redes-core/src.

### Cinta, pestaña Revisión, y revisión del objeto

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 1 | Aprobar objeto (cinta e inspector) | app/ribbon.rs:313-320, app/inspector.rs:253-255, app/observaciones.rs:57-62 | `objeto aprobar --codigo [--cerrar-todas]` (cli/observaciones.rs:18-24); op `aprobar_objeto` | igual | cli_equals_app.rs:1040 |
| 2 | Observar (texto del campo, o «Observado en revisión») | app/observaciones.rs:15, 30-43; app/ribbon.rs:321-328 | `objeto observar --codigo --texto [--ubicacion]` (cli/observaciones.rs:26-35); op `observar` | igual | La CLI exige texto; el texto por omisión de la app lo escribe el agente |
| 3 | Cerrar observación | app/observaciones.rs:46-55, 101 | `objeto cerrar-observacion --codigo --id [--texto]` (cli/observaciones.rs:37-46) | igual | |
| 4 | Reabrir | app/ribbon.rs:329-336, app/project_actions.rs:237-245 | `objeto reabrir --codigo` (cli/observaciones.rs:54-57) | igual | cli_equals_app.rs:1040 |
| 5 | Historial de observaciones (abiertas y cerradas) | app/observaciones.rs (panel, llamado en app/inspector.rs:472) | `objeto observaciones --codigo` (cli/observaciones.rs:48-51) | igual | |
| 6 | Aprobar proyecto | app/ribbon.rs:337-344, app/project_actions.rs:228-234 | `proyecto aprobar` (cli/main.rs:228) | igual | |
| 7 | Validar (umbrales del proyecto) | app/ribbon.rs:345-352, app/main.rs:1851, app/validacion.rs:40-52 | `validar` (cli/validar.rs:14-24) | igual | La CLI además tiene `--solo`, `--reglas`, `--guardar` |
| 8 | Recuento «N incumplen, N no evaluables» | app/validacion.rs:43-47, 461 | sobre de `validar` | igual | |
| 9 | Lista de hallazgos (Hallazgos ⌄) | app/validacion.rs:505 | `validar` → hallazgos (docs/04-guia.md:1161-1166) | igual | |
| 10 | Ir a un hallazgo (selecciona y encuadra) | app/validacion.rs:55-87 | — | no aplica | Cámara y selección; `objetos` y `ubicacion` ya van en el hallazgo |
| 11 | Filtro por estado (cinta y contadores) | app/ribbon.rs:575-606, app/sidebar.rs:225, app/search.rs:247 | `objeto lista --estado` (cli/main.rs:440-445, 2431) | igual | En la app solo oculta en la vista (D74) |
| 12 | Filtro por familia | app/search.rs:401-453 | `objeto lista --familia` (subcadena de la clave, cli/main.rs:2426) | igual | |
| 13 | Cuántos objetos deja el filtro | app/search.rs:197 | `objeto lista` → `total` (cli/main.rs:2463) | igual | |

### Cinta, pestaña Vista; teclado de vista

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 14 | Planta, Isométrica, Perfil | app/ribbon.rs:357-382 | `vista --azimut --elevacion` (cli/vista.rs:13-27), solo SVG | no aplica | Cámara |
| 15 | Encuadrar | app/ribbon.rs:383-390, app/search.rs:267 | — | no aplica | Cámara |
| 16 | Foco, tecla F, vista de revisión | app/ribbon.rs:391-398, app/keyboard.rs:77, app/review_view.rs:309 | — | no aplica | Cámara |
| 17 | Corte, Girar corte, Vertical ×N, Rayos X, Explosión, Salir del modo | app/ribbon.rs:403-458 | — (`perfil --exageracion` es otra cosa) | no aplica | Modos de dibujo |
| 18 | Capas Nodos y Edificios | app/ribbon.rs:464-485 | — | no aplica | |
| 19 | Capas por red y Terreno (ojo) | app/sidebar.rs:306, 317 | — | no aplica | |
| 20 | Tema oscuro/claro | app/ribbon.rs:486-501 | — | no aplica | |
| 21 | Rendimiento: adaptador, detalle, piezas | app/main.rs:3041-3096, app/detail.rs | — | no aplica | No cambia datos (docs/04-guia.md:108) |
| 22 | Aviso «sin tarjeta gráfica» | app/main.rs:2249 | — | no aplica | |
| 23 | Flechas para girar | app/keyboard.rs:82-89 | — | no aplica | |
| 24 | Barra de vidrio | app/ribbon.rs:757 | — | no aplica | Repite botones de Vista |

### Cinta, pestaña Terreno

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 25 | Lista de superficies | app/main.rs:2460, app/surfaces_panel.rs:163 | `superficie listar` (cli/superficie.rs:12, 80-81) | igual | |
| 26 | Superficie Visible/Oculta | app/surfaces_panel.rs:126 | — | no aplica | Solo la vista (docs/04-guia.md:708) |
| 27 | Superficie de referencia | app/surfaces_panel.rs:135-151 | `superficie referencia <nombre>`; op `elegir_superficie_referencia` | igual | cli_equals_app.rs:175 |
| 28 | Sombreado sí/no | app/main.rs:2547 | solo op `aspecto_terreno` en `aplicar --comandos` (core/base/command_spec.rs:229-235) | parcial | Sin orden propia; el lote lleva el objeto `vista_terreno` entero |
| 29 | Luz azimut y altura | app/main.rs:2556, 2562 | idem | parcial | idem |
| 30 | Rampa, cotas mín./máx., «Cotas del terreno», opacidad | app/main.rs:2581, 2622 | idem | parcial | idem |
| 31 | Ortofoto sí/no, opacidad, sola/con sombreado | app/main.rs:2694-2735 | idem | parcial | idem |
| 32 | Curvas sí/no, intervalo, maestra, rótulos | app/main.rs:2784-2825 | idem (y `exportar dxf --curvas` para CAD, cli/exportar.rs:47-53) | parcial | idem |
| 33 | Densidad sí/no y lado máximo | app/main.rs:2749-2754 | idem | parcial | idem |
| 34 | Vista suavizada | app/main.rs:2644-2649 | idem | parcial | idem |
| 35 | Leer el aspecto vigente (qué chip está encendido) | app/main.rs:1146-1159 (`terrain_look`) | ninguna orden lo devuelve: `proyecto info` no trae `vista_terreno` (cli/main.rs:1951-1998) | falta | Para cambiar un ajuste el agente necesita el objeto entero que no puede leer |
| 36 | Obras visibles: alcance, estilo, margen | app/main.rs:821-835, 2839, 2852 | — | no aplica | No se guarda (docs/04-guia.md:162) |
| 37 | Leyenda de la rampa (cotas, «·auto») | leyenda de la vista | — | no aplica | |
| 38 | Leyenda de densidad: umbral y triángulos que marca | docs/04-guia.md:182-183 | `importar topografia` → `calidad`, `W_TOPO_TRIANGULOS_LARGOS` (docs/04-guia.md:606), solo al importar | parcial | No se puede volver a pedir, ni con otro umbral |
| 39 | Leyenda de la ortofoto (archivo, m/px, CRS, sintética) | app/main.rs:2921 | `proyecto info` → `ortofoto` (cli/main.rs:1977-1984) | igual | |

### Cinta, pestaña Proyecto; archivo y sesión

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 40 | Guardar, Ctrl S | app/ribbon.rs:509-515, app/keyboard.rs:30, app/main.rs:463 | cada orden que cambia guarda una vez (crates/redes-cli/tests/canal.rs:153) | igual | Modelo distinto: la CLI no tiene cambios sin guardar |
| 41 | Deshacer, Ctrl Z (20 pasos) | app/ribbon.rs:516-523, app/keyboard.rs:31, app/main.rs:1109-1120 | — | falta | Decidido: «Deshacer no es un Comando … ni se manda desde la CLI» (docs/25-propuesta-fachada-y-comando.md, §2.2) |
| 42 | Rehacer, Ctrl Y | app/ribbon.rs:524-531, app/keyboard.rs:32, app/main.rs:1122-1133 | — | falta | idem |
| 43 | Reimportar… | app/project_actions.rs:248-273 | `importar reimportar --archivo` (cli/main.rs:434) | igual | cli_equals_app.rs:1098; la CLI además da tolerancias y `--dry-run` |
| 44 | Reimportar aceptando bajas | app/ribbon.rs:608-614 | `--aceptar-bajas` | igual | |
| 45 | Acta HTML y Acta CSV | app/ribbon.rs:304-305, app/project_actions.rs:24-27 | `acta --salida [--formato]` (cli/acta.rs:13-19) | igual | cli_equals_app.rs:970 |
| 46 | DXF, GeoJSON, glTF, Cantidades CSV, Planta DXF, Perfiles DXF (6 botones) | app/ribbon.rs:306, app/project_actions.rs:28-41 | `exportar dxf\|geojson\|gltf\|planta\|perfiles --todos`, `cantidades --csv` (cli/exportar.rs:38-117) | igual | cli_equals_app.rs:942 y 970 recorren `Output` con `match` exhaustivo |
| 47 | Tarjeta del resultado (resumen del acta, error `E_*`) | app/project_actions.rs:383 | sobre de `acta` (`data.resumen`), `diagnostics` | igual | |
| 48 | «Exportar DXF» de la cabecera | app/main.rs:1853 | `exportar dxf` | igual | |
| 49 | Abrir proyecto (argumento o `REDES_PROJECT`) | app/main.rs (arranque) | `-p` / `REDES_PROJECT` (cli/main.rs:63-70) | igual | |
| 50 | Rescate: Recuperar, Descartar, Conservar | app/rescue_window.rs:89-148, 195-225 | — (la CLI nunca lo lee ni lo borra, docs/04-guia.md:80) | no aplica | Estado sin guardar de una ventana; ver Dudas |
| 51 | Guardado rechazado por cambio en disco | docs/04-guia.md:78 | `E_PROJ_CAMBIO_EN_DISCO` (docs/04-guia.md:441-443) | igual | |

### Búsqueda, árbol, barra lateral y perfil

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 52 | Buscar (Ctrl K): prefijo de código, familia o red; orden natural; 60 | app/search.rs:65-118, 123 | `objeto lista --familia` (subcadena, cli/main.rs:2426) | parcial | Sin filtro por prefijo de código ni por red; sin orden natural |
| 53 | Elegir un resultado (selecciona y encuadra) | app/search.rs:222 | — | no aplica | |
| 54 | Árbol red › familia › objeto con conteos | app/network_tree.rs:131-215 | `objeto lista` (sin campo de red, cli/main.rs:2436-2461); `cantidades --grupo familia` | parcial | El agente deduce la red del prefijo de la clave; `comun.*` va con la red de sus tramos y eso no lo ve |
| 55 | ▲ en el árbol (incumple en la última validación) | app/network_tree.rs:116 | `validar` → hallazgos | igual | |
| 56 | Tarjeta Revisión: avance y contadores | app/sidebar.rs:138-198 | `proyecto info` → `revision_objetos` (cli/main.rs:1960) | igual | |
| 57 | Estado, nombre, CRS y datum del proyecto | app/sidebar.rs:35-110 | `proyecto info` (cli/main.rs:1952-1993) | igual | |
| 58 | Capas con su conteo por red; puntos del terreno | app/sidebar.rs:228-320 | puntos: `proyecto info` → `terreno.puntos`; por red: nada | parcial | |
| 59 | Cabecera: ruta red › familia › código | app/main.rs (frame_header) | — | no aplica | |
| 60 | Barra de estado (cámara, avisos, «revisión al día») | app/main.rs (status_bar) | — | no aplica | El dato de revisión es el de la fila 56 |
| 61 | Perfil del colector de la selección | app/profile_strip.rs:91-99 (`colector_de`) | `perfil --tramos` o `--desde --hasta` (cli/perfil.rs:15-23) | parcial | `perfil` no tiene `--colector`; `exportar perfiles --colector` sí (cli/exportar.rs:124-127), pero en DXF |
| 62 | Tabla ▴ de pozos y tramos | app/profile_table.rs:127 | sobre de `perfil` (docs/04-guia.md:332-334) | igual | |
| 63 | Otras superficies en el perfil | app/profile_strip.rs | `perfil` (docs/04-guia.md:705-706) | igual | |
| 64 | Plegar el perfil; clic en un tubo del perfil | app/profile_strip.rs:455, 596 | — | no aplica | |

### Inspector de un nodo

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 65 | Familia · red, código, estado, subtipo | app/inspector.rs:152-195 | `objeto lista` (cli/main.rs:2436-2440) | igual | |
| 66 | Tarjeta del hallazgo: mensaje, medido, umbral, abscisa, regla, fuente del umbral | app/inspector.rs:341-447 | `validar` → hallazgos | igual | |
| 67 | Este, Norte | app/inspector.rs:451-452 | `objeto lista` → `e`, `n` | igual | |
| 68 | Latitud y longitud en el datum del proyecto | app/inspector.rs:504-513 | solo `exportar geojson --crs EPSG:4326` a un archivo (en WGS 84, no en el datum del proyecto) | parcial | |
| 69 | Cota terreno | app/inspector.rs:455 | no en `objeto lista`; sí en `exportar geojson` (core/export.rs:1105), a un archivo | parcial | |
| 70 | Cota tapa | app/inspector.rs:458 | atributo en `exportar geojson` (core/export.rs:1109-1111) | parcial | |
| 71 | Cota solera | app/inspector.rs:459 | `objeto lista` → `cota_solera` | igual | |
| 72 | Medidas «Altura tapa − solera» y «Pieza horneada L×A×H» | app/inspector.rs:517-526 (`api::inspector::node_measures`) | — | falta | El núcleo lo calcula; ninguna orden lo publica |
| 73 | Diámetro interior | app/inspector.rs:462, app/main.rs:1397 | atributo en `exportar geojson` | parcial | |
| 74 | Densidad del levantamiento (pts/ha) | app/main.rs:1590-1596 | — | falta | |
| 75 | Notas «dibujo: …» de la pieza de respaldo | app/main.rs:1403-1415 (`escena::fallback_drawing_notes`) | — | falta | Dicen qué medida es de presentación y no dato |
| 76 | Ficha de la familia: archivo, estado, abrir | app/sheet_link.rs:51-58, 81 | `ficha <familia> [subtipo]` (cli/main.rs:98-107) | igual | |
| 77 | Fichas de tema por atributo | app/sheet_link.rs:61-71, 97-100 (`familias::find_topic_sheets`) | — (cli/ficha.rs no las busca) | falta | |
| 78 | Función del aforador | app/main.rs:1419-1426 | atributo `funcion` en `exportar geojson` | parcial | El «—» cuando falta no sale |
| 79 | Elemento fijado: referencia, nombre, licencia, fuente; «elemento no encontrado» | app/inspector.rs:108-149 | — (`objeto lista` y `proyecto info` no lo traen, cli/main.rs:2436, 1951) | falta | |
| 80 | Selector de Elemento: versiones por familia en las capas | app/element_picker.rs:117-176 | `biblioteca lista --capa todas --versiones` (cli/main.rs:592-611; `familia_redes` en cli/layers.rs:202) | igual | Sin `--familia`: el agente filtra el JSON |
| 81 | Fijar elemento | app/element_picker.rs:191-223 | `biblioteca fijar`; op `asignar_elemento` | igual | cli_equals_app.rs:397 |
| 82 | Despiece del objeto con su peso | app/main.rs:1624-1672 | `cantidades --grupo despiece` → `objetos[].filas` | igual | cli_equals_app.rs:695 |
| 83 | Pieza de biblioteca (compartida o propia, clave) y modelo del nodo | app/main.rs:1600-1617 | — (ninguna orden dice qué modelo lleva cada nodo) | falta | |
| 84 | Catálogo asignado y nivel, o «sin catálogo: motivo» | app/main.rs:1490-1518 | `proyecto info` → `catalogos[].asignacion` (cli/main.rs:1969-1976) | parcial | Da la asignación, no la resolución por objeto ni el motivo |
| 85 | Pieza horneada: cada valor con su fuente | app/main.rs:1523-1559 | sobre de `biblioteca hornear` (docs/04-guia.md:869-871), solo al hornear | parcial | No se puede consultar después |
| 86 | Modelos de la biblioteca: elegir | app/inspector.rs:535-562, app/main.rs:1047-1079 | `biblioteca lista` + `biblioteca aplicar --modelo --codigo` (cli/main.rs:621-639) | igual | cli_equals_app.rs:278 |
| 87 | Datos importados (valor, unidad, fuente) | app/inspector.rs:564-571 | `exportar geojson` (core/export.rs:1112-1114), a un archivo | parcial | Ninguna orden lo da en el sobre |
| 88 | Peso del nodo con su densidad declarada | app/main.rs:1463-1471 | `cantidades --grupo peso` (por grupo) y `sin_peso` | parcial | No es por objeto |
| 89 | Atributos «N de M declarados», sin dato, fuente | app/inspector.rs:576-601 | declarados en `exportar geojson`; los de la familia en `esquema --familia` | parcial | Falta la fuente de cada atributo |
| 90 | Procedencia: archivos leídos | app/inspector.rs:711-734 | `proyecto info` → `fuentes` (cli/main.rs:1994-1997) | igual | |
| 91 | «Sin dato en el origen» del objeto | app/inspector.rs:803-810 | — (`sin_dato` no sale en `objeto lista` ni en GeoJSON) | falta | |
| 92 | Historial del objeto (journal: qué, cuándo, quién) | app/inspector.rs:737-794 | — | falta | Ninguna orden lee el journal |

### Inspector de un tramo y del proyecto

| # | Acción/dato de la app | Dónde | Camino en la CLI | Estado | Nota |
|---|---|---|---|---|---|
| 93 | Desde, Hasta | app/inspector.rs:656-657 | — (ni `objeto lista` ni GeoJSON traen los extremos, core/export.rs:1130-1179) | falta | Sin esto el agente no arma la topología |
| 94 | DN | app/inspector.rs:658 | `objeto lista` → `diametro_mm` | igual | |
| 95 | Cota inicial y final | app/inspector.rs:659-660 | `exportar geojson` → `cota_solera_inicio/fin` | parcial | A un archivo |
| 96 | Longitudes 3D, en planta y declaradas, con fuente | app/inspector.rs:662-665 | `objeto lista` → `longitud_m`, `longitud_medida`, `longitud_planta_m`; las declaradas en GeoJSON | igual | cli_equals_app.rs:831 |
| 97 | Referencia de Z y su fuente | app/inspector.rs:673, 698-708 | `objeto lista` → `referencia_z`; fuente en GeoJSON | igual | |
| 98 | Campos del tramo: vértices, soleras de cada extremo | app/inspector.rs:674-677 | geometría de `exportar geojson` | parcial | |
| 99 | «dibujo» (tramo como línea) y por qué | app/inspector.rs:681-683 | `objeto lista` → `dibujo_como_linea` | igual | |
| 100 | Proyecto: nombre, CRS, datum de red y terreno, estado, objetos | app/inspector.rs:822-860 | `proyecto info` | igual | |
| 101 | Puntos del terreno y «de ellos, nodos de malla» | app/main.rs:1431-1442 | `proyecto info` → `terreno.puntos`, `puntos_levantamiento` | parcial | Falta los nodos de malla usados |
| 102 | Procedencia del proyecto (CRS y reproyección de cada entrega) | app/inspector.rs:862-864 | `proyecto info` → `fuentes[].crs`, `reproyeccion` | igual | |

**Recuento (102 filas; las filas 17 y 46 agrupan seis botones cada una):** igual 45 · parcial 25 ·
falta 12 · no aplica 20.

Nada de lo que **cambia** el proyecto en la app queda sin camino: la app solo aplica
`aprobar_objeto`, `observar`, `cerrar_observacion`, `reabrir_objeto`, `aprobar_proyecto`,
`reimportar`, `elegir_superficie_referencia`, `aspecto_terreno`, `asignar_modelo` y
`asignar_elemento` (grep de `Comando::` en app/, sin pruebas), y todos están en `COMMAND_SPECS`.
Las importaciones de app/banco_terreno.rs, app/gpu3d.rs:3101 y app/rescue_window.rs:405 son de
banco o de prueba. Los huecos están en **leer**: lo que muestra el inspector no sale en ningún sobre.

## Huecos, por impacto para un agente

1. **No hay orden que dé la ficha de un objeto** (filas 68-75, 78, 79, 83-85, 87-89, 91, 93, 95,
   98). `objeto lista` da 8 campos por nodo y 11 por tramo (cli/main.rs:2436-2461). El resto solo se
   saca exportando GeoJSON a un archivo (core/export.rs:1100-1179), que tampoco trae extremos del
   tramo, `sin_dato`, modelo, elemento ni nada de lo que calcula el núcleo para el inspector
   (`api::inspector::node_measures`, `link_lengths`, `catalogo::catalogue_of_node`,
   `escena::fallback_drawing_notes`, `biblioteca::pinned_element_of`; ninguno aparece en
   cli/src). Lo grave es **Desde/Hasta** (fila 93): sin ellos el agente no sabe qué pozo une un tramo.
   Arreglo: `redes objeto ver --codigo X` que publique las mismas filas que el inspector
   (`SheetRow` con valor, unidad y fuente), sacadas de las mismas funciones del núcleo.
2. **El journal no se lee** (fila 92). El agente no ve qué se hizo, cuándo ni con qué comando, y
   docs/04-guia.md:1240-1245 le pide copiar entradas del journal a un lote (`huella`) sin darle orden
   para leerlas. Arreglo: `redes proyecto historial [--codigo]` con las entradas `{revision, cuando,
   usuario, command}`.
3. **El aspecto del terreno se escribe a ciegas** (filas 28-35). Solo entra por `aplicar --comandos`
   con el objeto `vista_terreno` entero (core/base/command_spec.rs:229-235), y ninguna orden lo
   devuelve. Para encender las curvas, el agente tiene que reconstruir los demás ajustes leyendo el
   `.redes`. Arreglo: `vista_terreno` en `proyecto info` y, si Jonnathan quiere, una orden `redes
   terreno aspecto --curvas 1 …` que arme el comando.
4. **No hay deshacer ni rehacer** (filas 41-42). Es una decisión (docs/25, §2.2), pero una
   reimportación o un `quitar_superficie` aplicados no tienen vuelta desde la CLI. Hoy la salida es
   `--dry-run` antes de aplicar. Hay que ratificar la decisión o dar una vuelta (copia previa, o
   revertir a una revisión del journal).
5. **No se ve qué elemento ni qué modelo lleva cada nodo** (filas 79, 83). El agente puede fijar
   (`biblioteca fijar`) pero no comprobar lo fijado ni encontrar «elemento no encontrado».
6. **Búsqueda y árbol sin red ni prefijo de código** (filas 52, 54, 58). Bastaría añadir `red` a cada
   ítem de `objeto lista` (`search::network_of`, app/search.rs:51) y `--codigo-prefijo`.
7. **Menores:** perfil por colector (fila 61, falta `perfil --colector`), fichas de tema (77),
   densidad del levantamiento por punto y triángulos largos después de importar (74, 38),
   latitud y longitud en el datum del proyecto (68), nodos de malla usados (101).

## Pruebas y guardias que existen hoy

Ninguna exige que **cada** acción o dato de la app tenga camino en la CLI. Hay piezas:

- `crates/redes-app/src/cli_equals_app.rs`: compara casos sueltos (mismo proyecto para los mismos
  comandos :113, superficie :175, aspecto :224, modelo :278, elemento :397, despiece :695, atributos
  :831, salidas :970, aprobar y reabrir :1040, reimportar :1098). `cli_command` (:942) hace `match`
  sobre `Output`: un botón de salida nuevo no compila sin su orden. Es la única guardia que obliga.
- `the_window_changes_the_project_only_through_the_session` (cli_equals_app.rs:588): la app solo
  cambia el proyecto por la sesión. Asegura que todo cambio sea un `Comando`, no que el `Comando`
  tenga orden ni que el dato tenga lectura.
- `there_is_one_spec_per_variant_in_the_same_order` (core/base/command_spec.rs:245) y
  `golden_esquema`/`contrato.rs`: todo `op` está en `redes esquema` y el esquema coincide con el `-h`.
- `crates/redes-cli/tests/canal.rs`: la CLI guarda en un solo sitio.

## Guardia propuesta (sin implementar)

Una tabla de paridad en `redes-app` y cuatro pruebas sobre ella. Es lo más fuerte que funciona sin
tocar la fachada, porque la app ya enumera sus botones (`ribbon::actions()`, `ribbon::DROPS`,
`Output::EXPORTS`) y la prueba ya lee el árbol de elementos con clave y texto
(`Runtime::elements()`, cli_equals_app.rs:765-771).

```rust
// crates/redes-app/src/paridad.rs (cfg(test))
enum Camino {
    Op(&'static str),                       // op de COMMAND_SPECS
    Orden(&'static str, &'static str),      // orden de `redes esquema` y puntero JSON del dato
    Presentacion(&'static str),             // motivo: cámara, tema, capa de vista…
    Decidido(&'static str),                 // D-número o docs/25 §2.2 que lo deja fuera
}
const PARIDAD: &[(&str /* clave o prefijo de clave de la app */, Camino)] = &[ /* … */ ];
```

1. **Toda acción tiene fila.** Recorre `ribbon::actions()`, los `DROPS` abiertos uno a uno y el
   árbol de `--tree` de estados de referencia (sin selección, nodo, tramo y proyecto de la cadena con
   catálogo, elemento y validación; cada pestaña abierta). Cada clave pulsable (`btn-*`, `cinta-*`,
   `superficie-*`, `obras-*`, …) tiene fila en `PARIDAD`; un botón nuevo sin fila hace fallar la
   prueba.
2. **Todo camino existe.** Cada `Op` está en `command_spec()`. Cada `Orden` está en los `comandos` de
   `redes esquema` (se corre el binario una vez, como `redes_binary()`). Cada `Decidido` cita una
   decisión que existe en docs/22 o docs/25.
3. **Todo dato coincide.** Cada clave de valor del inspector (`attr-*`, `dato-*`, `longitud-*`,
   `tramo-*`, `inspector-*`, `despiece-*`, `catalogo-*`, `elemento-*`, `pieza-*`, `historial`)
   tiene una `Orden` con puntero JSON. La prueba corre esa orden sobre el mismo proyecto y compara
   el valor con el texto mostrado, como ya hace :831 con unos pocos campos. Una clave sin fila
   falla, y una con `Presentacion` necesita motivo.
4. **Todo op tiene orden propia o está marcado «solo lote».** Hoy solo `aspecto_terreno` estaría
   marcado.

Con esa guardia, los huecos 1, 2, 3 y 5 salen como fallos concretos el día que se active. Se puede
arrancar con los huecos actuales anotados como `Decidido("pendiente: auditoría 2026-12-15")` y
borrar cada uno cuando su orden exista.

## Dudas

- **Deshacer en la CLI:** docs/25 §2.2 lo excluye. ¿Se ratifica para agentes, o se quiere una vuelta
  a una revisión anterior?
- **Rescate:** ¿la CLI debería al menos listar o mostrar el diff de un `.rescate` que dejó una
  ventana? Hoy un agente no puede decirle al usuario qué cambios quedaron ahí.
- **Caminos que no son el sobre:** ¿valen leer el `.redes` o `exportar geojson` a un archivo como
  forma de consultar datos? Aquí los conté como «parcial». También existe `redes-app --snap
  --seleccion X --tree` (docs/04-guia.md:1261-1264), que vuelca el inspector entero. Funciona, pero
  es la app, no la CLI que pide D23.
- **Un `op` nuevo exige decisión de Jonnathan (AGENTS.md).** Las órdenes que propongo
  (`objeto ver`, `proyecto historial`, `terreno aspecto`) solo leen o arman un `op` que ya existe,
  así que no son `op` nuevos. Hay que confirmarlo antes de una spec.
- **Sin verificar al ejecutar:** no corrí nada. Los nombres de campo de los sobres de `validar` y
  `perfil` los tomé de docs/04-guia.md, no de una salida real. Que `cantidades --grupo peso` no dé
  el peso por objeto lo deduje de `Fila` (core/cantidades.rs:14-27).
