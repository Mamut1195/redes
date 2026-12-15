# Auditoría: adopción de Redes en la fábrica

Fecha: 2026-12-15 · Commit: e764d4a (rama `fabrica/configurar`)
Alcance: todo el repo, las 8 dimensiones (decidido por Jonnathan el 15/12). Solo lectura: los
auditores no compilan ni ejecutan sobre datos reales (`D:\ORTOFOTOS ECUADOR` fuera).

## Herramientas primero
Evidencia determinista ya corrida al cerrar `configurar` (14/12), en `docs/fabrica/evidencia/`:
`check` rápido y `-Completo` en verde; las 6 guardias de arquitectura fallan ante su violación
sembrada; `clippy::all` con línea base de 18 avisos; documentos con línea base de 16 huérfanos;
propiedades `comando-fallido-intacto` y `guardar-abrir-identidad` y golden de `redes esquema` y de las
exportaciones de La Esperanza en verde; mutación con 0 sobrevivientes en lo tocado. Los auditores
miran lo que esas herramientas no ven.

Cómo se trabajó: 8 auditores de contexto limpio (uno por dimensión) y un agente archify. Ninguno
compiló. SEG y UX corrieron el binario ya compilado `target\release\redes.exe` sobre proyectos propios
en una carpeta temporal (SEG-01, SEG-03, UX-02, UX-06, UX-07 y UX-09 están reproducidos así); el resto
sale de leer el código. El consolidador comprobó en el código cada bloqueante (archivo y línea).

## Mapa
Áreas de `docs/02-features.md` (mapa al inicio); inventario de pruebas por feature en
`docs/fabrica/features.md`. Diagrama archify: [`docs/architecture/diagrama-arquitectura.html`](../../architecture/diagrama-arquitectura.html)
(SVG en `diagrama-arquitectura.svg`; 37 citas al código verificadas por archify).

Diferencias del diagrama con ARCHITECTURE.md (no son hallazgos; van a la tabla de desviaciones):
1. `Clock` no es un trait como `Fuentes` y `Storage`: es un enum dentro de `Project` (`model.rs:700`), y su
   adaptador `system_clock()` está copiado en `redes-cli/src/main.rs:1514` y `redes-app/src/main.rs:1142`.
2. Los adaptadores de disco (`FuentesDisco`, `DiskStorage`, `MemoryStorage`) viven en el núcleo y
   `project_io::save` elige el disco por defecto.
3. La CLI aplica `Comando`s sobre `Project` sin `Sesion`; solo la app pasa por `Sesion::aplicar`. La app
   guarda con `api::guardar` (`saving.rs:50`): la regla «un solo `save`» vale solo para la CLI.
4. `std::fs` fuera de la tabla de desviaciones: ver ARQ-04.
5. Las capas intermedias dibujadas no las impone ninguna prueba: ver ARQ-06.

| Feature | Módulos | ARQ | SEG | DAT | REN | FIA | PRU | ING | UX |
|---|---|---|---|---|---|---|---|---|---|
| Entrada (plan, DXF propio, reimportar, catálogo) | `ingest`, `catalogue`, `sources`, `api::importar` | ok | ok (fuzz de 200 entradas) | 2 (DAT-03, DAT-04) | ok | ok | 3 (PRU-02, PRU-03, PRU-05) | 1 (ING-03) | 1 (UX-07) |
| Revisión en 3D | `redes-app` (`main`, `gpu3d`, `detail`, `review_view`, `search`), `view`, `screen` | ok | ok | 1 (UX-01; era DAT-07) | 1 (REN-01) | 3 (FIA-01, FIA-06, FIA-09; FIA-05 → UX-01) | 1 (PRU-05) | ok | 6 (UX-01, UX-03, UX-04, UX-05, UX-08, UX-10) |
| Inspector | `object_sheet`, `redes-app` | ok | 1 (SEG-06) | no aplica (solo lee) | ok | ok | ok | ok (síntoma de ING-03) | 3 (UX-01, UX-04, UX-10) |
| Piezas de respaldo | `parts`, `parts_cadena`, `view::GEOMETRY`, `pipe_layout` | ok | no aplica (sin entrada externa propia) | no aplica (no persiste) | 1 (REN-02) | ok | 1 (PRU-05) | ok | ok |
| Validar | `validar` | ok | no aplica (lee el proyecto ya validado al abrir) | ok | 1 (REN-03) | ok | ok | ok | ok (revisión parcial) |
| Cantidades y despiece | `cantidades`, `joint_breakdown`, `library_assembly` | ok | ok (hereda SEG-02) | no aplica (no persiste) | 1 (REN-06) | ok | 2 (PRU-05, PRU-06) | 2 (ING-02, ING-05) | no aplica (salida de la CLI) |
| Biblioteca y recetas | `biblioteca`, `library_*`, `bake`, `recipe_params`, `tools/blender` | 1 (ARQ-03) | 2 (SEG-02, SEG-05) | 1 (DAT-05) | 1 (REN-06) | 1 (FIA-04) | 1 (PRU-04) | ok (revisión parcial) | 1 (UX-03) |
| Terreno y ortofoto | `terrain*`, `surfaces`, `las`, `orthophoto`, `ortho_*` | 3 (ARQ-01, ARQ-05, ARQ-06) | 3 (SEG-01, SEG-03, SEG-07) | 2 (DAT-02, DAT-06) | 2 (REN-04, SEG-07; era REN-05) | 2 (FIA-08, FIA-10; FIA-03 → DAT-02) | 2 (PRU-01, PRU-05) | ok (revisión parcial) | ok (revisión parcial) |
| Coordenadas | `crs` | ok | ok | no aplica (cálculo puro) | ok | no aplica (sin E/S ni hilos) | ok (oráculo PROJ) | ok | ok |
| Salida (DXF, GeoJSON, glTF, IFC, Blender) | `export`, `gltf`, `ifc_scene`, `blender_scene` | ok | ok (hereda SEG-02) | 1 (DAT-04) | 2 (REN-06, REN-07) | 1 (FIA-04) | 4 (PRU-02, PRU-04, PRU-05, PRU-09) | 3 (ING-01, ING-04, ING-07; ING-06 → DAT-04) | 1 (UX-07) |
| CLI para agentes y proyecto | `redes-cli`, `envelope`, `error`, `session`, `base::Comando`, `project_io`, `storage`, `atomic_file` | 4 (ARQ-02, ARQ-04, ARQ-06, ARQ-07) | 1 (SEG-04) | 3 (DAT-01, DAT-03, DAT-08) | ok (en el banco) | 1 (FIA-07; FIA-02 → DAT-01) | 4 (PRU-03, PRU-07, PRU-08, PRU-10) | ok | 4 (UX-02, UX-06, UX-07, UX-09) |
| Skills de ingesta, catálogo y modelado | `skills/redes-*` | no aplica (texto, D5) | no aplica (texto) | no aplica | no aplica | no aplica | 1 (PRU-06) | ok | no aplica |

## Hallazgos
60 hallazgos tras quitar duplicados: 11 bloqueantes y 49 observaciones. Todos son preexistentes (es
una auditoría); la severidad dice la prioridad. Registro: `docs/fabrica/hallazgos.jsonl` (ids
`auditoria-adopcion-r0-<DIM>-NN`), validado con `tools/fabrica/hallazgos.py`.

Fusionados (no tienen línea propia): FIA-02 → DAT-01; FIA-03 → DAT-02; DAT-07 y FIA-05 → UX-01;
ING-06 → DAT-04; REN-05 → SEG-07. Cambiado de severidad: FIA-01 de bloqueante a observación (ver su
nota). Relación con el registro vivo: DAT-03 amplía `fabrica-configurar-r0-DAT-01` (NaN en
observaciones, abierto); PRU-02 y PRU-10 son la causa de que `fabrica-configurar-r0-ING-01` pasara
las pruebas.

### Bloqueantes

### DAT-01 · bloqueante · Dos escritores sobre el mismo `.redes`: gana el último y lo del otro se pierde sin aviso
Criterio violado: REVIEW «Proyecto dañado» (journal incompleto, `.redes` que cita un terreno que no existe); FIA, idempotencia.
Dónde: `crates/redes-cli/src/main.rs:654-683` (abrir, aplicar, `save`), `crates/redes-core/src/project_io.rs:24-60` (`save_in`, sin cerrojo ni comprobación de revisión), `crates/redes-app/src/saving.rs:121-141`, `terrain_file.rs:148-166` / CLI para agentes y proyecto.
Qué pasa: `FileLock` (`atomic_file.rs:79`) solo protege el manifiesto de la biblioteca compartida; ni la CLI ni la app bloquean el `.redes`. `revision_on_disk` solo decide si se guarda, nunca se compara con lo que hay en disco. (a) La app tiene el proyecto abierto, un agente corre `redes … objeto observar` y guarda; el usuario pulsa Guardar y la app pisa la observación del agente; las dos respuestas dicen `ok:true`. (b) Dos procesos cambian la superficie: P2 escribe `s.h2`, cita h2 y `remove_stale` borra h1; P1 escribe su `.redes` citando h1 y borra h2: el `.redes` final cita un archivo borrado y no abre (`E_TIN_INVALIDO`).
Reproduce: no reproducido (depende del intercalado de procesos); razonado sobre el código y comprobado por el consolidador que no hay cerrojo en el camino de guardado.
Cambio mínimo: cerrojo del `.redes` alrededor de abrir-aplicar-guardar en la CLI y del guardado en la app; al guardar, rechazar con un `E_*` estable si la revisión en disco no es la abierta.
Clase: `dat/proyecto-danado` (incluye FIA-02)

### DAT-02 · bloqueante · Deshacer una ortofoto ya guardada (o una copia que falla) deja el `.redes` citando un archivo borrado, y el guardado dice «Guardado»
Criterio violado: REVIEW «Proyecto dañado» (archivo de ortofoto); D44(d); FIA «propagar con contexto».
Dónde: `crates/redes-core/src/ortho_file.rs:690-706` (`place_beside`: `copied.ok()` en :705 y `?` silenciosos en :696 y :701), `project_io.rs:40-44` y `:58` / Terreno y ortofoto.
Qué pasa: en la app se abre un proyecto con ortofoto (archivo hA), se importa otra y se guarda: `remove_stale` borra hA. Deshacer vuelve al `Orthophoto` viejo; al guardar, `header_matches` falla (hA no existe) y `from` es esa misma ruta borrada, así que `place_beside` da `None`, `serialize_file_name` escribe el nombre viejo y `save` devuelve `Ok`. Al reabrir no hay foto y los píxeles solo vivían en el archivo borrado. Igual si la copia a otra carpeta falla por disco lleno (lo que FIA-03 señalaba).
Reproduce: no reproducido; el consolidador confirmó en el código que el error de `write_with` se descarta con `.ok()`.
Cambio mínimo: si `place_beside` no deja el archivo citado al lado del `.redes`, `save_in` devuelve error con la ruta y no escribe el `.redes`; para deshacer, conservar el `BuiltPyramid` pendiente o no borrar lo que el historial aún puede restaurar.
Clase: `dat/proyecto-danado` (incluye FIA-03)

### DAT-03 · bloqueante · `validar_finito` no mira lo borrado ni varios `f64` serializados: un NaN llega al disco como `null` y el `.redes` deja de abrir
Criterio violado: REVIEW «Proyecto dañado» (NaN); Trampas de AGENTS.md («No reintroducir: NaN al guardar»); fila del mapa «Proyecto dañado: NaN, guardado no atómico, journal incompleto».
Dónde: `crates/redes-core/src/project_io.rs:138` y `:151` (`filter(|n| !n.deleted)`; los borrados sí se serializan, `model.rs:177-178`); sin revisar `Terrain.bbox`, `origin`, `ortofoto.extension`, `zonas`, journal; entrada sin filtro de finitud en `ingest.rs:2411`, `:2564`, `:2644` / CLI para agentes y proyecto, Entrada.
Qué pasa: se importa un DXF propio con `x=NaN` o un atributo `INF`; el guardado se rechaza (correcto). Luego «reimportar con bajas» marca ese nodo `deleted` con el NaN dentro: `validar_finito` lo salta, serde escribe `null` y al abrir sale `E_FMT_PARSE`: proyecto irrecuperable. La propiedad `un_no_finito_no_llega_al_guardado` solo prueba objetos vivos (`tests/propiedades_proyecto.rs:540-553`).
Reproduce: no reproducido; el consolidador confirmó los dos `filter(!deleted)` en `validar_finito`.
Cambio mínimo: recorrer todos los objetos (borrados incluidos) y todos los `f64` serializados, o comprobar el JSON serializado; rechazar lo no finito en la ingesta DXF; ampliar la propiedad con `deleted=true`.
Clase: `dat/proyecto-danado`

### UX-01 · bloqueante · Cerrar la ventana con «cambios sin guardar» pierde la revisión sin avisar
Criterio violado: severidad «pérdida de datos» (dimensiones.md); docs/04 §Guardar.
Dónde: `crates/redes-app/src/main.rs:3109-3110` (`on_close`/`on_quit` → `finish_saving`), `main.rs:449-453` / Revisión en 3D, Inspector.
Qué pasa: `finish_saving` solo espera los guardados ya pedidos (`self.saver.wait()`); `dirty` no se mira al cerrar. La app no autoguarda y el único `save()` de producción es el botón de la cinta (`ribbon.rs:514`), sin `Ctrl S` (UX-10). Aprobaciones, observaciones y elecciones del inspector se pierden sin rastro. D44(e) y F15-09b solo cubren el guardado en curso o el que falla. Rune no deja cancelar el cierre, pero sí ejecutar código en `on_close`.
Reproduce: por código (verificado por el consolidador): abrir un `.redes`, Observar un pozo (barra «cambios sin guardar»), cerrar.
Cambio mínimo: con `dirty` y `path`, guardar (o escribir un archivo de rescate junto al `.redes` y avisarlo al abrir) antes de `finish_saving`. Decisión de producto: cuál de las dos.
Clase: `dat/proyecto-danado` (incluye DAT-07 y FIA-05)

### SEG-01 · bloqueante · Un `.redes` con un hash de ortofoto no ASCII da pánico al abrirse
Criterio violado: REVIEW, sonda «entradas hostiles» y `ok:false ⇔ salida ≠ 0`; fila del mapa «sin `panic` fuera de las pruebas».
Dónde: `crates/redes-core/src/ortho_file.rs:101` (`&hash[..16.min(hash.len())]`), llamado por `Orthophoto::open_beside` (`:1014`) desde `project_io::load_from` (`:223`); también al guardar (`:715`) / Terreno y ortofoto.
Qué pasa: `ortofoto.datos.blake3` sale del `.redes` sin validar (solo `place_beside` llama antes a `parse_hex`). Si el byte 16 cae dentro de un carácter UTF-8, cortar ahí da pánico: CLI y app se caen sin sobre. Un hash con `/` o `..` además arma el nombre del archivo vecino con texto del archivo.
Reproduce: proyecto con `datos.blake3 = "a" + "é"*20`; `redes.exe -p roto.redes validar` → salida 101, `panicked at crates\redes-core\src\ortho_file.rs:101:51: end byte index 16 is not a char boundary`. Con el hash válido, salida 0.
Cambio mínimo: validar `blake3` como 64 hex (`parse_hex`) en `open_beside` y `remove_stale` antes de armar el nombre; si no vale, anotarlo en `problem`. Para que no vuelva: `clippy::string_slice` en el núcleo.
Clase: `seg/entrada-provoca-panico`

### SEG-02 · bloqueante · Las rutas de piezas del `.redes` o de `biblioteca.json` pueden salir de la carpeta (absolutas, UNC o con `..`)
Criterio violado: SEG «nada de rutas armadas con texto del usuario»; clase `seg/ruta-fuera-de-carpeta`.
Dónde: `Project.biblioteca` en `crates/redes-app/src/modelos.rs:193` y `redes-cli/src/main.rs:1036`; `Entrada.archivo` (`biblioteca.rs:1718`) sin validar en `Biblioteca::from_text` (`:1795-1806`) y leído en `modelos.rs:64` y `:124` (`std::fs::read` sin tope) y `blender_scene.rs:400`, `:497`; `PinnedElement.model` en `library_placement.rs:53` / Biblioteca y recetas (y Salida, Cantidades).
Qué pasa: `Path::join` con una ruta absoluta o UNC descarta la carpeta del proyecto. Abrir en la app un proyecto recibido de otro lee archivos de cualquier sitio e intenta SMB (`\\servidor\…`), que en Windows entrega el hash NTLM del usuario. Con `..` se leen archivos vecinos y se meten en la exportación; uno enorme se carga entero. La guarda `stays_inside` existe (`library_element/folder.rs:138`) pero solo la usan los manifiestos de elementos de capa (verificado por el consolidador).
Reproduce: no ejecutado (sin red); evidencia en el código: nada entre serde y `join`.
Cambio mínimo: llevar `stays_inside` a un lugar común del núcleo y aplicarlo a `biblioteca`, `piezas[].archivo` y `elementos[].modelo` al abrir o cargar, con `RedesError`.
Clase: `seg/ruta-fuera-de-carpeta`

### ING-01 · bloqueante · El plano DXF lee el `diametro` de las plantas en metros, pero la familia lo declara en mm
Criterio violado: ING «unidades explícitas; conversiones en un solo lugar»; REVIEW «Número sin fuente / unidad».
Dónde: `crates/redes-core/src/export/plan_view.rs:691-717` (`declared_m` toma `node.num(key)` como metros; `symbol_scale` busca `diametro` en :710); la etiqueta usa el mismo valor (`:433`) / Salida.
Qué pasa: `familias.json` declara `diametro` en `"unidad": "mm"` en `agua.tanque` (línea 347, verificada), `agua.captacion`, `saneamiento.bombeo`, `saneamiento.arenero`, `saneamiento.trampa_grasa` y `comun.compuerta`; solo `agua.filtro` lo tiene en m. El 3D divide entre 1000 (`piece_inputs.rs:461-469`), el plano no. La prueba `a_plant_unit_takes_its_declared_footprint_and_turn` nunca comprueba el valor.
Reproduce: por razonamiento: tanque de EPANET importado según `skills/redes-ingesta/references/epanet.md` con `diametro 12000` (mm), sin `largo`/`ancho`: en el DXF de planta el bloque sale de 12 000 × 12 000 m y la etiqueta a ~6 km; en 3D mide 12 m.
Cambio mínimo: leer `diametro` con la unidad del esquema de la familia (mm → /1000) y una prueba de tanque en mm. De fondo: la clave `diametro` cambia de unidad según la familia.
Clase: `ing/unidad-sin-convertir`

### ING-02 · bloqueante · Volumen y peso se suman sin mirar la unidad del `Dato` y se rotulan siempre «modelo»
Criterio violado: REVIEW «Número sin fuente» (zona sensible `cantidades`); D4; fila del mapa «Número sin fuente».
Dónde: `crates/redes-core/src/cantidades.rs:90-125` (`de_modelos` suma `d.valor` y pone `fuente: "modelo"`, verificado), `:152-154` (`node_weight` usa `volume.valor` sin unidad); los `datos` del plan entran sin comprobar unidad (`ingest.rs:2034-2047`); `biblioteca::aplicar_a` conserva un `volumen_m3` de otra fuente (`biblioteca.rs:2436`) / Cantidades y despiece.
Qué pasa: un nodo con `volumen_m3 = {3400, "L", "SWMM"}` y densidad 2,4 t/m3 da la fila «volumen 3400 m3», fuente «modelo», y «peso 8160 t». Lo correcto: 3,4 m³ o «—» con motivo. La densidad y la longitud sí comprueban su unidad.
Reproduce: por razonamiento sobre `de_modelos`.
Cambio mínimo: sumar solo `Dato` en `m3`/`m2`; el resto a «—» con motivo (como `DENSITY_UNREADABLE`); la fila nombra la fuente real.
Clase: `ing/unidad-sin-convertir`

### ING-03 · bloqueante · Un `dato` del plan entra sin unidad ni fuente
Criterio violado: límite duro de AGENTS.md («Todo número es `Dato{valor,unidad,fuente}`»); REVIEW «Número sin fuente».
Dónde: `crates/redes-core/src/ingest.rs:648-655` (`PlanDato.unidad` y `.fuente` con `#[serde(default)]`, verificado), `to_datos` (`:2034`), ficha en `object_sheet.rs:251-271`, GeoJSON en `export.rs:1093` / Entrada (se ve en el Inspector).
Qué pasa: `"datos":{"caudal":{"valor":12.5}}` se importa sin error ni aviso; el inspector muestra «12.5» con la fuente vacía y el GeoJSON lo exporta igual.
Reproduce: por razonamiento sobre el `serde(default)`.
Cambio mínimo: rechazar con `E_FMT_CAMPO` un `dato` sin `fuente` o sin `unidad`, o rellenar la fuente con `plan_source` y avisarlo. Lo decide Jonnathan: cambia el contrato del plan.
Clase: `ing/dato-sin-fuente`

### ARQ-01 · bloqueante · La app publicada llama a `Project::commit`, escribe campos a mano y deja en el journal una importación que no ocurrió
Criterio violado: regla `canal-unico-de-cambios` de ARCHITECTURE.md («Prohibido: `Project::commit` desde la CLI o la app»).
Dónde: `crates/redes-app/src/banco_terreno.rs:466-468` y `:529-530` (verificado), comando falso en `:439-449` (`synthetic_survey`), guardado en `:509`; `mod banco_terreno;` sin `cfg` en `main.rs:20` y entrada en `main.rs:3104`; la guardia `cli_equals_app.rs:398` lo exime por nombre / Terreno y ortofoto.
Qué pasa: `p.terrain = Some(terrain); p.commit(synthetic_survey(None));`: el journal registra un `ImportarTopografia` de un archivo que nunca pasó por `aplicar_con`. La excepción de la guardia dice que el banco «builds its own projects from imports», y no es así; esa guardia tampoco figura en ARCHITECTURE.md ni en determinismo.md.
Reproduce: `redes-app --banco-terreno armar` (no ejecutado) produce un `.redes` cuyo journal dice «importar_topografia de banco…json».
Cambio mínimo: armar el proyecto con `api::aplicar_con` sobre fuentes en memoria, o sacar el banco del binario (feature `banco`); quitar la excepción por nombre.
Clase: `arq/cambio-fuera-del-canal`

### PRU-01 · bloqueante · Una prueba de rendimiento con presupuesto de reloj pone `check` en rojo sin que cambie el código
Criterio violado: severidad «`check` en rojo»; una prueba solo falla si el código cambia.
Dónde: `crates/redes-core/tests/rendimiento.rs:284-297` (`el_terreno_de_1m_cabe_en_el_presupuesto`), presupuestos en `:108-116` (`TERRAIN_1M_DEBUG`, pintor 250 ms; verificado); parecidos en `rendimiento.rs:59-60`, `:338`, `redes-app/src/network_tree/tests.rs:306`, `redes-core/tests/topografia.rs:915` / Terreno y ortofoto.
Qué pasa: compara medidas de reloj en depuración con presupuestos fijos; `tiles_ms` y `display_ms` se miden una sola vez; corre en paralelo con el resto y dentro del `check` rápido (pre-push).
Reproduce: `docs/fabrica/evidencia/check-2026-12-14.txt:27-30`: «pintor 375.8 ms (presupuesto 250 ms); teselas de GPU 8113.6 ms (presupuesto 6000 ms)», FAILED; sola pasa.
Cambio mínimo: sacar los presupuestos de reloj del `check` en depuración (`#[ignore]` o puerta por variable) y dejarlos en el banco release, o medir la mediana de N corridas en cada cifra.
Clase: `ren/banco-empeora` (el auditor propuso `pru/test-inestable`, que no existe en clases.md)

### Observaciones

#### ARQ

### ARQ-02 · observación · La fachada deja mutar el proyecto entero y `canal.rs` de la CLI solo busca `api::guardar(`
Criterio violado: regla `canal-unico-de-cambios` (impuesta solo por escaneo de texto).
Dónde: `crates/redes-core/src/api.rs:29-31` reexporta `Project` con campos y mutadores `pub` (`model.rs:613-689`, `:801-906`); `crates/redes-cli/tests/canal.rs:166-181` / CLI para agentes y proyecto.
Qué pasa: la guardia no ve `.commit(`, `add_node(`, `remove(`, asignaciones a campos, `api::guardar_en(` ni `guardar` importado sin prefijo. 15 llamadores de `Project::commit` según codegraph. Un `p.nodes.retain(..)` + `api::guardar_en` en la CLI pasa en verde.
Cambio mínimo: ampliar `canal.rs` con esas agujas, como la guardia de la app; a largo plazo, mutadores `pub(crate)` (F15-13d).
Clase: `arq/cambio-fuera-del-canal`

### ARQ-03 · observación · Leer, cambiar y escribir el manifiesto de la biblioteca vive en la CLI, en dos variantes sin cerrojo
Criterio violado: ARQ «la lógica de dominio no vive en los controladores».
Dónde: `crates/redes-cli/src/main.rs:866-931` (`biblioteca_importar`, `std::fs::write` no atómico en :889), `crates/redes-cli/src/hornear.rs:470-509` (`record_pieces`, poda calculada en la CLI); el núcleo ya tiene `Biblioteca::update_under_lock_in` (`biblioteca.rs:1836`), que solo usa `hornear.rs:799` / Biblioteca y recetas.
Qué pasa: dos `redes biblioteca importar` en paralelo pierden una pieza; si el guardado del `.redes` falla tras `record_pieces`, el manifiesto ya podó piezas que el `.redes` sigue citando.
Cambio mínimo: una función del núcleo en `api::biblioteca` con `update_under_lock_in` y `Storage`; la CLI solo despacha.
Clase: `arq/logica-fuera-de-lugar`

### ARQ-04 · observación · La desviación «la CLI usa `std::fs`» está subestimada y ninguna línea base la mide
Criterio violado: ARCHITECTURE.md, «Desviaciones conocidas» (línea base que solo baja, sin herramienta).
Dónde: 11 archivos de `redes-cli/src` con `std::fs` frente a 4 en la tabla (también `aplicar.rs:29`, `assembly.rs:82`, `diff.rs:90`, `exportar_blender.rs:241`, `perfil.rs:75`, `validar.rs:109`, `vista.rs:43`); en la app, `banco_terreno`, `versioned_scripts`, `modelos`, `cli_equals_app` (archify); escrituras no atómicas en `diff.rs:90`, `perfil.rs:77`, `vista.rs:45`, `main.rs:889` aunque existe `deliverables::write_file`; 91 `pub mod` sin conteo / CLI para agentes y proyecto.
Cambio mínimo: corregir la tabla; conteo de `std::fs` en la CLI y la app y de `pub mod` contra un `.baseline` en `check`; usar `write_file` en las salidas.
Clase: `arq/import-prohibido`

### ARQ-05 · observación · `io_ports.rs` no ve formas comunes de E/S, reloj y entorno
Criterio violado: regla `io-por-puertos` (`Clock` inyectado; prohibido leer el entorno).
Dónde: `crates/redes-core/tests/io_ports.rs:78` (solo `std::fs`, `File::open`, `File::create`) y `:89` (solo `SystemTime`); caso real `orthophoto.rs:438` (`Instant::now()` serializado como `"segundos"`, `:404`) / Terreno y ortofoto.
Qué pasa: `use std::{env, fs}` + `fs::write` pasa; la salida de importar una ortofoto por el canal no es determinista.
Cambio mínimo: agujas `fs::`, `std::env`, `env::var`, `Instant::now`, cada una con su violación sembrada.
Clase: `arq/import-prohibido`

### ARQ-06 · observación · Capas intermedias sin nombre: aristas concretas de dominio a adaptador
Criterio violado: desviación conocida «Capas intermedias sin definir» (sin alcance medible).
Dónde: `session.rs:21` y `terrain_quality.rs:14` → `envelope`; `session/presentation.rs:9-11` → `bake`, `biblioteca`; `session/imports.rs:14,18` → `ingest`, `orthophoto`; `terrain/lod.rs:196` → `scene_lod`; `model.rs:680` → `ortho_file`; `cantidades`, `object_sheet`, `breakdown`, `joint_breakdown` → `biblioteca` / Terreno y ortofoto, CLI.
Cambio mínimo: niveles en `module_layers.rs` con estas aristas como lista conocida que solo baja (como `KNOWN_UPWARD_EDGES`); necesita ADR de capas.
Clase: `arq/import-prohibido`

### ARQ-07 · observación · La feature `demos` va siempre encendida en los dos binarios publicados
Criterio violado: F15-07 («los demos no son parte del motor»).
Dónde: `crates/redes-cli/Cargo.toml` y `crates/redes-app/Cargo.toml` (`features = ["demos"]`); `io_ports.rs:79` exime todo `demo*` / CLI para agentes y proyecto.
Cambio mínimo: corregir la fila de desviaciones o hacer `demos` opcional en cada binario.
Clase: `arq/import-prohibido`

#### SEG

### SEG-03 · observación · LAS 1.4 con recuento enorme: pánico por desborde en depuración y comprobación saltada en release
Criterio violado: REVIEW «archivo truncado» con salida estable.
Dónde: `crates/redes-core/src/las.rs:338` (`h.count * u64::from(h.record_len)`, `count` del archivo) / Terreno y ortofoto.
Reproduce: cabecera de 375 bytes con `count = 2^63`, `record_len = 20`; `importar topografia --dry-run`: depuración salida 101 `attempt to multiply with overflow`; release salida 1 `E_LAS_FORMATO: failed to fill whole buffer`.
Cambio mínimo: `checked_mul`/`checked_add` y `fmt_error`.
Clase: `seg/entrada-provoca-panico`

### SEG-04 · observación · Guardar en otra carpeta copia rutas `elementos[].arbol[].archivos[].ruta` sin confinarlas
Criterio violado: clase `seg/ruta-fuera-de-carpeta`; zona sensible `project_io`.
Dónde: `crates/redes-core/src/project_io.rs:66-87` (`store_element_copies`) / CLI para agentes y proyecto.
Qué pasa: con `..` la escritura cae fuera de la carpeta, sin comprobar el `blake3`. No se encontró «guardar como» en la app ni la CLI; el camino existe en la API.
Cambio mínimo: validar al abrir que cada `ruta` empiece por `copy_folder(huella)` y pase `stays_inside`; comprobar `blake3` antes de escribir.
Clase: `seg/ruta-fuera-de-carpeta`

### SEG-05 · observación · Los `modulos` de una receta se leen y escriben donde diga el JSON
Dónde: `crates/redes-core/src/bake.rs:445-449` y `crates/redes-cli/src/hornear.rs:688-693` / Biblioteca y recetas.
Qué pasa: un módulo `..\..\x.py` se lee fuera de la receta y se escribe fuera de `cache/receta.<pid>`; Blender lo importa. Riesgo bajo (D138: solo capa oficial o `--receta`).
Cambio mínimo: cada módulo es un solo componente normal terminado en `.py`.
Clase: `seg/ruta-fuera-de-carpeta`

### SEG-06 · observación · El botón «Ficha» abre con `explorer` lo que diga un índice encontrado subiendo de carpeta
Dónde: `crates/redes-core/src/family_sheet.rs:168-172` y `:227-233`, `crates/redes-app/src/sheet_link.rs:174-180` / Inspector.
Qué pasa: un índice de fichas en un ancestro (p. ej. Descargas) que apunta a un `.bat` se ejecuta al pulsar «Ficha».
Cambio mínimo: exigir un `.md` dentro de la carpeta (`stays_inside`) antes de mostrar el botón.
Clase: `seg/entrada-sin-validar`

### SEG-07 · observación · El tope de la ortofoto cuenta píxeles, no bytes, y el decodificador va sin límites
Dónde: `crates/redes-core/src/orthophoto.rs:29` (`MAX_PIXELS`), `:806` (`Limits::unlimited()`), `:867`, `:764-772` (`to_rgba8()` sin soltar la imagen) / Terreno y ortofoto.
Qué pasa: un TIFF RGB de 16 bits cerca de 600 Mpx: 3,6 GB decodificado + 2,4 GB RGBA, hasta ~7 GB con RGBA16; el comentario de `:27-28` supone ~4 GB. Cálculo de bytes, no medido.
Cambio mínimo: medir el pico con una imagen sintética; topar bytes (`OrthophotoTooLarge`) o convertir por bandas.
Clase: `seg/entrada-sin-validar` (incluye REN-05)

#### DAT

### DAT-04 · observación · DXF de ida y vuelta: un atributo de texto cambia de tipo, de valor o de caracteres
Criterio violado: REVIEW «Contrato roto: DXF de ida y vuelta»; DOMINIO, «el plan reimportado es igual al exportado».
Dónde: `crates/redes-core/src/export.rs:997` (texto tal cual; `;`→`,`, `|`→`/`), `:964-973` (unidad y fuente de `datos` pierden `;|=`), `ingest.rs:2639-2652` (`parse_valor`: i64, f64, bool) / Salida, Entrada.
Qué pasa: `Text("007")` vuelve `Int(7)`, `"1e3"` vuelve `Num(1000)`, `"true"` vuelve `Bool`, `"nan"`/`"INF"` vuelven no finitos y el proyecto ya no se puede guardar; `"PVC; PN10"` vuelve `"PVC, PN10"` y la fuente `"SWMM|v5"` vuelve `"SWMM v5"`, sin aviso.
Cambio mínimo: marcar el tipo y escapar de forma reversible al exportar; como mínimo, no convertir `inf`/`nan`.
Clase: `arq/contrato-roto` (incluye ING-06)

### DAT-05 · observación · Las copias de elementos fijados se comprueban por tamaño y nunca por su BLAKE3
Dónde: `crates/redes-core/src/project_io.rs:71`; `PinnedFile.blake3` (`pinned_element.rs:139`) no se lee en ningún sitio / Biblioteca y recetas.
Qué pasa: una copia dañada o cambiada del mismo tamaño se dibuja como la fijada (D130).
Cambio mínimo: comparar el BLAKE3 al abrir o al guardar; aviso o error con código.
Clase: `dat/proyecto-danado`

### DAT-06 · observación · Guardar no repara un archivo de terreno u ortofoto con la cabecera bien y el cuerpo dañado
Dónde: `crates/redes-core/src/terrain_file.rs:99`, `:176-193`; `ortho_file.rs:656`, `:680-686` / Terreno y ortofoto.
Qué pasa: tras una copia parcial, Guardar ve la cabecera y no reescribe; al reabrir, `E_TIN_INVALIDO`. Contradice `terrain_file.rs:9-12`.
Cambio mínimo: comprobar además el largo declarado y reescribir si no cuadra.
Clase: `dat/proyecto-danado`

### DAT-08 · observación · Al abrir no se comprueba que los extremos de cada tramo existan
Dónde: `crates/redes-core/src/project_io.rs:255-292` (`validar_identidad`) / CLI para agentes y proyecto.
Qué pasa: un tramo vivo que apunta a un id inexistente o borrado abre sin error; no se siguió qué hacen después los consumidores.
Cambio mínimo: en `validar_identidad`, tramos vivos → nodos vivos; si no, `E_STATE_*`.
Clase: `dat/proyecto-danado`

#### REN
Ningún hallazgo REN viola una regla escrita; todas las cifras son estimaciones por número de operaciones, sin medir.

### REN-01 · observación · Con un filtro activo, cada movimiento de cámara reparte las etiquetas de toda la red en tiempo cuadrático
Dónde: `crates/redes-app/src/main.rs:1849` y `:1874` → `rebuild()` → `crates/redes-core/src/view.rs:1737-1774` (`etiquetas`), `:1760` (poda saltada con filtro), `:1766` (`pieza_partes` para preguntar `is_empty`), `:2079-2098` (`acomodar_etiquetas`, O(7·E²)) / Revisión en 3D.
Qué pasa: con 20 000 nodos «pendiente», ~2,8·10⁹ comprobaciones por evento de arrastre. El banco no mide `etiquetas` con filtro.
Cambio mínimo: recortar al viewport y a las N más cercanas antes de acomodar; predicado barato; fase de banco «cámara con filtro».
Clase: `ren/sin-medicion`

### REN-02 · observación · `legs_of` recorre todos los tramos por cada pieza con DN, aunque existe `tramos_de`
Dónde: `crates/redes-core/src/piece_inputs.rs:235-241`; índice en `model/indice.rs:290`; llamado antes de la caché en `mallas.rs:69`, y en `view.rs:857`, `:1766`, `validar/bend_angle.rs:22` / Piezas de respaldo.
Qué pasa: O(N_accesorios·L) en cada reconstrucción tras cada clic de revisión; el banco solo genera pozos, que salen antes.
Cambio mínimo: `p.tramos_de(n.id)` y accesorios de agua potable en la red del banco.
Clase: `ren/banco-empeora`

### REN-03 · observación · `validar` tiene dos reglas O(n²) sin índice espacial y corre en el hilo de UI
Dónde: `crates/redes-core/src/validar/integrity.rs:371-409` (`piezas_solapadas`), `:324-330` (tramos duplicados); `crates/redes-app/src/validacion.rs:42` síncrono / Validar.
Cambio mínimo: usar la `Rejilla` existente y `tramos_de`; fase `validar` en el banco de 20k.
Clase: `ren/sin-medicion`

### REN-04 · observación · Cifras de docs/21 sin banco y presupuestos de release que el CI nunca ejecuta
Dónde: `scripts/check.ps1:194` (solo `--test banco` en release); `rendimiento.rs` con `*_RELEASE` sin correr; `#[ignore]` en `terreno_de_20m`, `saving.rs:292`, `banco_aplicar_con_terreno`; `network_tree/tests.rs:260` sin umbral / Terreno y ortofoto.
Cambio mínimo: `cargo test --release --test rendimiento` en `-Completo`; umbrales para importar ortofoto, guardar y árbol.
Clase: `ren/banco-empeora`

### REN-06 · observación · La pieza de la biblioteca se busca con `find` lineal por cada nodo
Dónde: `crates/redes-app/src/modelos.rs:227`, `main.rs:728`, `crates/redes-core/src/cantidades.rs:257`, `blender_scene.rs:395`, `:589` / Biblioteca, Cantidades, Salida.
Cambio mínimo: `HashMap<&str, &Entrada>` por pasada.
Clase: `ren/sin-medicion`

### REN-07 · observación · El DXF busca los nodos exportados con `find` lineal por enlace
Dónde: `crates/redes-core/src/export.rs:452-461` / Salida.
Cambio mínimo: `p.node(id)` más `scope.keeps_node`.
Clase: `ren/sin-medicion`

#### FIA

### FIA-01 · observación · La vista 3D no se recupera cuando se pierde la GPU
Criterio violado: contrato de `rune::Compositor::render` (`vendor/rune/crates/rune/src/compose.rs:45-48`: rehacer recursos cuando cambia `f.device_key()`).
Dónde: `crates/redes-app/src/gpu3d.rs:1071-1083` (`ensure` solo mira tamaño y formato), `:1457-1513`; `device_key()` solo en `:1609` (verificado) / Revisión en 3D.
Qué pasa: tras Modern Standby o un TDR, Rune reengancha la GPU con el mismo compositor; pipelines, buffers y escena siguen en el dispositivo muerto y el lienzo 3D queda vacío hasta reiniciar, sin aviso.
Nota del consolidador: el auditor lo dio por bloqueante; se baja a observación porque no hay pérdida de datos (reiniciar la app lo arregla), no viola una regla de STANDARDS, ARCHITECTURE ni del mapa, y no se reprodujo.
Cambio mínimo: guardar `device_key` en `Compositor3d` y, si cambia, vaciar recursos y poner `uploaded_generation = 0`.
Clase: `fia/error-tragado`

### FIA-04 · observación · Blender corre sin tiempo de espera
Dónde: `crates/redes-cli/src/hornear.rs:640-651`, `exportar_blender.rs:228`, `exportar_ifc.rs:215-225` (`Command::output()` sin plazo) / Biblioteca y recetas, Salida.
Qué pasa: Blender colgado deja al agente bloqueado sin sobre y con temporales.
Cambio mínimo: `spawn` con plazo (`--timeout`), `kill` y un `E_*` que diga cuánto esperó.
Clase: `fia/error-tragado`

### FIA-06 · observación · Un pánico en el hilo de guardado tumba la app
Dónde: `crates/redes-app/src/saving.rs:107-110` (`resume_unwind`), también desde `Drop` (`:144-150`) / Revisión en 3D.
Cambio mínimo: convertir el `Err(payload)` de `join` en `RedesError` `Internal`, con `dirty` intacto.
Clase: `seg/entrada-provoca-panico`

### FIA-07 · observación · Si el guardado de la CLI falla, la pista siempre dice «Verifique la ruta»
Dónde: `crates/redes-cli/src/main.rs:844-848`, `:1449-1460` (`io_hint`) / CLI para agentes y proyecto.
Qué pasa: `E_NO_FINITO … en PZ-3` o `E_IO_BLOQUEADO` mandan a revisar la ruta.
Cambio mínimo: pista por código en `io_hint`.
Clase: `fia/error-tragado`

### FIA-08 · observación · Errores de caché descartados sin rastro
Dónde: `crates/redes-app/src/main.rs:1210`, `surfaces_panel.rs:76` (`let _ = store_pyramid_cache`), `crates/redes-core/src/ortho_file.rs:863` (`compose_coarse(..).ok()` en un `OnceLock`) / Terreno y ortofoto.
Qué pasa: carpeta de solo lectura: la pirámide se rehace en cada apertura sin decirlo; un fallo pasajero deja la ortofoto del pintor apagada toda la sesión.
Cambio mínimo: llevar el error a un aviso y no guardar fallos pasajeros en el `OnceLock`.
Clase: `fia/error-tragado`

### FIA-09 · observación · Los hilos de teselas del terreno no avisan si mueren
Dónde: `crates/redes-app/src/terrain_gpu.rs:124`, `:131-145`, `:344-346`, `:477-479` / Revisión en 3D.
Qué pasa: si el trabajador muere, `in_flight` no se vacía, `busy()` queda en true y la ventana dibuja sin parar.
Cambio mínimo: con el canal desconectado, vaciar `in_flight`, avisar y dejar de animar.
Clase: `fia/error-tragado`

### FIA-10 · observación · Una nube LAS truncada o ilegible se reporta como «no es LAS»
Dónde: `crates/redes-core/src/las.rs:830-831` (`read_exact(..).ok()`) / Terreno y ortofoto.
Cambio mínimo: propagar el error como E/S o «archivo truncado».
Clase: `fia/error-tragado`

#### PRU

### PRU-02 · observación · El oráculo del DXF de ida y vuelta (`proyecto diff`) da por igual lo que cambió
Criterio violado: REVIEW «Contrato roto: DXF de ida y vuelta»; fila del mapa «DXF de ida y vuelta».
Dónde: `crates/redes-cli/tests/dxf_round_trip.rs:83-87,103,121,225` → `crates/redes-core/src/diff.rs:311-315` (atributos por `as_f64()`), `:37-38` (tolerancias 0,01 m y 0,001 m) / Entrada, Salida.
Qué pasa: `Num(3.0)` e `Int(3)` comparan iguales: por eso la prueba pasó con `fabrica-configurar-r0-ING-01` dentro; tampoco ve DAT-04.
Cambio mínimo: comparar además los atributos con su tipo, con tolerancia 0 o la que confirme DOMINIO.
Clase: `pru/test-no-falla-sin-cambio`

### PRU-03 · observación · `comando-fallido-intacto` cubre 9 de las 18 variantes de `Comando`
Criterio violado: fila del mapa «Proyecto dañado: un `Comando` fallido modifica el proyecto».
Dónde: `crates/redes-core/tests/propiedades_proyecto.rs:201-224` frente a `base/command.rs:285-395` / CLI, Entrada.
Qué pasa: faltan `ImportarCatalogo`, `ImportarOrtofoto`, `Reimportar`, `AsignarModelo`, `AsignarPiezasHorneadas`; las importaciones solo fallan por «archivo inexistente».
Cambio mínimo: añadirlas con `aplicar_con` sobre fuentes en memoria y entregas truncadas.
Clase: `pru/criterio-sin-test`

### PRU-04 · observación · Las pruebas con Blender o IfcOpenShell pasan sin comprobar nada en el CI
Dónde: `crates/redes-cli/tests/exportar_ifc.rs:241-244`, `:269-276`, `exportar_blender.rs:209,305`, `hornear.rs:578,638,670`, `familias_rd_m9.rs:176`, `biblioteca_compartida.rs:506`; `.github/workflows/ci.yml` sin Blender / Salida, Biblioteca.
Qué pasa: sin Blender, `eprintln!("skipped…"); return;` sale verde; la única prueba que escribe y relee un IFC nunca corre en el CI y `features.md` marca `exportar-ifc` como activo.
Cambio mínimo: `#[ignore = "necesita Blender"]` y correrlos con `--ignored` en `-Completo` cuando haya Blender; `features.md` dice «parcial en CI».
Clase: `pru/test-no-falla-sin-cambio`

### PRU-05 · observación · Features sin prueba de punta a punta, en el mapa pero no en el registro
Dónde: `docs/fabrica/features.md`, `determinismo.md:48-51` / Piezas, Cantidades, Salida, Revisión en 3D, Entrada.
Qué falta: piezas de respaldo por la app, tornillería por unión por la CLI, `vista` SVG, y las parciales (SWMM/EPANET por la CLI, capturas con el binario real, `.glb` releído, `proyecto plantilla`, `empaquetar.ps1`, ortofoto en la app).
Cambio mínimo: seguir «Cuál escribir primero» de features.md, empezando por las dos de riesgo de número sin fuente.
Clase: `pru/criterio-sin-test`

### PRU-06 · observación · Dos casos de validación de DOMINIO.md sin prueba
Criterio violado: ING «los casos de validación de DOMINIO.md son pruebas con tolerancia explícita» (`docs/DOMINIO.md:58-64`).
Dónde: `crates/redes-core/tests/ingesta.rs:124-260`, `tests/despiece_uniones.rs:141-160` / Skills, Cantidades.
Qué pasa: nada lee los `.inp` de `tests/fixtures` para compararlos con el `.plan.json`; la tornillería de una brida usa «dato de prueba» y la tabla de norma está [POR CONFIRMAR].
Cambio mínimo: prueba que compare `.plan.json` con el `.inp` (texto en el test, sin adaptador, D5); decidir norma y tabla para la tornillería.
Clase: `pru/criterio-sin-test`

### PRU-07 · observación · Las propiedades siempre corren con 48 y 24 casos: no hay corrida nocturna
Dónde: `.github/workflows/ci.yml` sin `schedule`; nadie define `PROPTEST_CASES` aunque `propiedades_proyecto.rs:11` lo promete / CLI.
Cambio mínimo: job programado o paso en `-Completo` con `PROPTEST_CASES=1000`.
Clase: `pru/criterio-sin-test`

### PRU-08 · observación · No hay golden del formato `.redes`
Criterio violado: REVIEW «Contrato roto: esquema `redes.*`».
Dónde: `crates/redes-cli/tests/contrato.rs:1065-1084` solo mira `ok:true`; 31 `#[serde(default)]` en `model.rs`, sin `deny_unknown_fields` / CLI.
Qué pasa: renombrar un campo con `default` deja abrir las demos y pierde el dato en silencio.
Cambio mínimo: snapshot insta del `.redes` de La Esperanza con reloj fijo.
Clase: `pru/criterio-sin-test`

### PRU-09 · observación · Salidas sin golden
Dónde: 5 snapshots en total (`redes-cli/tests/snapshots`, `redes-core/tests/snapshots`) / Salida.
Qué pasa: sin golden ni huella `exportar planta`, `exportar perfiles`, `perfil`, `vista`, acta HTML, escena IFC/Blender, `.glb`.
Cambio mínimo: resumen con huella blake3 para cada salida sobre La Esperanza.
Clase: `pru/criterio-sin-test`

### PRU-10 · observación · El generador de `guardar-abrir-identidad` no produce atributos
Criterio violado: fila del mapa «Proyecto dañado: guardar y abrir no es la identidad».
Dónde: `crates/redes-core/tests/propiedades_proyecto.rs:372-424` (`Edit` no toca `attrs`; comentario de `:333-335` desfasado tras D145) / CLI.
Cambio mínimo: `attrs` generados (`Num` decimal y entero, `Int` amplio, `Bool`, `Text`) y `f64` de 17 cifras.
Clase: `pru/test-no-falla-sin-cambio`

#### ING

### ING-04 · observación · El GeoJSON exporta los atributos como texto sin unidad
Dónde: `crates/redes-core/src/export.rs:1090-1092`, `:1124-1126`, `valor_a_texto` en `:992-999` / Salida.
Qué pasa: `diametro` sale `"12000"` (mm) en un tanque y `"3"` (m) en un filtro.
Cambio mínimo: atributo numérico como `{valor, unidad}` del esquema; cambia el golden GeoJSON (spec).
Clase: `ing/dato-sin-fuente`

### ING-05 · observación · Volumen y área por familia son sumas parciales que parecen totales
Dónde: `crates/redes-core/src/cantidades.rs:91-124`; existe `sin_peso` (`:221-230`) pero no «sin volumen» / Cantidades y despiece.
Cambio mínimo: contar o listar los nodos sin medida junto a la fila.
Clase: `ing/dato-sin-fuente`

### ING-07 · observación · Una etapa que `stage_of` no puede leer desaparece del IFC sin aviso
Dónde: `crates/redes-core/src/ifc_scene.rs:268-283` (árbol de trabajo sin commit, en manos de otro agente) / Salida.
Qué pasa: `Num(3.5)` y `Bool` dan `None` y el objeto queda fuera de toda `IfcGroup`.
Cambio mínimo: aviso en el resumen del export por cada `etapa` ilegible.
Clase: `ing/dato-sin-fuente`

#### UX

### UX-02 · observación · Un `.redes` truncado se diagnostica como «falta `schema`» y se manda a regenerarlo
Dónde: `crates/redes-core/src/project_io.rs:182-187`, `:205-209`, `:238-245`; pista en `crates/redes-cli/src/main.rs:1455-1458` / CLI.
Reproduce: `head -c 300 d.redes > t.redes; redes -p t.redes proyecto info` → `E_PROJ_SCHEMA: el archivo no declara versión (falta schema)… regenere el .redes…`. Regenerar borra aprobaciones y observaciones.
Cambio mínimo: si el texto no es JSON, `E_FMT_PARSE` con línea y columna, sin proponer regenerar.
Clase: `fia/error-tragado`

### UX-03 · observación · Un aviso fijo de modelos o de GPU tapa todos los demás avisos
Dónde: `crates/redes-app/src/main.rs:2105-2111` (`aviso_gpu.or(aviso_modelos).or(aviso)`) / Revisión en 3D.
Qué pasa: sin GPU y con un modelo grande, «No se pudo guardar: E_…» nunca se ve.
Cambio mínimo: prioridad al aviso de la última acción o a los errores.
Clase: `ux/estado-faltante`

### UX-04 · observación · En la app los errores pierden la pista y se cortan; el proyecto que no abre deja un «Sin proyecto» mudo
Dónde: `crates/redes-app/src/project_actions.rs:133-135` (sin `e.hint()`), `main.rs:3058-3071` (corte a 72 caracteres), `main.rs:1249-1254`, `:427-430` / Inspector, Revisión en 3D.
Cambio mínimo: `error_text` con la pista; estado vacío con el mensaje entero al fallar la apertura.
Clase: `ux/estado-faltante`

### UX-05 · observación · Elegir en la búsqueda un objeto de una capa apagada lo encuadra pero no se ve
Dónde: `crates/redes-app/src/search.rs:222-232`, `crates/redes-core/src/view.rs:63-69` / Revisión en 3D.
Cambio mínimo: encender la capa de la red del objeto con aviso, como ya se hace con el filtro.
Clase: `ux/estado-faltante`

### UX-06 · observación · Los errores de uso de la CLI salen fuera del sobre JSON, en inglés y con salida 2
Criterio violado: contrato declarado en `crates/redes-cli/src/main.rs:4` («Toda salida es un sobre JSON `redes.envelope/1`»); fila del mapa «Contrato roto: `ok:false` ⇔ salida ≠ 0».
Dónde: `crates/redes-cli/src/main.rs:642` (`Cli::parse()`); `E_ARG_MISSING` (`error.rs:59`) nunca se emite / CLI.
Reproduce: `redes importar plan` → rc=2, stdout vacío, «error: the following required arguments were not provided: --archivo». Ya estaba en `docs/consejo/20-adversarial-datos.md` D-16 sin seguimiento.
Cambio mínimo: `Cli::try_parse()` y `Envelope::fail` con `E_ARG_*`; `--help`/`--version` aparte.
Clase: `arq/contrato-roto`

### UX-07 · observación · Los errores de lectura no nombran el archivo y salen en inglés del sistema
Dónde: `crates/redes-core/src/error.rs:204-210` (`RedesError::io` sin ruta) usado en `project_io.rs:204`, `sources.rs:44`, `:80`, `:158`, `export.rs:407`; pista en `redes-cli/src/main.rs:1459` / Entrada, CLI, Salida.
Reproduce: `-p noexiste.redes proyecto info` → `E_IO_NOT_FOUND: The system cannot find the file specified. (os error 2)`.
Cambio mínimo: `RedesError::io_at(path, …)` (ya usado en 47 sitios) y pista por código de E/S.
Clase: `fia/error-tragado`

### UX-08 · observación · La búsqueda corta en 60 resultados sin decirlo
Dónde: `crates/redes-app/src/search.rs:24`, `:117`, `:322-358` / Revisión en 3D.
Cambio mínimo: fila «y N más: escriba más».
Clase: `ux/estado-faltante`

### UX-09 · observación · La ayuda de la CLI tiene opciones y un grupo sin descripción
Dónde: `crates/redes-cli/src/main.rs` (`#[arg]` sin `///`) / CLI.
Reproduce: `--help`: `--pretty`, `--quiet`, `--nombre`, `--salida`, `--codigo` y el grupo `proyecto` en blanco; con `--quiet` un fallo no imprime nada y no se dice.
Cambio mínimo: comentarios `///`; decir en `--quiet` que solo queda el código de salida.
Clase: `ux/estado-faltante`

### UX-10 · observación · La revisión no tiene atajos para guardar, deshacer, aprobar ni observar
Dónde: `crates/redes-app/src/keyboard.rs:22-41` (solo `Ctrl K`, `F`, flechas) / Revisión en 3D, Inspector.
Cambio mínimo: `Ctrl S`, `Ctrl Z`, `Ctrl Y` llamando a lo que ya hace la cinta.
Clase: `ux/estado-faltante`

## Propuesta de cambios
Prioridad según los riesgos que eligió Jonnathan (número sin fuente, proyecto dañado, contrato roto)
y los límites duros de AGENTS.md. P1: bloqueantes de esos riesgos; P2: bloqueantes de proceso y
contratos; P3: observaciones. Cada cambio cita todos sus hallazgos; los 60 quedan asignados.

| # | Prioridad | Cambio | Hallazgos | Ruta |
|---|---|---|---|---|
| C1 | P1 | Guardar nunca deja un `.redes` a medias: NaN en borrados, ortofoto citada que falta, archivos de terreno dañados, tramos sin extremos | DAT-03, DAT-02, DAT-06, DAT-08 | bug (uno por hallazgo, cada uno con su test que lo reproduce) |
| C2 | P1 | Números con unidad y fuente en plano y cantidades | ING-01, ING-02, ING-05 | bug (ING-01, ING-02) + cambio pequeño (ING-05) |
| C3 | P1 | Contrato del `dato`: sin unidad o sin fuente no entra; atributos exportados con unidad; etapa ilegible avisada | ING-03, ING-04, ING-07 | funcionalidad (cambia el contrato del plan y el golden GeoJSON; decide Jonnathan) |
| C4 | P1 | Un solo escritor por `.redes` (cerrojo y revisión en disco) y manifiesto de biblioteca bajo cerrojo en el núcleo | DAT-01, ARQ-03 | funcionalidad (código `E_*` nuevo, toca CLI y app) |
| C5 | P1 | Cerrar sin perder la revisión: guardar o rescate al cerrar, `Ctrl S/Z/Y`, pánico del guardado como error | UX-01, UX-10, FIA-06 | cambio pequeño (con decisión de producto: guardar o rescate) |
| C6 | P1 | Abrir un `.redes` ajeno sin riesgo: hash validado, rutas confinadas con `stays_inside` común, LAS sin desborde, fichas y módulos confinados, huella de copias fijadas | SEG-01, SEG-02, SEG-03, SEG-04, SEG-05, SEG-06, DAT-05 | bug (SEG-01, SEG-03) + cambio pequeño (resto) |
| C7 | P2 | DXF de ida y vuelta fiel y oráculo que lo vea | DAT-04, PRU-02 | cambio pequeño (contrato roto: golden DXF) |
| C8 | P2 | Canal único sin huecos: banco de terreno por `aplicar_con`, guardias ampliadas (`canal.rs`, `io_ports.rs`), desviaciones medidas | ARQ-01, ARQ-02, ARQ-05, ARQ-04, ARQ-07 | cambio pequeño |
| C9 | P2 | `check` estable y honesto: presupuestos de reloj fuera del `check` de depuración, pruebas de Blender que no se saltan en verde, propiedades nocturnas, presupuestos release en `-Completo` | PRU-01, PRU-04, PRU-07, REN-04 | cambio pequeño |
| C10 | P2 | Contrato y mensajes de la CLI: errores de uso en el sobre, `.redes` truncado bien diagnosticado, rutas en los errores, pistas por código, ayuda completa | UX-06, UX-02, UX-07, FIA-07, UX-09 | cambio pequeño |
| C11 | P3 | Pruebas que faltan: variantes de `Comando`, features sin prueba de punta a punta, casos de DOMINIO, golden del `.redes` y de las salidas, atributos en la propiedad | PRU-03, PRU-05, PRU-06, PRU-08, PRU-09, PRU-10 | funcionalidad (varios tickets; PRU-06 necesita la norma de tornillería) |
| C12 | P3 | Rendimiento a 20k objetos: medir primero etiquetas con filtro, mallas con accesorios y `validar`; luego índices y tope de memoria de la ortofoto | REN-01, REN-02, REN-03, REN-06, REN-07, SEG-07 | funcionalidad (fase de banco antes de optimizar) |
| C13 | P3 | Fiabilidad del visor y de procesos externos: pérdida de GPU, cachés, hilos de teselas, LAS truncado, plazo para Blender | FIA-01, FIA-08, FIA-09, FIA-10, FIA-04 | cambio pequeño |
| C14 | P3 | Avisos visibles en la app: prioridad de avisos, pista en los errores, capa apagada en la búsqueda, lista cortada | UX-03, UX-04, UX-05, UX-08 | cambio pequeño |
| C15 | P3 | Capas intermedias con nombre en `module_layers.rs` | ARQ-06 | funcionalidad (ADR de capas, ya [POR CONFIRMAR] en ARCHITECTURE.md) |

Decisiones que necesita Jonnathan antes de construir: ING-03 (rechazar el `dato` sin fuente o
rellenarla con la del plan), UX-01 (guardar al cerrar o archivo de rescate), DAT-01 (código `E_*`
nuevo para «el `.redes` cambió en disco») y PRU-06 (norma y tabla de la tornillería).
