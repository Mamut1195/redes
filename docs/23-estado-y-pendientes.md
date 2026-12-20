# 23 — Estado y pendientes (traspaso)

Documento de traspaso: qué está hecho, qué falta y por dónde seguir. Las cifras vigentes están en
[`21-cifras-medidas.md`](21-cifras-medidas.md); las decisiones, en [`22-decisiones.md`](22-decisiones.md).

## Lo que está hecho y verificado

| Bloque | Estado |
|---|---|
| Registro | **47 familias / 321 subtipos** (el filtro percolador desde el 09/12, F20-07b, D87 e, D90), incluidas las 17 de la cadena de agua cruda; desde F15-03 (06/12, D52 ratificada por el usuario (06/12)) es dato: `crates/redes-core/data/familias.json` (`redes.familias/1`), embebido y validado al leerlo (`E_REGISTRO_FAMILIAS`), con su forma canónica vigilada por prueba (F15-03b; se regenera con `cargo test -p redes-core --lib regenerate_the_canonical_registry_file -- --ignored`) |
| Cadena completa | `redes proyecto cadena`: 120 objetos (71 nodos, 49 tramos; 90 hasta F20-13b, que añadió el ramal norte con codos y tee de catálogo y tres caseríos con séptico, FAFA e Imhoff; 115 hasta F20-07b paso 4, que añadió el caserío del filtro percolador) sobre **terreno real** (F17-09): recorte Copernicus GLO-30 junto a Guamote en EGM2008 (`demo/topografia/`, con atribución), de la bocatoma en la quebrada (3 227 m) a la descarga en el río Guamote (2 990 m); cotas derivadas del TIN, datos de demo |
| Modelos | importación, validación, medidas, caché, dibujo en el pase 3D, política de pesados, foco sobre el modelo, **selector en el inspector** y **anclas de conexión** (se leen del `.glb` y la tubería nace en el puerto, no en el centro) |
| Cantidades | `redes cantidades`: unidades, longitudes por DN/material (3D de cuadrícula con la de planta al lado, D30), volúmenes, pesos de una `densidad` declarada con fuente (sin tabla de la app, D26, F15-11b; en la lista de materiales, la del catálogo del fabricante o del despiece de una pieza propia, F15-11c), discrepancias y CSV |
| CAD | ida y vuelta DXF sin pérdida (46 familias y 7 arcos vuelven idénticos; la red a presión de EPANET, 9/9 nodos y 6/6 tramos, antes 1/9 y 0/6, y la de SWMM sin diferencias en `proyecto diff`, RD-B1, RD-I1), extremos de tramo por código, `W_OBJETO_DESCARTADO` por objeto que no entra, **bloques con atributos** por familia y GeoJSON con atributos |
| Calidad | **1111 pruebas** en 63 binarios de prueba (06/12, tras F15-14f, con las nuevas del lote en `session::batch`, `base::command_spec` y `sources` y las 5 de `redes-cli/tests/aplicar.rs`; 10 ignoradas; antes 1094 en 62, tras F15-14d, con las 8 nuevas de importación de `session` y la de las teselas al guardar; antes, tras F15-03, F15-16 y F15-14c, con las 4 de `redes-app/src/cli_equals_app.rs` y las 4 nuevas de `session`, y las 4 de `redes-cli/tests/canal.rs`, las 9 de `session` y las del canal de cambios; 9 ignoradas, entre ellas `banco_aplicar_con_terreno`; con Blender instalado; las de Blender se saltan sin él), clippy niega `unwrap`/`expect`/`panic!` fuera de pruebas en core, CLI y app, también en los `demo*` (F15-10, F15-07), arnés de **505 mutaciones** (las 8 de F15-14f, las 7 de F15-14c, las 7 de F15-14b, las 13 de F15-14a y las 14 de RD-I7b/I7c/M10 detectadas con `-Solo`), pasada completa en verde el 04/12 sobre 66ea891 (todas detectadas, ninguna «no aplicable»; registro en `out/mutar-completa-0412.log`) (las que tiene `scripts/mutar.ps1`, 04/12, con las 7 de F15-09, las 4 de F15-08 y 11 patrones renovados que ya no casaban con el código, las 6 de RD-M7, las 14 de RD-I4/I6 y RD-T5/T6/T7/T10, las 13 de RD-T1…T4, las 5 de RD-I3/I5/I7, las 4 de RD-I2, las 4 de RD-B1/RD-I1, las 4 de F15-10, las 12 de F21-06d, las 11 de F21-06c, las 10 de F21-08 —y la restauración que ahora pone la fecha de hoy al archivo: con la del respaldo cargo no recompilaba y el mutante seguía en el binario de la mutación siguiente—, las 10 de F21-05, con las 8 de F21-01, las 11 de F21-10 y `proyecto-nuevo-supone-crs` del CRS obligatorio, las 9 de F21-06 B, las 6 de F21-11 y `terreno-rejilla-gruesa` de F21-00, las 6 de F20-15, las 6 del consejo de F20-13 y las 7 del consejo de F20-15; pasada completa el 01/12: 196 en 37,8 min, 0 supervivientes, con 3 patrones renovados tras F20, `docs/21` §4.13), CI en GitHub. CI: la mutación se reparte en 4 trabajos paralelos (`mutar.ps1 -Parte n -Partes 4`, 240 min cada uno), porque la pasada entera (≈ 440 mutaciones a ≈ 50 s) pasó del límite de 360 min de GitHub el 04/12 sin ninguna superviviente |
| Formato (F15-01, D10, F21-06, F21-10, RD-I2, F15-14a) | solo se abre la versión vigente: `redes.project/11` desde F25-06 (D-3 (a); antes `/10`) (journal con el `Comando` completo en `comando`, F15-14a, D49; sin `terrain.epsg`; `fuentes[]` con `crs`, `reproyeccion` y `superficie`; `superficies` con las que no son la de referencia, F21-07), con cada superficie en `<nombre>.<hash>.redes-terreno` junto al `.redes` (`redes.terreno/1`, F21-06) (otra versión → `E_PROJ_SCHEMA`, con pista para regenerar desde la entrega) y `redes.plan/1` (otra → `E_FMT_VERSION`); tramos con `referencia_z` (D27); sin migraciones antes de v1; demos de `demo/` regeneradas a `/9` (F15-14a) con su archivo de terreno (F21-06, F21-10, F21-07) |
| Revisor (F13) | `redes validar` geométrico con panel Validación (F13-01, D6), `redes perfil` con el perfil fijo bajo la vista (F13-02; el botón Perfil del inspector se fue con F18-18), observaciones con historial (`objeto observar/observaciones/cerrar-observacion`, panel en el inspector, `redes.project/3`, F13-03, D7; sin conversión de `.redes` anteriores), `redes proyecto diff` (F13-05, compara estado y cada observación por id), `redes acta` en CSV (Excel, BOM y «;») o HTML imprimible (F13-04, sin autor si no se registró, D2), `redes importar reimportar` (F13-06, D9: empareja por código, conserva estados y observaciones, reinicia a pendiente el aprobado cuyo diseño cambió y exige `--aceptar-bajas` para dar de baja objetos con revisión). **F18-07 hecha** (07/12): `validar` gana `tapa_terreno` (rasante declarada del nodo o, sin ella, su tapa, frente al TIN de referencia, con `tapa_terreno_tolerancia_m` del usuario, que no tiene valor de referencia) y `fuera_terreno` (nodo o tramo sin TIN debajo); sin terreno o sin tolerancia, un único `no_evaluable` por regla; no corrige nada (D62 ratificada el 07/12) |
| Índices (F14-01) | `Project` indexa por id, por código y nodo → tramos (`model/indice.rs`, no se serializa; se rehace al abrir y al reimportar); 50k tramos: ingesta 91 s → 485 ms, escena 4,0 s → 49 ms, reimportar 167 s → 912 ms (`docs/21` §4.1). Un código dado de baja se puede reutilizar: la unicidad de códigos al abrir solo cuenta objetos vivos (los ids, todos). **D11**: nodos y tramos vivos comparten un único espacio de códigos; `add_node`/`add_link` rechazan el choque (`E_STATE_DUPLICATE_NAME`) y la ingesta lo descarta con aviso. La app busca por código con el índice (`node_by_code_mut`) |
| Pase 3D (F14-02, F14-03) | La cámara no regenera la malla (`ClaveMalla`, exageración vertical en la matriz, `rebuild()` sin `build_opts` en `--gpu3d`) y el búfer no se copia por frame (`Arc<[u8]>`, `Geometria::tomar`). Ciudad: cambio de cámara 6,03 ms → 0,008 ms; 30 → 0 regeneraciones en 30 cambios; 3,6 MB → 0 copiados por frame (`docs/21` §4.2). La escena `--snap pozos` vuelve a mostrar el pozo (miraba a un punto fijo de un demo anterior; lienzo vacío con y sin `--gpu3d`) |
| Rendimiento P1 (F14-04, F14-06, F14-07, F14-09, F14-10) | Caché de mallas por pieza y `Biblioteca` en `Arc` (F14-06); banco de 20k tramos con umbral en el CI (paso «Banco», release) y crecimiento 5k→20k (F14-10); perfil release con LTO fina y dependencias en `opt-level 2` en dev (F14-09); escena con cámara precalculada, sin `Vec` por triángulo y en hilos (F14-04); recorte por pantalla y `seleccion::RejillaSeleccion` para el clic (F14-07). 20k tramos, release: escena 30 → 7 ms, ingesta 392 → 182 ms, reimportar 697 → 349 ms; de cerca 444 → 5 ms (`docs/21` §4.3) |
| Pase 3D con instancias, LOD y recorte (F14-05) | `redes_core::scene3d`: las piezas se parten en prototipos indexados y compartidos, con tres LOD (completo, simple y caja) elegidos por radio en pantalla; la geometría fija va en lotes de 16×16 recortados por tronco de visión. `gpu3d.rs` usa búferes de índices e instancias con su shader. El tope es `min(512 MB, max_buffer_size)` y se avisa en la barra de estado. 20k tramos en una GPU de 256 MB: 1 110 MB (recortado) → **22,9 MB**, la red entera, primer frame 2,75 s → 135 ms y RAM 2,9 GB → 319 MB. El `.glb` comparte la malla de las piezas iguales y se escribe sin copias: 20k tramos 1,1 GB / 26 s → 26 MB / 3,6 s; pasar de 4 GB es `E_IO_TOO_LARGE` (`docs/21` §4.4) |
| Deshacer por diferencias (F14-08) | `redes_core::undo::History`: 20 pasos que guardan solo los nodos, tramos y entradas del journal que cambiaron (antes y después) más `revision`, `estado` y `next_slot`; rehace los índices si cambian altas, códigos o extremos. La app registra con `State::commit_edit`, deshace en su sitio y gana el botón **Rehacer**. 20k tramos, 20 pasos: ~270 MB → 14,9 kB (`docs/21` §4.5) |
| Limpieza del 27/11/2026 | Fuera el código muerto (11 funciones; `options`, `as_bool` y `by_category` quedan `#[cfg(test)]`), las 13 claves retiradas sin alias (`RETIRADOS`, `alias()`, `renombrados`: un plan que las use se descarta con «subtipo no existe», docs/20 §4.2), los `.glb`/`.png` sin uso, la copia `docs/demo/ciudad-san-bartolo.redes` y `spike/`. Docs corregidos (F15-11 parte): docs/01, README §Estado, docs/11 (poché, carriles, rayos X), docs/04, `vendor/LEEME.md` (no hay `vendor/parches/`), cifras de F14-01. `indice_al_dia` sigue `pub` y `#[doc(hidden)]`: lo usan las pruebas de integración (`tests/indices.rs`), que no ven `#[cfg(test)]` |
| Inspector de solo lectura (D12) | Se retiró «Parámetros (en vivo)» (`State::ajustar`, journal `ui.parametro`, que inventaba DN 200): la app no edita el diseño |
| Producto | plantilla, licencias de modelos, journal con fecha, paquete portable y **release 0.1.0 publicada** |
| Piloto SolidCraft (F24-30, 09/12) | **Pasa con dos huecos** (D122–D126, eran A33–A37, decididas por el usuario el 09/12): SolidCraft 0.60.0 modela sin ventana, desde un guion JSON, la válvula de compuerta DN 150 PN 10 como ensamblaje de 72 cuerpos (8 propios + 64 pernos, tuercas y arandelas ISO de su biblioteca); `.glb` (`chord 0,5`: 20 006 triángulos), STEP y BOM idénticos en dos corridas; ≈ 10 s y 254 MB; el BOM pasa al despiece fila a fila y `cantidades --grupo despiece` cuenta VL-111 (arandelas «—», sin fuente). Huecos: el `.glb` no trae `redes_parte` ni anclas (se añadieron a mano; F24-31). Siguen F24-32 (una planta, prueba de escala) y F24-33 (biblioteca de piezas de red). `out/piloto-solidcraft/LEEME.md`, `skills/redes-modelado/references/solidcraft.md` |
| Documentación | 28 documentos y el primer ADR (docs/28: spec de la biblioteca jerárquica, F25, D127–D143, decidida por el usuario el 10/12 (A38–A46 pasaron a D135–D143 el mismo día); `docs/adr/0001-biblioteca-jerarquica.md`; docs/27: realismo y detalle, gemelo digital hasta el perno, F24, D104–D126, aprobada por el usuario el 09/12, con el piloto SolidCraft en §9.1; docs/26: spec de la implantación y el recorrido, F23, D96, D97, D98–D103; docs/24: propuesta de la norma del usuario, RD-M7b; docs/25: propuesta de la fachada `api` y el canal de comandos, F15-13/14, propuesta del consejo aprobada por el usuario con D46 (el anclaje pasa a ser solo de dibujo, hecho en F15-14e)); los informes antiguos llevan aviso de cifras corregidas |
| Auditoría C1 · DAT-03 (14/12) | Guardar rechaza con `E_VALOR_NO_FINITO` un NaN o infinito en cualquier campo que el `.redes` escribe (objetos dados de baja, ubicación de observaciones, bbox, journal), con la ruta del campo; la ingesta DXF lee `inf`/`NaN` como texto o los descarta. Cierra también `fabrica-configurar-r0-DAT-01` |
| Auditoría C1 · DAT-08 (14/12) | Abrir rechaza con el nuevo `E_STATE_TRAMO_SIN_EXTREMO` (salida 3) un tramo vivo cuyo nodo extremo no existe o está dado de baja |
| Auditoría C1 · DAT-06 (14/12) | Guardar compara también el largo del archivo de terreno y de ortofoto y reescribe (o recopia) uno con la cabecera bien y el cuerpo cortado |
| Auditoría C1 · DAT-02 (14/12) | Guardar tras deshacer una ortofoto ya guardada la vuelve a escribir desde el archivo que el proyecto tiene abierto; una copia que falla es un error y el `.redes` no se escribe. Un proyecto que ya abrió sin su foto (`problem`) sigue guardando y citándola como estaba |
| Auditoría C6 · SEG-01 (14/12) | Abrir un `.redes` cuyo hash de ortofoto no son 64 hex (un carácter multibyte donde se corta el nombre, o una ruta) ya no da pánico ni arma con él el nombre del archivo: abre sin la foto y `problem` dice «hash de la ortofoto ilegible» |
| Auditoría C6 · SEG-02 (14/12) | `stays_inside` pasa a `storage` como guarda común; el nuevo `E_PROJ_RUTA_FUERA` (salida 1) rechaza al abrir una `biblioteca` o un `elementos[].modelo` absolutos, con unidad, UNC o con `..`, al leer un `biblioteca.json` cuya pieza sale de su carpeta, y en el canal (`asignar_modelo`, `asignar_piezas_horneadas`). Efecto: `hornear --carpeta` fuera de la carpeta del proyecto ya no registra esa biblioteca en el `.redes`. Queda sin tope el tamaño de lectura de los `.glb` en `modelos.rs` |
| Auditoría C6 · SEG-03, SEG-05, SEG-06 (14/12) | Un LAS 1.4 cuyo recuento por largo de registro desborda es `E_LAS_FORMATO` «está cortado» (antes, pánico en depuración); un módulo de receta solo es un `.py` junto a ella (`E_RECETA_INVALIDA`); un índice de fichas solo nombra `.md` dentro de su carpeta (`E_FMT_CAMPO`), así «Ficha» nunca abre un programa |
| Auditoría C6 · SEG-04, DAT-05 (14/12) | Abrir exige que cada copia fijada esté en la carpeta de su copia (`E_PROJ_RUTA_FUERA`) y que la que está presente tenga su tamaño y su BLAKE3; guardar en otra carpeta solo copia bytes con su huella. El nuevo `E_PROJ_COPIA_DANADA` (salida 1) lo dice |
| Auditoría · DAT-09 (14/12, revisión de DAT-02) | Una ortofoto cuyo archivo no mide los `datos.bytes` que cita el `.redes` abre sin la foto (`problem` dice los dos largos), como un hash ilegible; el proyecto se sigue guardando (antes la copiaba sobre sí misma y todo guardado fallaba con «la copia … no quedó completa»). DAT-02 tiene ya su prueba en disco (`DiskStorage`), que pasa en Windows. Lo que quedaba (un `.redes` con hash ilegible no se podía guardar) lo cierra DAT-12 |
| Auditoría C2 · ING-01 (14/12) | El plano DXF lee `largo`, `ancho` y `diametro` de una planta en la unidad que declara su familia (`diametro` es mm en el tanque y m en el filtro): un tanque de 12 000 mm mide 12 m en planta, no 12 km; un atributo sin unidad m o mm no se toma como medida. No da paridad con el 3D: el 3D solo lee `diametro` en el tanque y el pozo de bombeo (`piece_inputs.rs`, `declared_clear_diameter_m`); en filtro, captación, arenero, trampa de grasa y compuerta el plano escala por `diametro` y el 3D usa su tamaño por defecto (ING-09, abierto) |
| Auditoría C2 · ING-02 (14/12) | `cantidades` suma volumen y área solo en m³ y m² con fuente, por familia y fuente, y la fila nombra esa fuente (antes, siempre «modelo»); uno en otra unidad ni se suma ni se pesa: sale en `medidas_ilegibles` con «—» y el motivo |
| Auditoría C2 · ING-05 (14/12) | Una fila de volumen o área que no suma todos los objetos de su familia lo dice en la clave («saneamiento.pozo · 1 de 6 objetos») |
| Auditoría · revisión de C6 (15/12): DAT-10, DAT-11 | Una copia fijada alterada (p. ej. por `core.autocrlf`) ya no impide abrir: el proyecto abre, el elemento se dibuja con el respaldo de su pieza y `proyecto info` (`copias_danadas`) y la barra de la app dicen qué copia y en qué carpeta. `E_PROJ_COPIA_DANADA` queda solo para guardar en otra carpeta una copia cambiada después de abrir. Guardar en la misma carpeta no hashea nada; una copia ya dañada al abrir no viaja a otra carpeta (las sanas sí) |
| Auditoría · revisión de C6 (15/12): UX-11, DAT-12, SEG-08 | `hornear -p` con `--carpeta` absoluta dentro del proyecto registra la biblioteca relativa; `hornear` y `biblioteca aplicar` dan una pista propia para `E_PROJ_RUTA_FUERA`. Un hash de ortofoto ilegible ya no impide guardar y ningún guardado borra entonces la ortofoto de al lado. Un `terrain.datos.archivo` con unidad (`C:x…`) da `E_TIN_INVALIDO`. Quedan abiertos en el registro: SEG-09 (guardas de texto sin enlaces/junctions ni nombres de dispositivo), UX-12 («Guardar como» sin avisar que la foto o una copia dañada no viajan) y DAT-13 (caché de pirámide del terreno sin comparar el largo) |
| Auditoría · revisión de C2 (15/12): ING-08, ING-10, PRU-11 | `discrepancias` compara con el volumen de la pieza solo un `volumen_m3` en m³ con fuente: uno en litros ya no da un desvío de 99 900 % y queda en `medidas_ilegibles` con «—» y el motivo. `--grupo volumen` o `--grupo area` da las medidas ilegibles de las dos, como sus filas (`unreadable_measures`, mismo criterio que `quantity_rows`). El contrato de `cantidades` (`medidas_ilegibles` y la fila parcial «1 de N objetos» con su fuente) tiene prueba con el binario real y dos mutaciones en la CLI. Queda abierto en el registro ING-09: en filtro, captación, arenero, trampa de grasa y compuerta el plano DXF escala por `diametro` y el 3D usa su tamaño por defecto |
| Auditoría · revisión de C6, ronda 2 (15/12): DAT-14, UX-13, PRU-12 | Una copia fijada que falta al abrir avisa como una cambiada (`copias_danadas` dice «falta» y dónde) y el elemento se dibuja con el respaldo; guardar en otra carpeta la salta sin error de E/S (antes: `obra/` dañada → `otra/` sin aviso y con el modelo apuntando a un archivo inexistente → `tercera/` fallaba). Un proyecto recién importado con bytes pendientes no cambia. El aviso y `E_PROJ_COPIA_DANADA` piden restaurar la copia (git sin `core.autocrlf`) o crear el proyecto de nuevo con `proyecto nuevo` + `importar plan`, no reimportar (que conserva el elemento fijado); golden de `esquema` regenerado. `copias_danadas` de `proyecto info` tiene prueba con el binario real y mutación en la CLI |
| Auditoría C4 · DAT-01, ARQ-03 (15/12, construido, falta `revisar`) | **Un solo escritor por `.redes`** (D147 propuesta): la CLI retiene el `.redes` con el cerrojo del SO (`<x>.redes.cerrojo`, que un proceso muerto no bloquea) de abrir a guardar, salvo `--dry-run`; dos órdenes a la vez se siguen y ninguna pierde lo guardado; tras 10 s con el mismo dueño, `E_IO_BLOQUEADO` con pista. Guardar compara la revisión de la cabecera en disco con la abierta: si otro proceso guardó, `E_PROJ_CAMBIO_EN_DISCO` (5) sin escribir ningún archivo; la app guarda con la revisión que abrió o guardó y dice las dos en la barra. El manifiesto de la biblioteca lo escribe el núcleo bajo cerrojo (`importar`, `hornear`) y la poda va solo tras guardar. Cifra en docs/21 §4.40; demo `demos/un-escritor.tape` |
| Auditoría · revisión de C4 (15/12): FIA-01, FIA-02 | Reproducidos con el binario. Una orden que no puede tomar el cerrojo del `.redes` (carpeta de solo lectura, ruta sin bloqueos) ya no falla al abrir: corre sin él con `W_SIN_CERROJO`, y si guardaría falla con ese error sin escribir; un cerrojo retenido por otro sigue esperando y a los 10 s da `E_IO_BLOQUEADO`, también a una orden que solo lee. `-p` a un `.redes` que no existe da `E_IO_NOT_FOUND` sin crear carpetas ni `.cerrojo`. Pruebas en `redes-cli/tests/un_escritor.rs`, 5 mutaciones `cli-*cerrojo*` en `mutar.ps1` (C4-R1) |
| Auditoría · revisión de C4, ronda 3 (15/12): DAT-05 | Reproducido con el binario: sin cerrojo, `vista --salida`, `cantidades --csv` y `exportar` escribían en otra carpeta con `ok:true`, y `biblioteca hornear` escribía `biblioteca.json` (y podaba) sin retener el `.redes` (D147). Ahora sin cerrojo solo corre la orden que no escribe ningún archivo (`writes_files_while_running`, una rama por orden); las demás fallan con el motivo antes de escribir, y la poda exige el cerrojo tomado. Pista de `W_SIN_CERROJO`, `esquema` y docs/04 dicen la lista. Prueba `a_command_that_writes_files_does_not_run_without_the_lock`, 4 mutaciones `cli-sin-cerrojo-*` (C4-R3) |
| Auditoría C5 · UX-01, UX-10, FIA-06 (15/12, construido, falta `revisar`) | **Cerrar sin perder la revisión** (D148): al cerrar con cambios sin guardar la app deja junto al `.redes` el rescate `<nombre>.redes.rescate` (`redes.rescate/1`, núcleo `rescue` por `Storage`) y al abrir ofrece Recuperar o Descartar (o Conservar si es de otra revisión); un rescate dañado se dice y se deja; guardar (app o CLI) conserva lo que cita. `Ctrl S/Z/Y` como la cinta; un pánico del guardado es `E_INTERNO` con la ventana viva. Tras un rechazo `E_PROJ_CAMBIO_EN_DISCO` la barra dice que al cerrar los cambios quedan en el rescate (observación UX-04 de C4); salir de ese estado sin cerrar sigue abierto (A pendiente en docs/22). Demo `rescate` regrabada sobre `18ca052`; `check -Completo` en verde sobre ese commit (1754 pruebas, `evidencia/07-check-completo.txt` del cambio) |
| Auditoría C3 · ING-03, ING-04, ING-07 (15/12, construido, falta `revisar`) | **Contrato del dato** (D146): un `dato` del plan sin unidad o sin fuente (ausente, vacía o en blanco) rechaza el plan entero con `E_FMT_CAMPO`, nombrando cada objeto y clave; nada se rellena y el proyecto no cambia, también al reimportar y en seco. Un adimensional lleva `"unidad": "-"`. El GeoJSON exporta cada atributo numérico de familia como `{valor, unidad}` con la unidad de su esquema, o como número si no la declara (antes, texto). Una `etapa` que no es texto ni entero (`3.5`, `true`) sale del IFC fuera de todo grupo con un aviso `W_IFC_ETAPA_ILEGIBLE` por objeto y `resumen.etapa_ilegible`. La skill `redes-ingesta` lo exige. Cifra en docs/21 §4.41; demo `demos/contrato-dato.tape`; la prueba IFC con Blender (CA-10) queda `#[ignore]` hasta C9 |
| F25-06 · Cambiar el elemento o la versión de un nodo (15/12, construido, falta `revisar`) | **`redes biblioteca fijar`** (D136): `op` `asignar_elemento` en lugar de `asignar_modelo` (17 `op`), con las capas de quien llama, todo o nada y una entrada del journal con la referencia completa y la huella; publicar `@1.1` no cambia un proyecto en `@1.0` ni su lista de materiales; la entrada copiada a un lote fija lo mismo en otro proyecto o se rechaza si los bytes cambiaron. Deshacer y rehacer devuelven el árbol fijado; guardar borra las copias que nadie cita (ni el historial de la app, DAT-01 cerrado en el ticket 05b). Selector «Elemento» del inspector. `W_ELEMENTO_ALTERADO` en la CLI al abrir (+2 ms con 30 árboles, docs/21 §4.42). `biblioteca aplicar` y el selector «Modelos de la biblioteca» retirados; la pieza propia entra con `importar --glb --capa usuario` y cuenta por su despiece. `.redes` a `redes.project/11`. Prueba de feature `fijar_elemento.rs::feature_fijar_elemento_…`; demo `demos/fijar-elemento.tape`; decisiones menores en docs/28 §8.6 |
| Vista de cerca · VR-01, VR-02, VR-03, VR-08 (16/12, construido; `revisar` ronda 1: cambios requeridos, B1–B5; arreglo de la ronda 2 hecho, falta la ronda de cierre) | **Bocas al eje** (D149): el elemento fijado pone sus bocas en el eje dibujado de sus tubos y el `apoyo` solo decide sin tubos; la discrepancia es la regla `elemento_apoyo` de `validar` (aviso, umbral `elemento_apoyo_tolerancia_m` 0,01 m) y el inspector la dice con el mismo umbral en vez de las notas del respaldo (VL-111 fijada en la cadena: 0,500 m). **Clic por lo dibujado** (D153): cada tramo por los segmentos de su eje dibujado, recortados y con la exageración; el nodo gana solo sobre su marca; **Acercar** (`btn-acercar`) en la tarjeta. **Cadena demo horneada y versionada** (D151): `demo/cadena-completa.redes` con sus piezas (4,24 MiB), `scripts/hornear-cadena.ps1` y guardia sin Blender en `check` (CA-13). **Halo** (D152): botón `cinta-halo`, tecla `H`, `--sin-halo`, recordado en `%APPDATA%\Redes\preferencias.json`. Prueba de feature `versioned_scripts.rs::feature_vista_de_cerca_…`, demo `scripts/demo.ps1 vista-de-cerca`, cifras en docs/21 §4.43; tickets aparte VR-11…VR-17 (docs/18) |
| Paridad CLI–app · ROADMAP 15 (17/12, construido; `revisar` ronda 1 pidió cambios, arreglo de la ronda 2 hecho; falta la ronda de cierre y la puerta 3) | Lo que la ventana muestra se lee con la CLI por el sobre (D154): `objeto ver --codigo X` (la ficha del inspector por secciones, cada fila con su clave, su texto y su `Dato`), `proyecto historial [--codigo] [--limite]` (el journal con el comando pegable en un lote; `--codigo` sin distinguir mayúsculas, D11), `terreno aspecto` (lee el aspecto entero y cambia solo lo pedido con `aspecto_terreno` por el canal), `proyecto rescate` (D148 enmendada), `objeto lista --red --codigo-prefijo` con `red`, `proyecto info` con `capas` y `terreno.nodos_malla`, y `perfil --colector`. Lo que calculaba solo la app para su inspector baja al núcleo detrás de `api`. Guardia PARIDAD (`redes-app/src/paridad.rs`): cada botón, atajo y dato de la ventana con su camino, sin filas pendientes. Capturas de CA-25 iguales píxel a píxel (`out/paridad-cli-app/final/`), cifras en docs/21 §4.44, demo `scripts/demo.ps1 paridad-cli-app` |
| Respaldo visual · VR-04…VR-07 (19/12, construido; falta `revisar` y la puerta 3; capturas de aprobación rehechas en `out/respaldo-visual/`) | Para la red que llega sin hornear (D151): **tubo de cerca en la GPU** con 12 caras y junta en anillo, armado solo en las celdas cerca de la cámara, y paredes redondas lisas; **accesorio con bocas** y el tubo recortado en ellas (4° de margen de dibujo), **codo curvo** con `radio_curvatura` tal cual o 1 DN con nota, **rótula** en los quiebres de un tramo (solo de cerca y en el pintor); **válvula en un quiebre sin codo** (D150): aviso de `cambio_direccion` con 0,5° y fuente propia, marca ámbar del tubo de costado y la misma nota en el inspector y `objeto ver` (siete válvulas de la cadena de prueba, a propósito); **reja en su canal** del largo de la receta, con los colectores en sus caras y la nota del colector que entra aguas abajo. Cantidades, despiece, DXF, GeoJSON, `perfil`, `proyecto info`, journal y revisión idénticos a `main`; cambian `validar` (los avisos), el `.glb` y la escena de Blender (bocas, codo, canal). Decisiones en docs/22 D150 y D151; prueba de feature `versioned_scripts.rs::feature_respaldo_visual_…`, demo `scripts/demo.ps1 respaldo-visual` y `respaldo-visual-cli`, cifras en docs/21 §4.45. Abiertos para `revisar`: ADV-T1-03 (giro NaN), ADV-T1-05 (el árbol nombra las marcas según la cámara), ADV-04-03 y ADV-04-05; siguen VR-19 y VR-20 |

## Lo que falta (por orden de valor)

Revisión para v1 del 25/11/2026 (nota 5,5/10): el plan está en `docs/18-backlog.md`, fases **F12–F16**,
y en Linear (MAM-1085…MAM-1139). Se trabaja **por fases en orden**; no se abre una fase sin cerrar la anterior.

| Fase | Estado |
|---|---|
| F12 — Corrección de dominio | **cerrada** (F12-01…F12-15). Ingesta por skill guiada (D5) |
| F13 — Herramientas del revisor | **cerrada** (F13-01…F13-06): `redes validar`, perfil longitudinal, observaciones con historial, `redes acta`, `proyecto diff` y `importar reimportar` |
| F14 — Rendimiento con redes reales | **cerrada** (F14-01…F14-10). F14-04 aceptada por el usuario con ×2,7 a 20k (×3,7 a 50k, ×4,3 contando el perfil) en lugar del ×3 estricto; F14-08 (deshacer por diferencias) cerró la fase |
| F17 — Familias paramétricas en Blender | **cerrada** (28/11, F17-01…F17-14 aprobadas por el usuario; los 9 objetos sin receta pasan a F20-08b) (D14): Blender es la única fuente visual; familias paramétricas en todo; pieza piloto = pozo de inspección; termina con el demo de la cadena completa dibujado solo con piezas de Blender. Va antes de F15 (orden en docs/18 §Orden de fases vigente). **F17-01 hecha** (D15): se hornea con `bpy` sin ventana y scripts versionados (`tools/blender/build_manhole.py`, prototipo de pozo: ~2,0 s por pieza, `.glb` idénticos byte a byte; docs/17 §10), no con un MCP. **F17-02 hecha** (D16): `redes biblioteca hornear` resuelve los parámetros de cada objeto según el contrato `tools/blender/X.receta.json`, hornea en **un** proceso de Blender solo lo que no está en la caché `biblioteca/horneado/<clave>.glb` (100 pozos: 7,2 s; todo en caché: 86 ms y sin Blender) y apunta `modelo` a la pieza; un dato que falta no se rellena: queda la pieza de respaldo. **F17-03 hecha, falta que el usuario apruebe capturas y forma** (docs/17 §12): la receta del pozo dibuja cuerpo, cono excéntrico/concéntrico, escalones, marco, tapa (Geometry Nodes), losa y banqueta con canal; dato = diámetro interior, profundidad, espesor de pared y material (D17) más los tramos que llegan, que dan un ancla por tubo a su cota de solera (sin cota, `sin_ancla` y `W_SIN_ANCLA`); el modelo se apoya en solera − losa (ancla `solera`) y **sustituye** a la paramétrica con y sin `--gpu3d`; `extras` por nodo; `importar` conserva `extras` y anclas; la app ya no tumbaba de lado los `.glb` de Blender; la cadena hornea sus 18 pozos (7 piezas, 2,5 s) con el espesor como `Dato` de demostración; piloto versionado en `tools/blender/piloto/` con prueba de contrato sin Blender. Hecho también F18-12 (MAM-1155): el inspector muestra `—` sin `diametro_interior`. **Aprobado por el usuario** (28/11). **F17-04, F17-05, F17-06 y F17-07 hechas y aprobadas por el usuario (28/11)** (informes en `docs/familias/`): tubería por tramo comercial con campana, espiga y junta, instanciada a lo largo del tramo y recortada en la pared del pozo o en la boca del puerto del accesorio (`pipe_layout`); codo, tee, reducción, válvulas de compuerta, mariposa, retención y aire e hidrante de columna, girados con sus tubos; bocatoma de barraje fijo, desarenador longitudinal y cámaras de carga y quiebre; 10 unidades de PTAP y PTAR. **F17-11 y F17-12 hechas** (D18): `redes importar topografia` con el contrato `redes.topografia/1`, TIN restringido (`spade`) con quiebres, contorno y huecos, `importar terreno` retirado, UTM norte y sur, datum vertical (`E_DATUM`) y referencia de topografía en la skill. **F17-09 hecha, pendiente de aprobación de capturas** ([docs/familias/F17-09](familias/F17-09-ejemplo-real.md)): la cadena sobre el recorte Copernicus GLO-30 y el origen centrado al importar en un proyecto vacío (MAM-1176). **F17-08 hecha y aprobada por el usuario (28/11)** ([docs/familias/F17-08](familias/F17-08-recorrido.md)): las 22 recetas dan pieza a los 81 objetos de la cadena que tienen receta (VL-112, fin de línea, con brida libre: campo `extremo_libre` del contrato), `--sin-terreno` para ver lo enterrado con `--gpu3d` y recorrido de capturas en `out/f17-08/` (iso, planta, cada tramo con y sin terreno, foco y cortes de unidades, perfiles). F17-14 (ajustes del recorrido) y **F17-10 (biblioteca horneada, recetas, pilotos y skills en el paquete; `hornear` sin el repo) hechos, pendientes de aprobación**. Sigue F17-13 o F20-08b según decida el usuario |
| F20 — Fichas y catálogo del fabricante (D22, MAM-1177) | **en curso**: **F20-00a hecha**: contrato `redes.catalogo/1` (`crates/redes-core/src/catalogue.rs`) y `redes importar catalogo --archivo X --red agua\|saneamiento`; valida sin inventar (`E_CATALOGO_FALTA` con campo y DN, `E_CATALOGO_VALOR`, `E_CATALOGO_DUPLICADO`), lo no publicado se declara `no_publicado`/`no_aplica`; el proyecto guarda un catálogo por red y material en `catalogos` y en `fuentes`; ejemplos reales en `demo/catalogos/` (PVC Plastigama E/C Rev. 2021-11-07; PEAD Pavco Wavin NTP ISO 4427-2, ed. sept. 2025). **F20-00b hecha**: skill `skills/redes-catalogo` (cómo leer fichas en PDF, tablas y web; columnas, unidades y trampas DN/DE, S/SDR/PN, pulgadas; qué preguntar), con ejemplos trabajados de PVC y PEAD cuyos bloques JSON valida la CLI en una prueba de contrato. **F20-00c hecha, pendiente de que el usuario apruebe capturas** (`out/f20-00c/`): las recetas de tubería, codo, tee y reducción leen la fila del catálogo (fuente `catalogo` del contrato de receta, con `sin_catalogo` y `si_no_publica`) por red, material, DN y clase (accesorio: tipo, DN de bocas y ángulo del codo): exterior, interior, espesor, longitud, junta, ángulo e inserción, cada uno con su fuente en el parámetro `specification`; sin fila, la pieza de F17-04/05 rotulada «sin especificación de fabricante» en la salida de `hornear`, el manifiesto, el `.blend` y el inspector; lo `no_publicado` queda `—` o usa la tabla de forma para ese valor, rotulado; pilotos de tubo, codo y tee rehorneados. **F20-00e hecha** (capturas en `out/f20-00e/`): catálogo por **tramo → zona → red y material**; zonas en `zonas` de `redes.plan/1` (por `codigos` o `poligono`, `E_ZONA`), asignación de la entrega con `importar catalogo --zona X` / `--tramos A,B` (`E_CATALOGO_ASIGNACION`), sección «Catálogo del fabricante» del inspector con el nivel; espesor o DI obligatorio por fila. **F20-00f hecha** (captura en `out/f20-00f/`): el plan nombra el catálogo de cada zona (`catalogos`) y de cada tramo o accesorio (`catalogo`), asignado con las reglas de la CLI y todo o nada; zonas en el DXF propio (`REDES|1|Z`); `validar` informa `zona_catalogo_doble` y `zona_borde`; el inspector dice «no publicada por el fabricante». **F20-00d hecha** (captura en `out/f20-00d/`): `trazado` (`flexible`/`rigido`) obligatorio en `redes.catalogo/1`; `validar` informa `cambio_direccion` (radio de curvatura, codo del catálogo o deflexión de junta) o lo da por no evaluable con el motivo |
| F15 — Arquitectura | después de F17, ampliada con la fachada `api`, el canal único de comandos y las capas sin ciclos (F15-13…15); **F15-01 hecha por adelantado** (solo la versión vigente del `.redes`, D10, MAM-1115); **F15-06 hecha** (03/12, errores tipados: `RedesError` con `ErrorCode`, la CLI mapea por `match` y el catálogo de `redes esquema` sale de la misma tabla que el código de salida, lo que cierra RD-T4c; D41 ratificada por el usuario el 04/12). **F15-15 hecha** (04/12, capas sin ciclos: `base` con `SCHEMA_VERSION`, `ReglasValidacion` y `Observacion`, `model::indice`, `family_schema`; prueba `tests/module_layers.rs` con 25 aristas hacia arriba pendientes en F15-15b; D47 ratificada). **F15-15b hecha** (07/12, `redes-core` sin ciclos entre módulos: `KNOWN_UPWARD_EDGES` vacía; el dato baja a `base::catalogue`, `base::zone`, `base::today`, `error::exit`, `ortho_file::Orthophoto`; módulos bajos nuevos `screen`, `glb`, `port_frame`, `recipe_params` y `works_footprints`; `terrain_lod` y el sombreado pasan a `terrain::lod` y `terrain::shading`; D60 ratificada el 07/12). **F15-13a hecha** (06/12, módulo `redes_core::api` con reexportaciones por área, `prelude` fuera, prueba `tests/facade_only.rs` con la lista de archivos aún fuera de la fachada; D48 ratificada el 06/12). **F15-13b y F15-13c hechas** (06/12: la CLI y la app importan solo de `api`; `facade_only.rs` sin excepciones). **F15-14a hecha** (06/12: `Comando` cerrado y serializable en `base`, `api::aplicar`, `Efecto` y `Sesion` con deshacer; revisión y aprobación del proyecto en el núcleo; journal con el comando completo en `redes.project/9`, demos regeneradas; copia por `aplicar` 28 ms a 20k tramos, docs/21 §4.30; D49 ratificada el 06/12). **F15-14b hecha** (06/12: la revisión de la CLI y `proyecto aprobar` por `api::aplicar`, sobre derivado del `Efecto`, un solo guardado al final de `run` cuando sube la revisión, `fn mutates` fuera, `--dry-run` sobre una copia; D50 ratificada por el usuario (06/12)). **F15-03 hecha** (06/12: el registro de familias pasa a `data/familias.json`, `redes.familias/1`, con prueba de igualdad contra el código borrado, 46/312 idénticos; fuera `families_extra.rs`; D52 ratificada por el usuario (06/12); **F15-03b hecha** el mismo día: prueba de forma canónica del JSON). **F15-04 hecha** (06/12: claves de familia solo en la tabla `Family` de `family_key.rs`; la pieza paramétrica por familia es una fila de `GEOMETRY` en `view.rs` y el tipo de pozo un `ManholeKind`; prueba `tests/family_keys.rs`; 146 literales fuera de demos → 0; demos y capturas idénticas; D56 ratificada por el usuario (06/12)). **F15-14c hecha** (06/12: la app cambia el proyecto solo por `State::apply` y su `Sesion`, con deshacer y journal también para la superficie de referencia y el aspecto del terreno; `aspecto_terreno` con `TerrainLook` en `base`; superficies y reglas dentro de `aplicar`, también desde la CLI; prueba CLI = app; D53 ratificada por el usuario (06/12)). **F15-05 parcial** (06/12: ninguna función de más de 150 líneas fuera de `run`/`exportar` de la CLI y de `import_plan_into`/`importar_de_capa_info`; 18 partidas con capturas, árboles, demos y SVG idénticos; prueba `tests/function_length.rs` con una lista que solo encoge; lo que queda, en F15-05b). **F15-05b hecha** (07/12: `run`/`exportar` de la CLI e `import_plan_into`/`importar_de_capa_info` partidas en pasos con nombre; la CLI gana los módulos `exportar`, `cantidades`, `vista` y `crear`; demos, vuelta DXF e importación de planes idénticas; `KNOWN_LONG_FUNCTIONS` fuera: ninguna función > 150 líneas). Siguen F15-14e y luego F15-13d (cerrar a `pub(crate)`); F15-14d y F15-14f hechas el 06/12 (D55 ratificada; D58 ratificada por el usuario (07/12)), D46. Falta el agregado (F15-02) |
| F16 — Release v1 | pendiente (F16-01 ya cerrada por F12-09) |

Decisiones abiertas del usuario: A1 (vertedero), A2 (pozo profundo), sumideros de la topología
(`is_sink` en `topology.rs`: descarga, cuerpo receptor, reactor, laguna, sedimentador).
Validado en CAD real el 09/12: los 6 DXF R12 de las demos (planta, perfiles e ida y vuelta, de cadena y de ciudad) abren en AutoCAD (F19-06, F18-09).

Pendientes menores conocidos de F13 (no bloquean F14):

- (hecho 09/12, F18-24, capturas aprobadas por el usuario el 09/12 en `out/f18-24/`) **Rayos X sobre lo seleccionado, sin dientes de sierra.** Con rayos X el objeto seleccionado se pinta entero translúcido (0,35, como solera, fuste y escalera de un pozo): FP-001 deja ver el falso fondo, el medio y la columna. Los dientes de sierra del muro eran el pintor de la CPU: ordena por triángulo y pintaba las dos caras de cada muro delgado, así que la cara exterior del muro del otro lado ganaba a la interior en medio triángulo de cada segmento. Ahora no pinta las caras de un modelo de la biblioteca que dan la espalda a la cámara (`view::PieceLook`, `faces_camera`): los modelos son mallas cerradas con las caras hacia fuera (glTF); las piezas paramétricas no lo son (cilindros abiertos y enrollados hacia dentro) y bajo un corte las caras del fondo llenan el corte, así que en esos casos se pintan como antes. Arregla también los dientes sin rayos X con `--cpu` y pinta la mitad de triángulos (FP-001: 3008 → 1450). La vista GPU no cambia (no dibuja rayos X). Lo que queda: los tabiques de TF-001 asoman por el muro de delante con `--cpu` (F18-24b, ya pasaba y ahora menos). 3 pruebas y 4 mutaciones.
- (hecho 09/12, F18-25) Guiones y documentación al día tras el rediseño: los tres guiones de `docs/demo/` (`recorrido`, `recorrido-modos` con `--scene foco`, `recorrido-ciudad` con la ciudad y `--scene calle`) abren la pestaña de la cinta antes de pulsar su botón y usan `vidrio-btn-*` para la barra de vidrio; docs/04 §5.4 explica qué clave está en pantalla (cinta plegada a 1280 × 800); docs/11 y docs/04 sin «barra superior». La prueba `versioned_scripts` de la app reproduce cada guion versionado y falla con una clave que no está en pantalla, un guion sin fila o una opción de la app en docs/04 que la app ya no lee. Los guiones de `out/` (ignorados) no se arreglaron: `out/f18-vista-2/despues/planta.script.json` (`btn-planta`: hoy `vidrio-btn-planta`), `out/f18-02/despues/aviso-error.script.json` (`btn-aprobar-proyecto`, en Revisión: abre en Revisión, pero la cinta plegada lo esconde: antes `pestana-revision`), `out/f18-02/despues/resultado-acta.script.json` y `out/f18-vista-2/despues/resultado-acta.script.json` (`btn-acta-html`: antes `pestana-proyecto`).
- (hecho 08/12, F18-02, D78 ratificada por el usuario el 09/12) Acciones de revisión en la app: sección **Proyecto** (Aprobar proyecto, Reimportar…, Acta HTML/CSV y Exportar DXF, GeoJSON, glTF, Cantidades CSV, Planta DXF, Perfiles DXF) y **Reabrir** en el inspector, con la misma función del núcleo que cada orden (`redes_core::deliverables`), el mismo archivo, el mismo `E_*` y la misma entrada de journal (pruebas «cli = app» con el binario real); diálogo de archivos de Rune y, sin él, el archivo junto al proyecto. Pendiente: ratificar D78, que el consejo mire `out/f18-02/`, y llevar la sección a la barra lateral de F18-14; Blender e IFC siguen solo en la CLI.
- (hecho 09/12, F18-23b, F18-16e, F18-20b; D121 ratificada por el usuario el 09/12) Tres arreglos de `--scene validar`. El recuadro verde de la selección envuelve la pieza paramétrica, que en el Imhoff es mayor que la horneada: la escena encuadra ahora también esa caja (`api::escena::selection_frame_box`) y el recuadro de TI-001 ya no asoma bajo la barra de vidrio. Ir a un hallazgo (lista o escena) abre «Obras visibles» alrededor de la selección, como **Foco**: el tubo enterrado de CL-307 se ve bajo su anillo. La luz cálida baja de 0,9 a 0,6 (0,45 a 0,3 en el tema claro): el centro del halo ámbar ya no se lava a amarillo pálido. Capturas antes/después en `out/f18-23b/`, aprobadas por el usuario el 09/12.
- (hecho 09/12, F18-19, F18-20, F18-16d a medias; D88 h ratificada por el usuario el 09/12) Rediseño, quinta ronda: la luz del prototipo sobre el 3D real. El pase 3D y la interfaz se dibujan en un cuadro `Rgba16Float` que un pase propio decodifica a lineal, y rune-light (ya dependencia de la app) los ilumina con una luz fría de ambiente y una cálida sobre la selección; la barra de vidrio, la tarjeta y la leyenda proyectan sombra. Alrededor de la selección hay un halo y un anillo, en ámbar o rojo si la última validación halló al objeto incumpliendo, y la luz toma ese tono; conviven con las esquinas verdes de RD-I7f. La luz se enciende sola en una tarjeta dedicada (+0,4 ms por cuadro a 1280 × 800 y +1,4 ms a 2560 × 1600 en la NVIDIA) y con el detalle Alto en cualquiera; en la integrada de referencia costaría +5,2 y +17,3 ms, así que ahí Automático la deja apagada (docs/21 §4.36). No mueve ninguna cota ni geometría. En `--scene validar` la etiqueta del objeto anillado se aparta del anillo. Capturas en `out/f18-rediseno-5/`. F18-16e y F18-20b se hicieron después (arriba); quedan F18-17d y F18-22f.
- (hecho 09/12, F18-15c, F18-16c, F18-17b, F18-17c, F18-18b, F18-18c, F18-18d, F18-18e; D88 g ratificada por el usuario el 09/12) Rediseño, cuarta ronda: la cinta arranca plegada en sus pestañas en una ventana de menos de 900 puntos de alto (la de 1280 × 800 con que abre la app) y las pruebas de legibilidad miden con esa disposición; la tarjeta sigue el orden del prototipo (Geometría tras Aprobar y Observar, latitud y longitud como sus filas) y su cuerpo por fin se desplaza; **Tabla ▴** en el perfil con los pozos y tramos de `redes perfil`; el tubo elegido se lee aparte de los que incumplen en el perfil (banda, borde y código) y en la vista 3D (línea lejana en el verde de la selección); el título del perfil dice la misma exageración abierto o plegado; las capturas con `--seleccion` salen con el árbol en su fila y la escena `validar` conserva su cámara. Capturas en `out/f18-rediseno-4/`. Queda F18-22f (etiqueta tras el nodo a 1280 × 800), F18-16d (el anillo tapa la etiqueta en `--scene validar`) y F18-17d (a 1280 × 800 la tarjeta corta la Geometría de un tramo con hallazgo).
- (hecho 09/12, F18-15b, F18-16b, F18-17, F18-18, D88 ratificada por el usuario el 09/12) Rediseño, tercera ronda: el **inspector** es una tarjeta flotante a la derecha de la vista con el tema de la ventana (tarjeta del hallazgo arriba con Medido, Umbral y regla; familia · red, código grande y chip de estado; Aprobar y Observar al journal; Geometría con la unidad en gris; procedencia e historial), sin perder ninguna clave del panel de antes (prueba con la lista de PZ-302 y CL-307); el **perfil longitudinal** del colector de la selección está siempre bajo la vista (selección y hallazgos marcados, clic selecciona, plegable, `--perfil-plegado`; `perfil_panel` borrado); la vista de revisión, el viaje a un hallazgo, el anillo y las etiquetas respetan la franja de la barra de vidrio y la tarjeta; el árbol revela con la red y la familia a la vista. El rótulo del anillo y `--rotulo arriba` se fueron. Capturas en `out/f18-rediseno-3/` aprobadas por el usuario el 09/12.
- (hecho 09/12, F18-14b, F18-14c, F18-14d, F18-14e, F18-22e, F18-15, F18-16) Rediseño, segunda ronda: la cinta tiene **alto fijo** en todas las pestañas y lo que no cabe cae de la **⌄** de su grupo (Terreno entera a 1280 px; **Hallazgos ⌄** tras validar, con el filtro entero); la vista ocupa todo el alto que deja la cinta en cualquier pestaña y plegada (`first_canvas`, `--cinta-plegada`); lo que se dibuja sobre la vista lleva la tinta del oscuro también en el tema claro; **árbol de la red** en la barra lateral (red › familia › objeto, conteos, punto de estado, ▲ con hallazgo, selección de ida y vuelta con `reveal` sin cortar la fila de arriba; 20k tramos medidos en `docs/21`); **barra de vidrio** con Planta, Isométrica, Perfil, Foco, Corte, Rayos X y Explosión, que llama a los mismos botones de la pestaña Vista; la prueba de la etiqueta de TB-003 mide el lienzo de la ventana real. Capturas en `out/f18-rediseno-2/`. Siguen F18-17 (inspector flotante), F18-18 y F18-19/20
- (hecho 09/12, F18-14, D84 ratificada por el usuario el 09/12) Estructura del rediseño con **cinta por pestañas** (Revisión, Vista, Terreno, Proyecto): barra lateral con marca, proyecto, CRS, búsqueda, tarjeta Revisión y capas con conteo y ojo; panel principal enmarcado con la ruta red › familia › código, Validar y Exportar DXF; ninguna acción de antes se perdió (prueba con la lista de los 46 controles). Arreglado de paso F18-02f (la barra de estado acorta el aviso por el medio). Pendiente: que el usuario mire `out/f18-rediseno-1/` y ratifique D84; tickets F18-14b (Terreno no cabe a 1280 px), F18-14c (leyenda y etiquetas en el tema claro), F18-14d (filtro cortado y lista de hallazgos en la cinta) y F18-22e (etiqueta de TB-003 con el lienzo de la cinta).
- (hecho 09/12, F18-13) Rediseño, primer paso: tema oscuro y claro con los colores y la tipografía del prototipo (`redes-app/src/look.rs`; **Oscuro**/**Claro**, `--tema`), cifras tabulares y valores del inspector alineados por el punto decimal; capa **Estructuras comunes** para los 8 objetos `comun.*` de la cadena (el prototipo decía 9) (antes iban con el alcantarillado en el pintor y con «Edificios» en la vista GPU), con su conteo en cada chip de red. Pendiente: capturas con F18-14 y aprobación del usuario.
- (hecho 08/12, F18-02b) Dos pruebas intermitentes de `redes-core` eran carreras entre pruebas del mismo binario por un archivo temporal de nombre fijo (solo con el id del proceso), no fallos del producto: `a_plan_in_another_datum_than_the_terrain_is_e_datum` y otras dos pruebas de datum de `tests/topografia.rs` escribían el mismo `redes-topo-plan-egm2008-<pid>.json` y una leía el de otra a medio truncar (`E_FMT_PARSE: EOF`; 12 de 150 corridas de `topografia -- datum`); `session::tests::a_failed_import_leaves_the_project_as_it_was` y `every_import_reads_from_memory…` exportaban, leían y borraban el mismo `redes-14d-<pid>.dxf` (`Access is denied` al leer mientras la otra lo reemplazaba; 1 de 300). `write_temp` da un nombre por llamada y el DXF de la prueba se arma en memoria con `export::dxf_text`; tras el arreglo, 0 de 300 y 0 de 600. `rendimiento::el_terreno_de_1m_cabe_en_el_presupuesto` sigue sensible a la carga de la máquina (mide tiempo de pared), sin cambios.
- (hecho 09/12, F18-02c) Barrido de los nombres temporales de las pruebas tras F18-02b: las 112 rutas a `std::env::temp_dir()` de 70 archivos de pruebas de los tres crates pasan por un solo ayudante, `redes-core/src/scratch.rs::scratch_dir(name)`, una carpeta nueva y vacía por llamada aunque el nombre se repita (lo incluyen `lib.rs` y la app con `#[cfg(test)]` y los `tests/comun` de `redes-core` y `redes-cli` con `#[path]`); se van 30 ayudantes copiados por archivo y los contadores propios; 5 temporales tenían nombre fijo sin id de proceso y chocaban entre dos `cargo test` a la vez (agentes en paralelo); las pruebas de `export.rs` que releían el DXF o el GeoJSON trabajan en memoria. Guardiana `tests/scratch_names.rs`: ninguna fuente de `crates/*/src` ni `crates/*/tests` fuera de `scratch.rs` nombra la carpeta temporal (no ve rutas fijas fuera de `%TEMP%`). Estrés: 71 binarios × 10 con `--test-threads 16`, 0/710; los de más riesgo × 50, 0/300. Aparte, `biblioteca::tests::concurrent_publishers_keep_each_others_pieces` falló 4 de 70 corridas de la lib bajo carga: `IoLocked`, el cerrojo del manifiesto sigue tomado tras 10 s con 8 publicadores y 16 hilos de prueba; no es un nombre temporal (su carpeta ya es única) y queda como F18-02d. No se reprodujo ninguna carrera nueva dentro de un binario: tras F18-02b no quedaba un mismo nombre en dos pruebas de un binario; el riesgo vivo eran los nombres fijos entre procesos.
- (hecho 09/12, F15-03) La mutación `registro-acceso-siempre-editable` «sobrevivía» en el tramo 4 del CI sobre 7c05059 sin que el código hubiera cambiado: RD-M9 renombró la prueba a `the_embedded_registry_loads_with_its_46_families_and_315_subtypes` (312 → 315 subtipos) y la entrada de `scripts/mutar.ps1` siguió pidiendo la de `312`; el filtro no casaba con ninguna prueba, cargo daba `test result: ok. 0 passed` y el script lo contaba como superviviente. Se reapunta al nombre nuevo (detectada) y el script ahora dice «ninguna prueba casa con el filtro» cuando no corre ninguna, en vez de «sobrevivió».
- (hecho 09/12, F18-02d) `concurrent_publishers_keep_each_others_pieces` fallaba con carga por un defecto del cerrojo, no de la prueba: `FileLock::acquire` contaba los 10 s desde que llegaba el que espera, el que suelta lo retomaba enseguida (los demás duermen 20 ms) y la espera crecía con la cola; con la lib ×3 en paralelo, tomas de hasta 1,2 s (relectura, escritura y `fsync`) y 3 de 3 fallos en la ronda más cargada (esperas de 9,8 a 11,5 s); el mensaje pedía borrar un `.lock` vivo. Ahora cada toma escribe su ficha `<proceso>.<n>` y el que espera reinicia la cuenta cuando cambia o el `.lock` desaparece: `E_IO_BLOQUEADO` solo con la misma toma 10 s. Prueba `a_lock_that_keeps_changing_hands_is_waited_on_past_the_timeout`.
- (hecho 09/12, F20-13c) `redes biblioteca limpiar --compartida [--proyectos …] [--borrar]`: piezas huérfanas del manifiesto, temporales y cerrojo de procesos muertos y, con proyectos, piezas que ninguno dibuja; con otro `redes` vivo solo lo de muertos (`W_COMPARTIDA_EN_USO`); nunca la caché de un proyecto (núcleo `shared_cleanup`, docs/17 §14).
- (hecho 09/12, F20-13d) Qué catálogo da la clave de una pieza compartida, escrito en docs/17 §14, docs/04 y la skill `redes-catalogo`, con dos pruebas en `shared_library`.
- (hecho 09/12, F20-07b paso 4, aprobado por el usuario el 09/12; D90 ratificada por el usuario el 09/12) **Filtro percolador**, familia nueva `saneamiento.filtro_percolador` (la 47.ª; D87 e la ratificó el usuario el 09/12): subtipos las seis clases de carga de la tabla E.4.20 del RAS 2000 (`tasa_baja` … `dos_etapas`; el registro pide al menos 4 por familia), con la planta redonda o rectangular dicha por lo declarado, atributos `profundidad_lecho` (requerido), `altura_falso_fondo` y `numero_brazos` (opcionales, ámbar si faltan) y los de medio y distribución que la app no usa; clave en `Family`, sin entidad IFC (como el reactor: 23 proxies de D77), unidad de planta en el DXF, sumidero de la red de gravedad, en la tabla de piezas, y sin fila de `GEOMETRY`: sin pieza horneada se dibuja con su planta declarada, como las cámaras (RD-M10). Ficha en borrador [`saneamiento.filtro_percolador`](familias/fichas/saneamiento.filtro_percolador.md) leída del RAS 2000 E.4.6.3 (pp. E.68–E.73, derogado) y de la OS.090 3.66 y 5.5.4 (pp. 9, 51–52); la OPS/CEPIS/05.163 no lo trata. Receta `build_plant_trickling_filter` (redonda, los seis subtipos): losa, muro, falso fondo de bloques con ranuras y canal central, el medio con los primeros 0,30 m a mano (única cita, RAS E.4.6.3.3.2, p. E.69), columna y brazos; el espacio de 15 cm bajo los brazos que el RAS da como mínimo se dibuja 0,30 m en ámbar. Piloto rehorneado byte a byte. Cuarto caserío de la cadena demo: FP-001 (`tasa_baja`, Ø 6 m, 2,6 m de muro, lecho de 1,5 m) entre PZ-407 y PZ-408 con CL-407/408 de PVC 200, la salida a 0,05 m del fondo; la cadena pasa de 115 a 120 objetos. Capturas en `out/f20-07b-4/`. 6 mutaciones.
- (hecho 09/12, F18-23, capturas aprobadas por el usuario el 09/12) **`--scene validar` encuadra la pieza entera de un nodo.** La escena apuntaba a la cota del hallazgo o de los tubos del nodo, con una distancia sacada de su planta: el séptico con filtro TF-001, el Imhoff TI-001 y el filtro percolador FP-001 quedaban abajo a la derecha, bajo la tarjeta del inspector y cortados por el borde de la vista sobre el perfil. Ahora, si lo capturado es un nodo (`--objeto` o el primer objeto del hallazgo), `State::frame_piece_in_the_clear` pone las ocho esquinas de su caja (`node_box`: el modelo horneado colocado, si no la pieza paramétrica) y el anillo dentro de `view_room::clear_area` con el encuadre de la vista de revisión (`review_view::frame`), desde el azimut y la elevación de la escena o de la captura; con `--distancia`, el medio de la caja va al medio de lo libre. Un tramo sigue centrado en su anillo. Sin cambios de cotas ni de geometría. Prueba `the_validar_scene_frames_a_unit_s_whole_piece_in_the_clear` (tres unidades, dos lienzos, con y sin ángulos); 3 mutaciones. Capturas a 2560 × 1600 y 1280 × 800 en `out/f18-23/`.
- (hecho 09/12, F20-07e, captura aprobada por el usuario el 09/12) **El visor lee las normales del `.glb`.** Lo redondo horneado con sombreado suave (D92 c, d: muro del filtro percolador FP-001, tanques, pozos) se veía en facetas porque el lector recalculaba una normal por cara y el prototipo de modelo del pase 3D tomaba la de la primera esquina para todo el triángulo. Ahora `biblioteca::visit_glb_triangles` lee `NORMAL` y lo lleva por el nodo con la inversa traspuesta (con el signo del determinante, renormalizado), `TrianguloLeido::corner_normals()` da esas o la de cara si faltan, y las usan `malla_de_glb`, `normalizar_glb`, los tubos horneados y `scene3d`. El nivel simple de detalle y el pintor CPU siguen planos. Sin cambios de geometría ni de cotas; 8 pruebas y 7 mutaciones nuevas; capturas en `out/f20-07e/`.
- (hecho 09/12, F20-07d, aprobado por el usuario el 09/12; D92 ratificada por el usuario el 09/12) **Recetas de las capturas de las plantas.** (1) Lo redondo de las unidades de planta se sombrea suave alrededor de su eje: `plant_units.loft` y `plant_units.cylinder` devuelven una `RoundShell` (se desempaqueta como cualquier sólido y lleva las aristas de sus anillos) y `Unit.part` marca sus caras suaves y esas aristas vivas, sin mover ni reordenar nada (D15); el `.glb` trae normales radiales en las caras y verticales en las tapas. Cambia la clave de las 21 recetas que listan `plant_units.py`: 14 pilotos de planta y 7 de la cadena rehorneados byte a byte. (2) El filtro percolador dibuja los pozos de ventilación que declara el diseño (`numero_pozos_ventilacion`, atributo opcional nuevo de la familia): los dos primeros en los extremos del canal central (OS.090 5.5.4.10, p. 52, releída), los demás en las mitades norte y sur de la periferia; pozo hueco de 0,60 m por dentro y paredes de 0,15 m en ámbar, material `sin_dato`, sin comprobar el área abierta (D4); sin el dato, `—` en el despiece. FP-001 declara dos en la cadena demo. La alimentación a la columna sigue sin dibujarse: la OS.090 5.5.4.4 (p. 52) da sifones e intervalos, ninguna geometría. (3) El rayado de las capturas de F20-07b paso 4 no era la malla: el visor recalcula una normal por cara (F20-07e) y, con rayos X, el pintor de la CPU ordena por triángulo (F18-24); el encuadre de `validar` con la tarjeta es F18-23 (rediseño). Capturas en `out/f20-recetas-09/`. 3 mutaciones.
- (hecho 09/12, F19-06, aprobado por el usuario el 09/12; D94 ratificada por el usuario el 09/12) **Los DXF de Redes son R12 que AutoCAD abre.** El usuario abrió los 6 DXF de `out\revisar\` y solo abrió perfiles-cadena. Un validador R12 en Rust (`redes-cli/tests/r12`, sin AutoCAD ni ezdxf) halló: capas y bloques de más de 31 caracteres o con paréntesis (planta-cadena 15, planta-ciudad 3, cadena-ida-y-vuelta 2), `REDES_INFO` en UTF-8 bajo `ANSI_1252`, 23 cargas de más de 255 bytes y `-0.00` en los ATTDEF. Nueva `export::r12`: un solo paso para todo nombre de capa o bloque (mayúsculas sin tildes, `A–Z 0–9 $ - _`, ≤ 31, acortado determinista sin choques), `\U+XXXX` en todo texto, `REDES_INFO` incluido, y cargas largas en trozos que `importar dxf` junta. perfiles-cadena y perfiles-ciudad no rompían ninguna regla. El usuario los volvió a abrir el 09/12: los 6 abren en AutoCAD (F18-09 aprobado por el usuario el 09/12).
- (hecho 09/12, F19-01d) **`-p cadena.redes` desde la carpeta del proyecto ya exporta.** `redes exportar blender` y `exportar ifc` fallaban con `E_IO_FALLO` «cannot make an empty path absolute»: con un nombre sin carpeta `Path::parent()` da la ruta vacía y `std::path::absolute("")` la rechaza al resolver la biblioteca. Ahora la carpeta de un archivo sale de un solo sitio, `storage::folder_of` (`api::folder_of`: la vacía es `.`), que usan también la biblioteca de `cantidades`, `aplicar_modelo`, `hornear` y la limpieza de terreno y ortofoto, que tenían cada uno su copia. Pruebas `a_bare_project_name_finds_its_library_in_the_current_folder` en `exportar_blender.rs` y `exportar_ifc.rs` (binario real, `current_dir` en la carpeta del proyecto); mutación `carpeta-vacia-del-proyecto`.
- (hecho 09/12, F19-01c, D95 ratificada por el usuario el 09/12) **La escena de Blender abre mirando la red.** El `.blend` guardaba las vistas de fábrica (al origen, 1000 m de recorte) con la red a ~3 000 m de cota: no se veía nada. La escena resta ahora también un origen de cota (metro entero bajo la red) y lo dice en `redes_origen` [E, N, Z], el texto `LEEME`, un vacío «Coordenadas locales: …» y el sobre (`origen`, `W_ESCENA_COTA_LOCAL`); las propiedades `redes_*` guardan las cotas reales; toda vista 3D abre iso sobre la red con 50 mm y recorte 0,1 m–(distancia + 1,5 diagonales). El IFC no cambia. Captura de `cadena.blend` aprobada por el usuario el 09/12.
- (hecho 09/12, F20-13b, aprobado por el usuario el 09/12) Codos y tees en la cadena del demo, sin mover nada de lo que había: un **ramal norte** sale del tanque TQ-002 en PVC 160 S 12,5 (TB-201…205) con el codo de 90° AX-001, la tee AX-002 y el codo de 45° AX-003 y cierra en las válvulas VL-201 y VL-202 con brida libre; el catálogo Plastigama de `demo/catalogos/` se asigna solo a esos tramos y accesorios (F20-00e), así que cada pieza hornea de su fila publicada (el ángulo del codo incluido) y el resto de la red de agua sigue sin catálogo (sus DN 150/200/250 no están en la ficha). Cada pierna mide un múltiplo de los 15 m entre vértices de la conducción: con vértices fraccionarios (100/7 m) el `.redes` releído cambiaba la última cifra de una coordenada y la prueba de `vista_suavizada` lo vio. En la misma ronda, **tres caseríos** al sureste del pueblo, ladera abajo hacia el oeste, cada uno con un pozo, su unidad y el pozo al que llega el efluente: el séptico TS-001, el séptico con filtro TF-001 y el Imhoff TI-001 de F20-07b, sobre el TIN de la demo y con datos de ejemplo con las proporciones de sus pilotos (entrada sobre la salida). `planta_horneada.rs` ya no tiene `NOT_IN_THE_DEMO`: las 13 recetas de planta exigen su unidad en la demo. Cifras que cambiaron: 90 → 115 objetos con receta (`cadena_horneada`), 8 → 11 estructuras comunes (capa de la app), 2 → 3 piezas de válvula (`bake`), 1 → 6 tramos con fila de catálogo y piezas distintas de tubo por DN, familia **y material** (`redes-cli/tests/hornear.rs`). Capturas en `out/f20-13b/`. 5 mutaciones.
- (hecho 07/12, F18-10, D64 ratificada el 07/12) Reimportar conserva el modelo de `biblioteca aplicar`/`hornear` y sus datos `modelo:<id>` en cada objeto que sigue con la misma familia; `biblioteca aplicar --codigo` con el código de un tramo da `E_ARG_INVALID` en vez de `E_STATE_NOT_FOUND`.
- Cada reimportación añade una entrada a `fuentes` aunque la entrega sea idéntica.
- (hecho 07/12, F18-11) La ayuda de `proyecto aprobar` decía que solo bloquean los pendientes; ahora nombra `E_STATE_PENDING` y `E_STATE_OBSERVED`, y una prueba con el binario exige que cada negativa de las órdenes de revisión esté nombrada en su `--help`.
- La escena `--snap` no permite seleccionar un tramo (no se puede capturar el inspector con un objeto elegido).
- (hecho 07/12, F18-08, D67 ratificada el 08/12) Salidas que faltaban: `exportar geojson --solo-aprobados`; `--red agua|saneamiento` en DXF y GeoJSON (el sistema con que el DXF colorea cada objeto; un nodo común va con la red de sus tramos y uno sin tramos solo en la entrega completa); `--terreno` en los dos, con el TIN tal cual (`3DFACE` en la capa `TERRENO`, `MultiPolygon` de triángulos con Z). Las curvas en la vista y en el DXF ya estaban (F21-02). El GeoJSON pasa a un elemento por línea. Falta abrir esos DXF en un CAD real (F18-09).
- (hecho 08/12, F19-04, D68 ratificada por el usuario el 08/12) Planta 2D en DXF para planos: `redes exportar planta --salida planta.dxf [--solo-aprobados] [--red] [--curvas --curvas-maestra]` (`export::plan_view`), todo a Z = 0; capas `<red>_<familia>[_DN<dn>]_<ESTADO>`, bloques `REDES_POZO`/`REDES_VALVULA`/`REDES_HIDRANTE`/`REDES_UNIDAD`/`REDES_NODO` escalados a lo declarado, rótulos con estilo `REDES_PLANTA` solo con lo declarado (longitud de `declared_length`, pendiente del atributo; nunca medidas) y colocados sin solapes graves (`rotulos_apretados` cuenta los que no hallaron sitio), curvas con la cota de las maestras y bordes del levantamiento si el terreno los declara. Abierta en AutoCAD por el usuario el 09/12 (F18-09). Pendiente: `--crs` en la planta, y que el consejo mire `out/f19-04/`.
- (hecho 08/12, F19-05, D73 ratificada por el usuario el 08/12) Perfiles longitudinales en DXF: `redes exportar perfiles --colector <tramo>|--todos [--solo-aprobados] [--red] --salida perfiles.dxf [--escala-h 1000 --escala-v 100] [--separacion] [--paso 5]` (`export::profile_view`), el perfil de `redes perfil` dibujado a Z = 0 con la cota × exageración en Y, uno junto a otro con título y escalas: rasante del TIN, solera y clave (o eje), pozos de la tapa al fondo, retícula de cotas y guitarra con lo declarado (cotas, profundidad de `redes perfil --json`, DN, longitud y pendiente declaradas; `—` si faltan), estilo `REDES_PERFIL`. `--todos` dibuja cada tramo una vez sin acometidas. Abierto en AutoCAD por el usuario el 09/12 (F18-09). Pendiente: las otras superficies (F21-07) en el perfil, ratificar D73 y que el consejo mire `out/f19-05/`.
- (hecho 08/12, F19-01, D75 ratificada por el usuario el 08/12) Escena de Blender del proyecto: `redes exportar blender --salida x.blend [--foco] [--recetas] [--blender]` (`blender_scene` + `tools/blender/build_scene.py`): terreno, piezas horneadas colocadas o respaldo dicho en `redes_respaldo`, materiales por material declarado, colecciones red → familia → estado, cámaras iso/planta/foco, sol, propiedades `redes_*` con su fuente, coordenadas locales con el origen en la escena; el texto `x.escena.json` es determinista. Render de la cadena horneada en `out/f19-01/`, aprobado por el usuario el 09/12 y de la aprobación del usuario. Fuera: contexto urbano, otras superficies y ortofoto.
- (hecho 08/12, F19-02, D77 ratificada por el usuario el 08/12) IFC 4.3 para Bonsai: `redes exportar ifc --salida x.ifc [--ifcopenshell <carpeta>] [--recetas] [--blender]` (`ifc_scene` + `tools/blender/export_ifc.py`, IfcOpenShell en Blender sin ventana) sobre la misma escena de F19-01: georreferencia `IfcProjectedCRS` + `IfcMapConversion`, clase IFC por familia (22 familias como `IfcBuildingElementProxy` que lo dicen), piezas horneadas como tipos con geometría compartida, terreno, materiales declarados, sistemas por red, Psets `Redes_*` con su fuente, `GlobalId` estables; se relee y valida (0 errores en la cadena horneada, `out/f19-02/`). Sin IfcOpenShell: `E_IFCOPENSHELL_NO_ENCONTRADO`. **En esta máquina Bonsai 0.8.5 está habilitado pero sus wheels no se desplegaron** (`import ifcopenshell` falla): reinstalar la extensión desde Blender. Pendiente: abrirlo en Bonsai con ventana (consejo), puertos y conexiones.
- (hecho 08/12, F19-03, D79 ratificada por el usuario el 09/12) IFC preparado para 4D: el atributo común `etapa` (texto, opcional, sin valor por omisión) entra en todas las familias por `atributos_comunes` de `familias.json`, y `redes exportar ifc` hace un `IfcGroup` (`ObjectType` `ETAPA_CONSTRUCTIVA`) por etapa declarada con sus objetos y `GlobalId` estable; sin etapa no hay grupo. La skill de ingesta dice cómo declararla (`references/plan.md` §5). Artefacto en `out/f19-03/` (copia de la cadena con tres etapas en la red de agua). Pendiente: armar el cronograma en Bonsai con ventana (consejo), ratificar D79.
- (hecho 08/12, F19-01b, D76 ratificada por el usuario el 09/12) El render de la escena de Blender se lee como una red: la cámara iso encuadra la red y no el levantamiento, el terreno se recorta alrededor de la red, cada tramo lleva una línea de revisión emisiva por red de 4 px en cada cámara (solo presentación) y hay una cámara `obra · <código>` por unidad de planta, captación o estructura, cada cámara con su fotograma y marcador (`-a` las renderiza todas). Render de la cadena en `out/f19-01b/`, aprobado por el usuario el 09/12 y del usuario.
- (hecho 08/12, RD-M7c) `forma` por componente en el despiece de las demás recetas: 46 componentes de 17 recetas nombran sus formas y su fila cita el documento de las que lo tienen; lo que es todo dato del diseño (losa de fondo y muros de las cámaras rompe presión y de carga, muros del desarenador) deja de citar la receta; una receta con `origenes` que no nombra las formas de un componente medido con `receta` no se carga. Sigue RD-M7e (losas de planta que leen `floor_thickness_m` y solo citan el diseño).
- (hecho 08/12, RD-M7e) 16 componentes de 9 recetas de planta que leen una forma de la receta y solo citaban el diseño la nombran, leídos en su `build_*.py`: las 9 losas de fondo (`floor_thickness_m`; la del sedimentador también `hopper_length_m`), la tolva y las canaletas del sedimentador, los separadores del UASB, el falso fondo y las canaletas del filtro, los vertederos del desarenador y la rampa de la mezcla. Sin cambiar medidas ni claves; el despiece de los pilotos de planta y de la reja de la cadena se rehorneó (mismos `.glb` y claves byte a byte; solo cambia la fuente de esas filas). Las capas de grava con `espesor_grava` opcional y forma de respaldo quedan como estaban.
- (hecho 08/12, RD-T14) `crs.rs` comprobado contra PROJ 9.9.0 sin meterlo en Redes (D25): la CLI `topo crs` de mamut-topo (dist 0.1.0) generó fuera de línea 45 puntos en 13 casos (WGS 84 a UTM 17N/17S/18S y vuelta, cambio de zona en 78° O, SIRGAS 2000 y 1995, PSAD56 / UTM 17S y 18S y geográfico con EPSG:3990), guardados con cómo se generaron en `crates/redes-core/tests/fixtures/crs_proj.oraculo.json`. Krüger y Helmert directos coinciden al milímetro incluso a 5,5° del meridiano; el inverso de EPSG:3990 queda a 3,2 mm porque el de PROJ no deshace su directo (su ida y vuelta deja 1,8 mm; la de Redes, < 0,1 mm), y el caso lleva su tolerancia de 4 mm con el motivo. `topo crs` elige la operación por área y exactitud: EPSG:1201 y las de Perú o Colombia no se pueden aislar con él.
- (hecho 08/12, RD-T15) Referencia `skills/redes-ingesta/references/mamut-topo.md` para la salida de MAMUT Topo, leída de su código: el GeoTIFF de `topo raster` es Float32 con NoData = NaN sin `GDAL_NODATA` ni CRS y no distingue las celdas rellenadas por IDW (solo su informe cuenta `interpolated`), así que el agente las marca `sin_dato` comparando con la rejilla sin relleno o no la importa; el LAS de `classify` no trae CRS ni dice que su clase es automática, y eso se declara en el nombre del archivo y de la superficie, que `fuentes` guarda. Un campo de nota para la fuente de un LAS sería producto nuevo (no se abrió ticket).
- (hecho 09/12, RD-T10b, D83 b y c ratificada por el usuario el 09/12) La época viaja en el DXF propio: `REDES_INFO` lleva `REDES|1|EPOCA|<año>` cuando las entregas del proyecto que declaran época coinciden (`Project::declared_epoch`), e `importar dxf` la lee como la del archivo (con `--epoca` distinta, `E_CRS`); con dos épocas no escribe ninguna. Una nube LAS con WKT 2 `COORDINATEMETADATA[<crs>,EPOCH[<año>]]` da su CRS y su época (`las::split_coordinate_metadata`); el `FRAMEEPOCH` no se lee. Pruebas `the_round_trip_through_the_own_dxf_keeps_the_epoch` (binario real) y `a_wkt2_coordinate_metadata_gives_the_crs_and_its_epoch`; 4 mutaciones.
- (hecho 09/12, RD-I7d, D83 a ratificada por el usuario el 09/12) Regla nueva `angulo_codo` en `validar` (23 reglas): el `angulo` declarado de un codo frente a la desviación en planta de sus dos tramos (`piece_inputs::bend_angles`), aviso con los dos ángulos si se apartan más que `codo_angulo_tolerancia_grados`, que no tiene valor de referencia (sin ella, un `no_evaluable` para todo el proyecto). El dibujo sigue con el declarado. Pruebas `a_45_degree_bend_between_pipes_turning_60_is_a_discrepancy_with_both_angles` y `the_bend_angle_rule_needs_the_users_tolerance_and_two_pipes`; 3 mutaciones (y `codo-angulo-suplementario` reapuntada).
- (hecho 09/12, RD-I4c) El panel **Validación** muestra la abscisa de un hallazgo a lo largo de un tramo en su propia línea («abscisa 10.37 m de TB-01», clave `hallazgo-<i>-abscisa`), bajo el mensaje y sobre «umbral: …»; llevar al punto del perfil queda fuera. Prueba `a_finding_along_a_pipe_shows_its_chainage_apart`; 1 mutación.
- (hecho 09/12, F18-21e, RD-I7f y F20-07c, D91 ratificada por el usuario el 09/12) Las etiquetas se reparten con la caja con que la ventana las dibuja (`Etiqueta::drawn_box`: a la derecha del objeto, a su izquierda junto al borde derecho, 20 px de alto) y ninguna tapa el punto de otro objeto nombrado; antes el núcleo medía una caja centrada y «JD-01» caía sobre «AB-01». El nodo seleccionado se enmarca con cuatro esquinas verdes sobre un filo oscuro, en el pase 3D (que hasta ahora no marcaba la pieza seleccionada: solo su etiqueta) y en el pintor. Bajo «Geometría» el inspector dice «Altura tapa − solera» con fuente «cotas del diseño» y, con pieza de biblioteca, «Pieza horneada» medida en su `.glb` (`api::inspector::node_measures`): el FAFA de la cadena mostraba 2,15 m de cotas como «Altura» junto a una pieza de 2,45 m. 7 pruebas nuevas; mutaciones en `mutar.ps1`; capturas en `out/f18-21e/` aprobadas por el usuario el 09/12. Queda: el núcleo voltea la etiqueta en el borde del lienzo y la ventana en el del área libre de paneles; `label_origin` podría leer las constantes del núcleo cuando `main.rs` se pueda tocar.
- (hecho 09/12, RD-I7e, D83 d ratificada por el usuario el 09/12) `--distancia`, `--azimut` y `--elevacion` mandan sobre la cámara de la escena `corte` y de la vista de revisión de `--seleccion` (`snapshot_scenes::apply_requested_camera`): se pidió 9,5 m y se dibuja a 9,5 m. Lo enterrado (DS-001, CM-003 de la demo de catálogo) se captura con `--sin-terreno` o `--rayos-x`, que ya existían. Prueba `a_capture_keeps_the_distance_and_angles_it_asks_for`; 1 mutación. Capturas en `out/rd-lote-09/` aprobadas por el usuario el 09/12; tickets nuevos RD-I7f (el codo seleccionado no se distingue de sus tubos) y RD-I4d (el panel Validación bajo el pliegue a 1280 × 800).
- (hecho 08/12, RD-I4b, D80 ratificada por el usuario el 09/12) `recubrimiento` lee también cada cruce del tramo con una arista del TIN de referencia (`Terrain::edge_crossings`, por la misma rejilla de `z_at`), así que el menor recubrimiento sale en su abscisa exacta: una quebrada de 0,3 m bajo el tramo, que caía entre dos muestras de 1 m, ahora es hallazgo en la abscisa 10,37 m. La muestra cada 1 m se queda para «falta rasante» y `fuera_terreno`. medido en release sobre una nube de 0,5 m (160 801 puntos, 320 000 triángulos), un tramo de 280 m en diagonal da ≈ 1 120 cruces y los lee en 0,27 ms, frente a 0,05 ms de sus 220 muestras de 1 m.
- (hecho 08/12, RD-M10b) Fuera las medidas fijas que quedaban en los respaldos: el dado de anclaje, el hito, la tapa, la escalera, el cuerpo receptor, el cruce, la captación, el sumidero, el muro de cabeza de la descarga y la cubierta del tanque se dibujan con su medida declarada (atributos `ancho` y `altura` nuevos en `agua.dado_anclaje`); sin la principal, el símbolo «sin dato»; las secundarias que faltan (paso y ancho de la escalera, tramo del cuerpo receptor, fuste del hito, muro de la descarga, losa del tanque, columnas del elevado) son de presentación y el inspector las dice en ámbar; el cruce sin camisa es una línea dicha; la descarga ya no inventa aletas ni zampeado y el tanque ya no lleva cono ni escalera sin `material_escalera`. La tubería llega al centro de una `agua.llave` en línea como a una válvula. Demo de catálogo con las medidas de ejemplo; 11 pruebas nuevas en `piezas_de_respaldo.rs`.
- (hecho 08/12, RD-M9) Las tres familias que faltaban entran como subtipos (D81, ratificada por el usuario el 09/12): `comun.accesorio:junta_desmontaje` y `adaptador_brida_espiga` (longitud cara a cara y diámetro de brida declarados; espesor de brida opcional, 25 mm de forma si falta) y `comun.cruce:alcantarilla_vial` (longitud, diámetro interior, material y azimut del eje; pared de 0,10 m de forma si falta y cabezales solo si se declaran). Recetas `build_dismantling_joint`, `build_flange_adapter` y `build_road_culvert`, respaldo con lo declarado, IFC `IfcPipeFitting` CONNECTOR e `IfcPipeSegment` CULVERT, fichas en borrador sin fuente y filas en la referencia DXF de la skill. El registro pasa a 315 subtipos. Capturas en `out/rd-m9/`, aprobadas por el usuario el 09/12.

Traspaso del 29/11/2026:

- **RD-M1 hecho (08/12).** Las 14 listas del registro que nombran la clase del objeto
  (`tipo_valvula`, `tipo_accesorio`, `tipo_tanque`…) listan exactamente los subtipos de su familia
  (antes `tipo_valvula` no tenía valor para `reguladora_caudal` y `tipo_accesorio` ofrecía
  `valvula_aire`); `importar plan` compara todo atributo de lista con su lista y el de clase con el
  subtipo, y lo que no casa se importa tal cual con aviso. D71 (a) ratificada por el usuario el 08/12.
- **RD-M2 hecho (08/12).** Toda medida del registro tiene unidad y los tamaños de tubo de un
  objeto van en mm como su DN (los `dn_*` no tenían unidad; el `diametro_exterior` de un tubo
  estaba en m junto al interior en mm): 23 unidades, ninguna clave. D71 (b).
- **RD-M3 hecho (08/12).** El registro ya no trae valores por omisión (73 `defecto` que nada leía)
  ni preajustes de subtipo, y el lector rechaza uno. D71 (c).
- **RD-M6 hecho (08/12).** La separación de `validar` dice que se mide entre ejes en planta. D71 (d).
- **RD-M5b hecho (08/12).** `objeto lista` y el GeoJSON dan la longitud principal de D30 con
  `longitud_medida` y la de planta al lado (antes, la de planta sin decirlo); la regla `longitud`
  no usa la 3D si la Z es de dibujo. D71 (e).
- **RD-B1 y RD-I1 hechos (03/12).** La vuelta del DXF propio ya no pierde la red a presión: el nudo
  con solo `cota_eje` vuelve (y el DXF lo inserta a esa cota, rótulo `CE`), los tramos se unen a sus
  extremos por código (`REDES|1|L` campos 9 y 10) y nunca por cercanía, el `sin_dato` del tramo viaja
  en el campo 11 y el tramo con Z de dibujo sale como polilínea 2D (D35, **ratificada por el usuario el 04/12 por
  el usuario**). Cada objeto que no entra da `W_OBJETO_DESCARTADO` (en `importar plan|dxf` y
  `reimportar`). EPANET: 9/9 nodos y 6/6 tramos (antes 1/9 y 0/6); SWMM: `proyecto diff` vacío
  (antes cambiaba `sin_dato.cota_vertices` en C1 y C4). En los DXF de redes por gravedad con todas
  las cotas solo cambia la línea `REDES|1|L` (tres campos más); un DXF de Redes anterior no trae los
  extremos y sus tramos no entran (sin legado): se reexporta. Queda RD-I2.
- **RD-I2 hecho (03/12).** Cada tramo declara la referencia de su Z (`referencia_z`: eje, solera o
  clave, con su fuente; plan sin subir versión, `.redes` a `redes.project/8`) y nunca se convierte.
  El tubo se dibuja desde ella con el DI declarado, el del catálogo o el DN; sin diámetro o sin
  referencia, línea a la cota declarada con el motivo (leyenda «Tuberías como línea», inspector,
  `objeto lista`). Un tramo EPANET entre dos `cota_eje` ya no sale gris: va por ese eje.
  `contrapendiente`, `pendiente`, `salto_pozo`, `recubrimiento` y la holgura de `separacion` dan
  «no evaluable» en un tramo de eje o de clave. DXF (campos 12 y 13, rótulo `Z=eje`), GeoJSON,
  perfil y `proyecto diff` llevan la referencia. La cadena demo ya no inventa soleras en el agua:
  declara el eje (dato de ejemplo); demos regeneradas (terrenos sin cambio de hash). Skill: EPANET
  pregunta qué es `Elev`; Civil 3D a presión → `eje` sin convertir. Precisiones del orquestador en
  D27, ratificadas por el usuario el 09/12; capturas en `out/rd-i2/` aprobadas por el usuario el 09/12.
- **RD-I3, RD-I5 y RD-I7 hechos, con RD-M4 y RD-M8 (03/12).** Las piezas de respaldo de
  `parts.rs` dibujan lo declarado y dicen lo que no lo es (`redes_core::piece_inputs`, inspector
  «dibujo: …»): el pozo y el pozo de bombeo tienen por dentro el DI declarado y la pared sale hacia
  fuera con `espesor_pared` (o una de presentación de 0,12 m, dicha); el pozo de bombeo ya no se
  ensancha a 1,8 m; la planta se dibuja dentro de su `largo` × `ancho` y nunca con el caudal; un
  accesorio o válvula sin DN toma el DN en que coinciden sus tramos («DN 63 de los tramos
  conectados») o es el símbolo «sin dato», nunca un DN 200; el codo sin ángulo toma el de sus dos
  tramos. Subtipo nuevo `saneamiento.camara:tanque_tormenta` (312) para el `STORAGE` sin bomba de
  SWMM, y una prueba de contrato comprueba todo `familia:subtipo` citado en las skills. Decisión D36
  del orquestador, ratificada por el usuario el 04/12; capturas en `out/rd-i3-i5-i7/` aprobadas por el usuario el 09/12.
  Tickets nuevos RD-I7b, RD-I7c y RD-M10.
- **RD-I7b, RD-I7c y RD-M10 hechos (04/12).** El `angulo` de un codo es la desviación del flujo (un
  codo de 45° tiene las ramas a 135°); los accesorios, válvulas y llaves en línea giran hacia sus
  tramos en planta y se centran en su eje: la `cota_eje` declarada, si no el eje dibujado de sus
  tramos, si no su solera más medio DN. Un accesorio EPANET con solo `cota_eje` ya no es un disco
  «sin altura». El símbolo «sin dato» de una pieza por DN mide el doble de su DN o del mayor
  diámetro exterior de sus tramos (0,30 m sin ninguno), no 1,20 m. Fuera los tamaños inventados de
  los respaldos: el tanque ya no sale del volumen ni con topes, la cámara no recorta su altura, la
  descarga no tiene DN 250 mínimo y las arquetas, cajas, areneros y trampas no son siempre de
  0,9 m; todo con su medida declarada o «sin dato», dicho en el inspector. Las demos declaran el
  diámetro de sus tanques y la planta de sus arquetas (dato de ejemplo). Decisión D45 del
  orquestador, ratificada por el usuario el 04/12; capturas en `out/rd-i7b-i7c-m10/` aprobadas por el usuario el 09/12.
  Demos `catalogo-piezas` y `ciudad-san-bartolo` regeneradas (terrenos idénticos). Tickets nuevos
  RD-I7d (discrepancia `angulo` ↔ desviación), RD-M10b (medidas de dibujo que quedan) y RD-I7e
  (escenas de captura que no muestran el respaldo).
- **RD-T1, RD-T2, RD-T3 y RD-T4 hechos (03/12).** Una superficie nueva se compara con todas las
  demás: con otro datum vertical, o sin datum frente a una que lo declara, entra con
  `W_DATUM_SUPERFICIES` (uno por cada otra; Redes no convierte, D29). `nivelacion_igm` («nivelación
  IGM (La Libertad)») en el enumerado, `redes esquema` (`datums_verticales`), `--datum-vertical` de
  LAS y la skill. `E_TOPO_COTA` para \|z\| > 100 000 m en puntos que entran al TIN, nodos de malla y
  nubes LAS; el `sin_dato` de la malla con tolerancia relativa 1e-6. `E_CRS_FUERA_DE_AREA` en
  `importar plan`, `topografia` y `ortofoto` cuando las coordenadas caen fuera del área de uso de
  EPSG de la zona UTM declarada, con una zona vecina de margen (Ecuador entero en 17S). Tres
  fixtures de prueba con coordenadas de juguete en 17S pasaron a coordenadas reales de la zona.
  Decisión D37 del orquestador, ratificada por el usuario el 04/12; sin cambios de UI. Tickets nuevos RD-T4b
  (área de los orígenes MAGNA-SIRGAS y de los geográficos) y RD-T4c (códigos de salida de
  `E_TOPO_*` en el catálogo del esquema; hecho con F15-06, D41).
- **RD-I4, RD-I6, RD-T5, RD-T6, RD-T7 y RD-T10 hechos (03/12).** `recubrimiento` lee el TIN de
  referencia cada 1 m de abscisa entre vértices (antes solo en los vértices: un tramo recto que
  asoma a media longitud cumplía) y el hallazgo trae `abscisa`. Regla nueva `salida_sobre_llegada`
  (20 reglas): solera de salida por encima de la de una llegada al mismo pozo, grave; clave con
  clave si es lo declarado; sin cota o con referencias distintas, `no_evaluable`. LAS: `--paso`
  conserva el punto más cercano al centro de la celda (el más bajo solo con `--paso-mas-bajo`);
  la bandera de solape se cuenta (`topografia.las.solape`) y `--sin-solape` deja fuera esos puntos.
  Ortofoto: el `GDAL_NODATA` de un GeoTIFF queda transparente (`sin_dato`, `px_sin_dato`). Época de
  las coordenadas: `proyecto.epoca`, `epoca` de la topografía o `--epoca`, en `fuentes[].epoca`, y
  `W_EPOCA_DISTINTA` si otra entrega declara otra (entra; Redes no traslada entre épocas). Decisión
  D38 del orquestador, ratificada por el usuario el 04/12. La UI solo cambia en el texto de los hallazgos (la
  abscisa y la regla nueva en el panel Validación): sin captura nueva. Tickets nuevos RD-I4b
  (mínimo exacto en las aristas del TIN), RD-I4c (abscisa en el panel) y RD-T10b (época en el DXF
  propio y en el WKT2 de una nube).
- **Lote RD-T (08/12).** RD-T9: un `towgs84` que declara el usuario dice «exactitud no publicada»
  en `fuentes[].reproyeccion`, y la exactitud total de la reproyección queda sin cifra en vez de
  sumar solo la de los otros pasos. RD-T11: el cambio de datum va a altura elipsoidal 0, dicho en
  docs/04 con su efecto medido por una prueba (a 3000 m en UTM 17S: 0,013 m con EPSG:3990,
  0,21 m con EPSG:1206). RD-T12: una nube LAS cuyo WKT es un `COMPOUNDCRS` de WKT 2 entra con su
  CRS horizontal y su datum vertical (`VERTCRS` con `ID["EPSG",3855]` → egm2008), como ya lo hacía
  un `COMPD_CS` de WKT 1. RD-T8: la ortofoto en GeoTIFF YCbCr con compresión JPEG (la que GDAL
  escribe con `PHOTOMETRIC=YCBCR`) entra pasada a RGB; PNG y TIFF de 16 bits entran llevados a 8
  a escala completa (valor / 257, sin estirar el histograma: una de 12 bits útiles se verá
  oscura); `formato_origen` dice la conversión; otro YCbCr da `E_ORTOFOTO` con la orden de GDAL.
  RD-T13: `fuentes[].triangulacion` ya decía la diagonal fija de una malla sola; la Procedencia
  del inspector (sin selección) la lista ahora bajo su archivo (`api::inspector::provenance_rows`).
- **RD-M7 hecho (03/12), reorientado por el usuario.** Cada fila del despiece y de la lista de
  materiales dice de dónde sale lo que fija la receta: «receta según <documento>» o «fuente: receta»
  (campo `forma` por componente del contrato `despiece`, `breakdown::cite_recipe_shapes` al guardar
  la pieza; el pozo nombra las suyas). Sin normas de ningún país dentro: la del usuario será
  `redes.norma/1` (propuesta en `docs/24-norma-del-usuario.md`, ticket RD-M7b; RD-M7c para las
  demás recetas, RD-M7d para las citas largas del inspector). Decisión D40 del orquestador, pendiente de
  ratificar; capturas en `out/rd-m7/` aprobadas por el usuario el 09/12.
- **RD-I8, RD-M5 y F15-11b hechos (03/12).** Cada hallazgo de `validar` lleva `fuente_umbral`
  («referencia de Redes, no norma», el archivo `--reglas` por clave, también tras `--guardar`, «sin
  umbral ajustable» o el catálogo) y el panel Validación lo dice bajo cada hallazgo. Las longitudes
  de `cantidades`, el CSV y el inspector son 3D de cuadrícula (CRS del proyecto) cuando las cotas
  son dato, con la de planta al lado; sin cotas, o con vértices interpolados, solo en planta y
  dicho por qué (`Link::length_3d_from_data`; el despiece cuenta los tubos con la misma longitud).
  Fuera `DENSIDADES`, `densidad()` y los 2,4 t/m³: el peso solo sale de `datos.densidad` con fuente
  y lo dice; `biblioteca aplicar` ya no escribe peso ni 0 por una medida que el `.glb` no trae.
  Decisión D39 del orquestador, ratificada por el usuario el 04/12; capturas en `out/rd-i8-m5-f15-11b/`
  aprobadas por el usuario el 09/12. Tickets nuevos RD-M5b, RD-M5c, RD-I8b y F15-11c.
- **Revisión adversarial de dominio y decisiones del usuario (03/12).** Dos revisiones. **Sanitaria**:
  bien encaminada en el modelo de datos y en la disciplina del alcance; desencaminada en la mitad de
  agua potable hasta cerrar RD-B1 (la ida y vuelta DXF pierde los nodos con solo `cota_eje`, reengancha
  tramos por proximidad y devuelve `ok:true`), RD-I1 (`REDES_INFO` pierde el `sin_dato` del tramo) y
  RD-I2 (referencia de Z de los tramos a presión; la demo de la cadena inventa soleras); además
  RD-I3…I8 y RD-M1…M9. **Topográfica**: RD-T1…T13 (datum vertical entre superficies, `nivelacion_igm`,
  cotas imposibles, CRS fuera de su área, aligerado LAS, NODATA y formatos de la ortofoto, TOWGS84,
  época, WKT2). Tickets en docs/18 §Revisión adversarial de dominio. **Decisiones del usuario**: D21 y
  D26 ratificadas (F15-11b, a hacer); D27 referencia de Z de los tramos a presión; D28 fuente del umbral
  en cada aviso de `validar`; D29 `nivelacion_igm` sin conversión entre datums; D30 longitud 3D «de
  cuadrícula» con la de planta al lado; D31 recetas con estándar EPMAPS/MIDUVI o «fuente: receta»
  visible; D32 las capturas pendientes las aprueba el consejo, a ratificar; D33 F15-13/14 empiezan por
  una propuesta de diseño escrita; D34 el usuario final no configura nada: lo declara la skill o el
  archivo y la app solo pide lo que falta. **Consejo de capturas (03/12, D32)**: los nueve juegos
  pendientes (F21-04, 12, 03, 07, 05, 08, 06c, 06d y datos reales) aprobados con tickets, pendientes de
  ratificar por el usuario; tickets F21-13, F21-14, F21-04c, F21-12e/f, F21-03j/k/l, F21-07h/i,
  F21-05e/f, F21-06k/l/m; F21-05d sube a P1 y F21-03h se generaliza.

- **Sin pánicos en producción (F15-10, 03/12).** `#![cfg_attr(not(test), deny(clippy::unwrap_used,
  clippy::expect_used, clippy::panic))]` en core, CLI y app; fuera los 50 sitios (core 40, CLI 4, app
  6; los 45 `unwrap`/`expect` y 13 `panic!` de los `demo*` quedan hasta F15-07). Una pasada de
  entradas malformadas (plan, DXF propio, topografía, `.redes`, catálogo, `.glb`, LAS, GeoTIFF, world
  file, CRS) halló dos fallos del `.glb`: transformación de nodo corta (pánico) y `count` de 2³²
  (abortaba al reservar 96 GiB); los dos con prueba y mutación. **F15-10b hecha (06/12)**: ningún
  `unreachable!` fuera de pruebas y clippy lo niega (`clippy::unreachable`) en core, CLI y app.
  `pipe_entry`/`fitting_entry` devuelven `Entry<Pipe>`/`Entry<Fitting>` (el enum `Row` sale); el
  respaldo de catálogo que no es dato del objeto (`origenes`, `especificacion`…), que la receta JSON
  admitía y entraba en pánico, se informa como dato que falta (`FALLBACK_NOT_A_DATUM`, 2 mutaciones);
  la CLI despacha `importar reimportar`/`ortofoto` dentro de `importar`, `biblioteca hornear` sin
  proyecto da `E_ARG_MISSING` y el brazo muerto del despacho, `E_INTERNO` (código nuevo de la tabla).

- **Demos tras una feature y núcleo sin entorno (F15-07, F15-08, 04/12; D42 y D43 pendientes de
  ratificar).** Los `demo*` solo compilan con la feature `demos` de `redes-core` (la activan la CLI, la
  app y las pruebas del núcleo; el CI comprueba el núcleo sin ella) y devuelven `RedesError`: ya no hay
  excepción de clippy. Al quitar los `.ok()` que tragaban errores salió que la llave `columna` de La
  Esperanza y los hidrantes de la ciudad nunca entraban (subtipo inexistente): código muerto borrado;
  los `.redes` y `.redes-terreno` de `demo/` regenerados salen idénticos (salvo la fecha del journal).
  El núcleo no lee el entorno: la CLI y la app inyectan la identidad del journal
  (`Project::set_journal_user`, `model::journal_identity`, D2 intacto) y la CLI lee `REDES_BIBLIOTECA`.
  Entradas sin ruta para plan, DXF propio, catálogo y LAS, con pruebas sin disco; lo que aún abre
  rutas está en F15-08b. Los 9 patrones de mutación desfasados (`respaldo-distinto`, `ancla-inventada`,
  `conduccion-recta-sobre-el-relieve`, `calidad-sobre-sin-avisos`, `ortofoto-sobre-sin-avisos`,
  `las-clase-byte-equivocado`, `las-clase-con-banderas`, `las-paso-el-mas-alto`,
  `las-aligerado-sin-fuente`) y los dos que movió este cambio (`plan-a-medias`, `cadena-sin-datos`)
  vuelven a casar y se detectan.

- **Guardar fuera del hilo de UI (F15-09, 04/12; D44 ratificada por el usuario el 04/12).** `redes-app/src/saving.rs`:
  Guardar toma la instantánea `Arc<Project>` y `project_io::save` (atómico, sin NaN) la escribe en un
  hilo trabajador; un guardado a la vez y el último pedido en cola; `dirty` se limpia solo si no se
  editó durante el guardado; botón «Guardando…» y «guardando…» en la barra; cerrar o salir espera.
  Banco de 20k tramos y 1 M puntos: 300 ms congelando la ventana → 2 ms (docs/21 §4.29). Escena
  `guardando` y captura en `out/f15-09/` (aprobado por el usuario el 09/12). Queda F15-09b (un fallo al cerrar se
  cierra con la ventana).

- **Documentos al día (F15-11, 03/12).** docs/01 §4.2 con las 18 familias de partida y subtipos
  reales (46 familias, 312 subtipos), docs/02 §11 con las 42 órdenes y 75 códigos de `redes esquema`
  (faltaban `importar ortofoto`, `superficie listar|referencia|quitar` y opciones nuevas), README
  (311 subtipos, GeoJSON solo se exporta, convención de commits, modelos ya integrados), CLAUDE.md
  (módulos de la CLI y referencias de la skill), F6 cerrada en docs/18. `redes-core/Cargo.toml` y
  docs/03 ya estaban bien. **Consejo sobre el peso por densidad (3 de 3): no cabe en D4** (D26,
  ratificada por el usuario el 03/12); el código se cambia en F15-11b.

- **Inventario de features al día (02/12).** `docs/02-features.md` rehecho contra `redes esquema` (38
  órdenes, 53 códigos) y la app: mapa por área (entrada, revisión en 3D, inspector, validar,
  cantidades y despiece, biblioteca y recetas, terreno, coordenadas, salida, CLI, skills) con estado,
  límites, tickets y D#. Fuera lo que ya no era cierto (pintor por omisión, «no reproyecta», 22
  recetas, `redes.project/3`, 16 escenas); `CLAUDE.md` sin `REDES_INFO` como variable.
- **F21-01 hecho (02/12, sombreado del terreno; pendiente de aprobar capturas por el usuario).**
  *Hillshade* por píxel (luz 315°/45° por omisión, configurable) con luz ambiente y rampa
  hipsométrica (color único, hipsométrica, verde-ocre, grises; cotas del terreno o del usuario;
  opacidad; leyenda en la vista), igual en la vista GPU y en el pintor (`redes_core::terrain_look`).
  Sección **Terreno** del panel izquierdo; se guarda en el `.redes` (`vista_terreno`, opcional, sin
  subir `redes.project/6`); `--sombreado`, `--luz`, `--rampa`, `--rampa-cotas`, `--rampa-opacidad`
  para capturas. El bandeado de `out\f21-06`/`out\f21-11`: las franjas fuertes eran los 101
  colectores del peine del banco dibujados como líneas lejanas; el bandeado fino real venía de las
  normales en 3 × snorm8 multiplicadas por la exageración → normal octaédrica 2 × snorm16, luz por
  píxel y *dither*. Sin coste medible en el frame (docs/21 §4.18). Capturas y tickets propuestos
  (tono GPU ≠ pintor, líneas lejanas de una red densa, escena `quebrada`) en `out\f21-01\LEEME.md`.
- **F21-09 hecho (02/12, terreno alrededor de las obras; pendiente de aprobar capturas por el usuario).**
  Panel **Terreno → Obras visibles: no / selección / todas** y **Margen** (1 m por omisión): el
  terreno no se dibuja sobre la huella de cada obra ni a lo largo de cada tubo (zanja del ancho del
  diámetro exterior). Solo presentación: `z_at`, perfil y `validar` intactos; sin excavación ni
  fondo inventado (D21, del orquestador). `redes_core::works_window` (huellas y máscara en planta);
  la GPU descarta por píxel con un *pipeline* propio, el pintor quita triángulos. `--obras-visibles`,
  `--margen-obras` y escena `obra --objeto <código>`. Coste en docs/21 §4.19; capturas y tickets
  propuestos (F21-09b translúcido, F21-09c bordes en escalera, F21-09d zanjas en el pintor) en
  `out\f21-09\LEEME.md`.
- **F21-09b, c y d hechos (02/12; capturas rehechas en `out\f21-09`, pendientes de aprobar).** El
  suelo sobre las obras sale **translúcido** (30 %) por omisión, dibujado después de las obras sin
  escribir profundidad; el hueco queda como opción (**Translúcido / Hueco**, `--obras-estilo`). La
  máscara es un campo de distancia con signo leído con filtro bilineal: los bordes siguen el
  contorno sin escalones. El pintor recorta cada triángulo contra las huellas en vez de quitarlo
  entero (decisiones del orquestador en D21).
- **F21-02 hecho (02/12, curvas de nivel; pendiente de aprobar capturas por el usuario).**
  **Terreno → Curvas de nivel**: intervalo, maestra cada N y rótulos de cota; trazadas sobre el TIN
  completo por tesela (quiebres, contorno y huecos), simplificadas de lejos, solo maestras al
  alejarse, caché en memoria, trazado en un hilo y búferes por tesela en la GPU con LRU; el pintor
  las dibuja igual; `redes exportar dxf --curvas`. Se guardan en `vista_terreno.curvas`. Cifras en
  docs/21 §4.20; capturas y tickets propuestos en `out\f21-02\LEEME.md`.
- **F21-04 hecho (02/12, calidad y densidad del levantamiento; pendiente de aprobar capturas por
  el usuario).** `importar topografia` y `reimportar` (si el plan trae `terreno`) devuelven un
  bloque `calidad` con avisos `W_TOPO_*` (duplicados, casi coincidentes, triángulos largos,
  espigas, quiebres fuera de la superficie, celdas sin puntos) con coordenadas y números de punto,
  sin fallar; umbrales `--lado-max`, `--espiga`, `--tolerancia-planta`, `--celda-densidad`. Capa
  **Terreno → Densidad del levantamiento** que marca, sin rellenar, los triángulos más largos que el
  umbral (GPU y pintor, leyenda, densidad en el inspector). El aligerado del pintor guarda cimas y
  hoyos. 0,9 s de 15,3 s al importar 5 M; la capa +0,9 ms en la AMD (docs/21 §4.21). Decisiones
  del orquestador en D21; skill `references/topografia.md` §8.1; capturas y tickets propuestos
  (F21-04b/c/d) en `out\f21-04\LEEME.md`.
- **F21-01b hecho (02/12, color de la vista GPU).** La vista GPU salía más oscura y saturada que el
  pintor y la leyenda: el pase 3D escribía colores lineales en la vista no sRGB donde Rune escribe
  colores ya codificados (su mezcla en sRGB por omisión). Ahora el shader codifica a sRGB cuando el
  destino no es `*Srgb` y el borrado sale de la constante del pintor (`gpu3d::CANVAS_BACKGROUND`);
  prueba con WARP en los dos formatos (docs/16 §F21-01). D21: `vista_terreno` entró sin subir el
  esquema por ser aditivo y opcional (del orquestador, ratificado por el usuario el 03/12 con D21).
- **F21-10 hecho (01/12, sistemas de coordenadas y reproyección; aprobado por el usuario el 09/12, D25).**
  `redes_core::crs` (Rust propio, sin PROJ): tabla EPSG de la región, cadenas PROJ y WKT 1,
  transversa de Mercator de Krüger, Helmert y las nulas SIRGAS/MAGNA de EPSG. `importar
  plan|topografia|dxf` y `reimportar` aceptan `--crs` y `--transformacion`, reproyectan una vez al
  CRS del proyecto y anotan `crs` y `reproyeccion` en `fuentes`; PSAD56 exige transformación
  (EPSG:3990 del IGM Ecuador u otra) y sin ella da `E_CRS`. `exportar dxf|geojson --crs`; el DXF
  lleva su CRS en `REDES_INFO`. El inspector muestra latitud y longitud. `Terrain.epsg` sale:
  `redes.project/6`, demos regeneradas. Skill: `references/crs.md`. Capturas en `out/f21-10/`.
  **Decisiones del usuario (02/12, D25):** TMQ solo como PROJ/WKT completa que da el usuario hasta
  verificarla con EMAAP-Q o IGM (ticket F21-10b); SIRGAS-ECU: la skill pregunta antes de usar
  31977; `proyecto nuevo` sin `--crs` da `E_CRS` (sin EPSG:32717 por omisión ni `Default` de
  `Project`; mutación `proyecto-nuevo-supone-crs`). **Falta:** F21-10b y puntos de control
  publicados por IGM/IGAC (las pruebas de datum comparan con PROJ 9.8.1 y los ejemplos de EPSG
  GN 7-2 y del Ordnance Survey).
- **F21-11 hecho (01/12, la GPU que tenga el usuario; aprobado por el usuario el 09/12).** La vista GPU es la
  de siempre (sin `--gpu3d`); `--cpu` o `REDES_GPU3D=0` fuerzan el pintor, que también dibuja
  corte, explosión y rayos X y toma el relevo si a los 20 s no hay adaptador. La app pide a Rune la
  tarjeta de alto rendimiento (`WGPU_POWER_PREF=high` si el usuario no eligió); Rune solo abre DX12
  en Windows, así que Vulkan/GL quedan en F21-11b (cambio en Rune). Panel **Rendimiento**: adaptador
  (nombre, clase, backend, búfer y textura) y detalle del terreno automático/bajo/medio/alto
  (`REDES_DETALLE`). El detalle empieza por la clase (sin tarjeta 200 000 triángulos, integrada
  1 M, dedicada 2 M, menos con búferes pequeños) y sigue los fps con histéresis (`detail.rs`). Sin
  tarjeta (WARP) aviso no bloqueante al abrir. Cifras en docs/21 §4.17, capturas en
  `out/f21-11/`. **Falta:** F21-11b (Vulkan/GL, upstream en Rune); F21-06d (LAS y rejillas
  grandes) ya hecho, abajo; F21-11c pasó a F21-12.
- **F21-12 hecho (03/12, pendiente de aprobar capturas por el usuario).** Una sola regla de nivel
  de detalle para toda la vista GPU (`redes_core::scene_lod`): piezas, modelos `.glb` (caja propia
  girada, nivel simple derivado en Rust por agrupación de vértices, sin tocar el `.glb`), celdas de
  tubos con una malla gruesa de prismas de 3 caras y teselas del terreno. El escalón de F21-11 fija
  el presupuesto y los umbrales; por encima del presupuesto manda lo cercano al pivote (peso 4),
  que también ordena el refinado y la subida de teselas; histéresis del 20 %; nada baja de su caja.
  Línea «Piezas: …» en Rendimiento. Solo presentación (`tests/detalle_presentacion.rs`). Banco a
  5 M con la red, a batería: AMD y WARP igual o mejor, NVIDIA −7 % de media dentro del ruido
  (docs/21 §4.22). Capturas en `out/f21-12/`. Decisiones del orquestador en D21. **Falta:**
  F21-12b (niveles horneados en Blender), F21-12c (el pintor con la misma regla), F21-12d (fundido
  y radio por celda) y medir la NVIDIA enchufado.
- **F21-05 hecho (03/12, pendiente de aprobar capturas por el usuario).** Vista suavizada, solo de
  presentación: **Terreno → Vista suavizada** (apagada por omisión, `vista_terreno.suavizado`,
  `--suavizado`), rotulada en la leyenda, el panel y Rendimiento. Triángulos PN solo en altura
  (`redes_core::terrain_smoothing`): interpola los puntos levantados, parte las aristas > 10 m en
  tramos de ~5 m, quiebres rectos y vivos, borde de tesela sin partir, desvío ≤ mín(5 % del lado;
  2 m). Solo hojas cercanas, en el hilo de las teselas, con clave propia en la caché y dentro del
  presupuesto del escalón en el orden del pivote. Nada la lee (`tests/vista_suavizada.rs`: cotas,
  perfil, validar, cantidades, DXF, GeoJSON, GLB, curvas y Densidad iguales byte a byte). Solo en
  la vista GPU: el pintor lo dice. Banco en docs/21 §4.25; capturas en `out/f21-05/`; decisiones
  del orquestador en D21. Banco: a 5 M (denso) igual con y sin; en el MDT de 30 m de la cadena la hoja pasa de 16 000 a 983 000 triángulos (AMD 0,28 → 0,85 ms). **Falta:** F21-05b (pintor), F21-05c (barra de estado) y F21-05d (la hoja que no cabe en WARP se sube igual).
- **F21-06d hecho (03/12, captura por aprobar por el usuario).** Nubes LAS y mallas grandes:
  `importar topografia --archivo x.las` lee LAS 1.2–1.4 del estándar ASPRS (formatos de punto 0–10,
  `redes_core::las`, sin crates nuevos); entran las clases de `--clases` (2 por omisión) y nunca
  los retenidos, numeradas por registro; CRS del WKT o de las claves GeoTIFF o `--crs` (distintos →
  `E_CRS`), datum vertical de la nube o `--datum-vertical`; `--paso` aligera solo si se pide
  (el punto más bajo por celda, en `fuentes[].aligerado`); sobre `topografia.las` con puntos por
  clase, conservados, retenidos, límites y origen del CRS; `E_LAS_FORMATO`, `E_LAS_LAZ` (LAZ se
  descomprime fuera con la skill) y `E_LAS_SIN_CLASES`. Una malla sola se triangula celda a celda
  (`redes_core::grid_tin`, diagonal NO–SE, sin triángulos sobre nodos sin dato) hasta 16 M nodos;
  la cadena de la demo se regeneró. Banco: nube de 5 M de suelo importa en 13,5 s y 1,45 GB y abre
  en 2,4–2,7 s a 115 (AMD) y 351 fps (NVIDIA) en 1,0 GB; malla de 4 M en 6,5 s y 0,57 GB, abre en
  1,0–1,2 s a 143 y 388 fps; WARP ≈ 10 fps. Cifras en docs/21 §4.27; capturas en `out/f21-06d/`;
  decisiones del orquestador en D21. **Falta:** F21-06g (LAZ nativo), F21-06h (huecos bajo techos
  y agua propuestos por la skill) y F21-06i (dos nubes con `--agregar`).
- **F21-06c hecho (03/12, captura por aprobar por el usuario).** Importar 20 M puntos en 6 GB:
  levantamiento por columnas (`redes_core::survey_points`: E/N/Z en `f64`, descripción en tabla,
  números en un solo texto, cadenas como índices, índices de direccionamiento abierto) y
  triangulación por bloques desde 8 M puntos (`redes_core::tin_blocks`: el mismo CDT triángulo a
  triángulo en posición general, probado a 6 000 y a 5 M; por debajo de 8 M nada cambia). Formatos
  `redes.topografia/1` y `redes.terreno/1` sin cambios. Banco de 20 M: importar 9,3 → 4,0 GB
  (86 → 61 s), CLI 4,1 GB; abrir y dibujar en la vista GPU 4,2 → 2,9 GB en AMD, NVIDIA y WARP.
  Cifras en docs/21 §4.26; captura en `out/f21-06c/`; decisiones del orquestador en D21.
  **Falta:** F21-06f (pirámide sin pico). F21-06e hecho en el código el 09/12 (el volteo de
  terrazas guarda solo las aristas de los triángulos planos, mismo TIN; docs/16 §F21-06e), sin
  medir a 20 M con un levantamiento de curvas.
- **F21-08 hecho (03/12, pendiente de aprobar capturas por el usuario).** Curvas de nivel como
  entrada: las traduce el agente con `skills/redes-ingesta/references/curvas.md` (un punto
  `quiebre` por vértice a la cota de la curva, densificado a ≤ 5 m, una línea de quiebre por curva,
  rótulos comprobados; pregunta intervalo, curvas sin cota, cruces y cotas puntuales); la app no lee
  curvas (D5). Triángulos planos en `calidad.terrazas` con `W_TOPO_TERRAZAS`; a petición,
  `importar topografia --sin-terrazas` los voltea hacia la curva vecina sin tocar puntos ni
  quiebres (`redes_core::terrain_terraces`), en el sobre (`sin_terrazas`) y en
  `fuentes[].triangulacion`. Fixture de Civil 3D inventada en
  `crates/redes-cli/tests/fixtures/curvas_civil3d/`: 246 planos → 9. Capturas en `out/f21-08/`;
  decisiones del orquestador en D21. F21-08c hecho el 09/12: `importar plan` y `reimportar`
  aceptan `--sin-terrazas` para el `terreno` del plan (docs/16 §F21-08c; D89, ratificada por el usuario el 09/12). **Falta:** F21-08b
  (terrazas en la vista).
- **F21-07 hecho (03/12, pendiente de aprobar capturas por el usuario).** Varias superficies:
  cada una con nombre, su archivo de terreno y su pirámide (`redes_core::surfaces`,
  `redes.project/7`, demos regeneradas); la de referencia es la única que leen las cotas,
  `validar`, la rasante del perfil, el sombreado, las curvas, la densidad y la ortofoto.
  `importar topografia --superficie <nombre> [--agregar]` y `redes superficie
  listar|referencia|quitar` (códigos `E_SUPERFICIE_*`, `W_SUPERFICIE_SIN_REFERENCIA`). Perfil con
  una línea por superficie y leyenda. App: Terreno → Superficies (visible/oculta, referencia),
  otras superficies translúcidas en su color con teselas propias en la GPU
  (`redes-app/src/surface_gpu.rs`, `surfaces_panel.rs`) y en el pintor; las visibles comparten el
  presupuesto de una. Salidas sin cambios. Demo con superficie proyectada sintética
  (`--superficie-proyectada-sintetica`), escena `perfil-colector` para capturas. Banco 5 M + 5 M
  (docs/21 §4.24): AMD 219 fps, NVIDIA 464, WARP 10 con dos visibles; RAM 2,3 GB. Capturas en
  `out/f21-07/`; decisiones del orquestador en D21. **Falta:** F21-07b (guardar la visibilidad),
  F21-07c (sombreado y curvas en otra superficie), F21-07d (cuadritos donde coinciden), F21-07e
  (fila del panel), F21-07f (dientes en el pintor) y F21-07g (RAM: TIN completo solo de la
  referencia).
- **F21-03 hecho (03/12, pendiente de aprobar capturas por el usuario).** Ortofoto sobre el
  terreno: `redes importar ortofoto <img> [--world] --crs` (PNG/JPG con world file o GeoTIFF; sin
  CRS, `E_CRS`), colocada al norte en el CRS del proyecto (remuestreo único si hace falta, con el
  error de la rejilla en el sobre), pirámide de teselas `redes.ortofoto/1` junto al `.redes`
  (`ortho_file`, escrita atómica; la app no carga nunca la imagen entera), selección con las
  reglas de F21-12 (`ortho_lod`) y texturas virtuales en la GPU (`redes-app/src/ortho_gpu.rs`:
  atlas de ranuras + índice, lo grueso hasta que llega lo fino); el pintor da un color por
  triángulo. Panel Terreno → «Ortofoto» (opacidad, «Sola» / «Con sombreado»), guardado en
  `vista_terreno.ortofoto`, leyenda con fuente, m/px y CRS. Cotas, perfil, validar, cantidades y
  salidas no cambian; no va al DXF. Datos de prueba sintéticos (`demo_orthophoto`, `redes proyecto
  cadena --ortofoto-sintetica`), dichos así en la leyenda. Banco a 5 M con una foto de 16 384 px
  (docs/21 §4.23): sin foto igual que antes; con foto 251 fps AMD, 440 NVIDIA, 7,7 WARP. Capturas
  en `out/f21-03/`; decisiones del orquestador en D21. **Falta:** F21-03b (mosaico e imágenes de
  más de 600 M píxeles por partes; la importación pasa hoy de 2 GB de RAM a 181 M píxeles),
  F21-03c (textura por píxel en el pintor), F21-03d (fundido entre niveles), F21-03e (foto
  sintética sin escalones) y F21-03f (sombreado sobre la foto, con una foto real).
- **Primera prueba con datos reales (03/12, docs/21 §4.28).** MDT oficial de 3 m y ortofoto de
  0,30 m/px en hojas de ≈ 2,3 km (UTM 17S, SIRGAS 2000 y WGS 84 mezclados entre hojas): una hoja
  de páramo y un bloque de 2 × 2. El MDT entra como `malla` escrita con Python por el camino de la
  skill (sin scripts en el repo); la foto de una hoja entra directa; el bloque, como mosaico hecho
  fuera. Funciona y se alinea; importar la hoja: terreno 0,6 s, foto 1,6 s en caché (8,3 s en
  frío) con 625 MB de pico; el bloque, 2,45 GB de pico (F21-03b). Abrir y dibujar: > 1 000 fps en
  las tarjetas, ~20 en WARP. Sin errores de código que arreglar; la skill aprendió *PixelIsPoint*,
  CRS por hoja, cuarta banda que no es alfa y hojas en mosaico (`references/topografia.md` §3.4,
  `references/ortofoto.md` §1). Tickets nuevos: F21-03g, F21-03h, F21-03i y F21-06j. Capturas en
  `out/real-ecuador/` (pendientes de revisar por el usuario). El CRS 31977 del MDT sale del propio
  archivo (SIRGAS 2000 + UTM 17S); el datum vertical quedó `no_declarado`: confirmarlo con el
  usuario.
- **F21-03k hecho (09/12, capturas aprobadas por el usuario el 09/12).** La ortofoto real «borrosa» a 400 m
  ya tenía el nivel de 0,30 m/px residente en todo el primer plano (y el mip 0): lo blando es la
  foto entregada estirada por la ladera y la exageración. Se arreglan tres defectos que sí había:
  la selección contaba puntos y no píxeles del dispositivo (un nivel corta a escala 2,
  `PhotoView::new(…, device_px_per_point)`), cada tesela tomaba todo el rango de cotas del terreno y
  gastaba las ranuras en suelo fuera de la vista (`TileHeights`), y de cerca el bilineal
  emborronaba el píxel entregado (`crisp_texel`). Sin remuestrear la foto ni tocar su archivo.
  Cifras en docs/21 §4.35; capturas en `out/f21-03k/`. Ticket nuevo F21-03m (las 91 ranuras se
  llenan en esa vista).
- **F21-03m hecho (09/12, D93 ratificada por el usuario el 09/12, capturas aprobadas por el usuario el 09/12).** Medido
  con la hoja real y la cadena: sin tope la selección pide 235 y 252 teselas, y con las 91 ranuras
  de antes las laderas del fondo quedaban a 2,4 m/px (4,8 en la cadena). La foto toma ahora tantos
  bytes como la caché del terreno dentro de las capas del dispositivo (`photo_slots`): 256 ranuras,
  89 MB, el tope de capas de Rune; caben las dos selecciones enteras y lo más grueso a la vista
  queda a 0,60 m/px (1,2 en la cadena). El cuadro no cambia en NVIDIA, AMD integrada ni WARP.
  Cifras en docs/21 §4.37; capturas en `out/f21-03m/`.
- **Lote F21 del 09/12 (núcleo y CLI).** F21-03g: la foto en WGS 84 sobre un proyecto SIRGAS 2000
  (UTM 17S) entra sin remuestrear (la hoja real: 3,2·10⁻⁵ px, mismas teselas que en 32717, pico 404 MB,
  docs/21 §4.33). F21-03i: el `.redes` guarda de cada entrega solo el nombre de su archivo, en
  `fuentes`, `catalogos` y el journal (D86, **ratificada por el usuario el 09/12**). F21-03j: nota
  de que la foto sintética no prueba la alineación. F21-07i y F21-05f, explicados sin código: la
  conducción de la cadena va bajo la rasante entre 550 y 850 m (solo el extremo AF-001 queda 0,10 m
  sobre el terreno del nodo, que `validar` no marca por D27 (c): decisión del usuario), y los
  colectores que bordean el hueco de la casa salen en `fuera_terreno`.
- **F21-06 parte B hecha (01/12, teselas en `--gpu3d`; aprobado por el usuario el 09/12).** El pase 3D ya no
  arma el TIN entero: dibuja las teselas que elige la cámara, cada una en búferes propios dentro
  del `max_buffer_size`, con caché LRU de GPU (128 MB con el tope de Rune), subidas repartidas
  desde un hilo (6 por frame o 12 MB) y la antecesora como respaldo; normales por vértice partidas
  en los quiebres (`redes_core::terrain_tiles`, `redes-app/src/terrain_gpu.rs`, docs/16). Con 5 M
  y la red: 333 fps en la AMD integrada, 594 en la NVIDIA, 9 en WARP; RAM 1,45 GB (antes > 6 GB);
  primer frame 3D a los 4,1 s del arranque (abrir 2,75 s). Cifras en docs/21 §4.16. Escena nueva
  `--scene terreno-cerca` para mirar el corte de teselas de cerca. Decisiones del orquestador en
  D21 (bordes a resolución completa, `.redes-teselas` aparte, tope de 50 M, ticket F21-06c).
  **Falta:** LAZ nativo (F21-06g; LAS y mallas grandes, F21-06d, y F21-06c ya hechos, arriba); F21-11 ya
  hecho (arriba). Las capturas de `out\f21-06` muestran un bandeado suave en
  laderas lisas vistas de lejos (normales en 8 bits o la densidad desigual del banco): a revisar
  en F21-01.
- **F21-06 parte A hecha (01/12, datos del terreno grande; aprobado por el usuario el 09/12).** El terreno
  sale del `.redes` a `<nombre>.<hash>.redes-terreno` (`redes.terreno/1`, binario con hash BLAKE3;
  `redes.project/5`, demos regenerados) y la pirámide de teselas a `.redes-teselas` (caché). Topes:
  50 M puntos de TIN y < 2 triángulos por punto (antes 4 M triángulos); `E_TOPO_GRANDE` al
  importar. Topografía en streaming. `z_at` con rejilla que crece con el TIN (36 → 0,6 µs a 1 M,
  806 → 0,8 µs a 20 M, mismas cotas bit a bit). Pirámide (`redes_core::terrain_lod`): hojas de
  ~32k triángulos, árbol cuaternario simplificado que conserva quiebres, cimas y borde, caja y
  error por tesela, `select_tiles(vista, presupuesto)`; se construye al importar o en segundo
  plano en la app; el pintor dibuja su corte (30k triángulos). 5 M ya se importa, guarda y abre
  (2,8 s, 1,1 GB). Cifras en docs/21 §4.15. **Falta:** parte B (dibujar las teselas en `--gpu3d`:
  hoy sube el TIN entero y a 5 M pasa de 6 GB), 20 M no cabe al importar (levantamiento con dos
  `String` por punto y spade a 4,9 GB; ticket propuesto), LAS/LAZ y rejillas grandes. **Al copiar
  un proyecto hay que copiar sus `.redes-terreno` y `.redes-teselas`.**
- **F21-00 hecho (01/12, MAM-1205): cifras de partida del terreno grande** (docs/21 §4.14). Banco
  `redes-app --banco-terreno todo` sobre `redes_core::demo_terrain` (1 M, 5 M y 20 M puntos con
  quebrada, corte de vía y picos, más la red de 20k). Lo que encontró, sin arreglar: a 1 M la
  escena 3D pide 262 MB y se recorta (tope de 256 MB que pide Rune; la AMD ofrece 2 GB); 5 M se
  importa pero no abre (`E_TIN_INVALIDO`, más de 4 M triángulos); 20 M no se importa (> 6 GB por el
  `serde_json::Value`) y su escena 3D tampoco cabe en RAM; `z_at` crece lineal (36 → 806 µs) por la
  rejilla fija de 48 × 48; sin GPU (WARP) 1 M va a 6,8 fps. Presupuestos del terreno de 1 M en el
  CI (`tests/rendimiento.rs`) y mutación `terreno-rejilla-gruesa`. Sigue F21-06 (teselas y LOD) y
  F21-11 (la GPU que haya).
- **F20-15 hecho, aprobado por el consejo (01/12), ratificado por el usuario el 09/12.** Piezas propias del usuario con despiece (D24,
  docs/17 §15): skill `skills/redes-modelado` (sin scripts: `modelado.md`, `despiece.md`,
  `ejemplo-valvula.md`); `redes biblioteca importar` comprueba `<pieza>.despiece.json` contra los
  objetos del `.glb` (`redes_core::user_piece`, `biblioteca::mesh_objects`), tolerancia de volumen
  máx(0,5 %; 1 cm³) con filas a 6 decimales, avisos `W_DESPIECE_*` en `redes esquema`; sin despiece válido la pieza se
  dibuja y queda en `sin_despiece` con su motivo (`Entrada::sin_despiece`) y el inspector dice
  «sin despiece: motivo»; fixture `crates/redes-cli/tests/fixtures/pieza_propia/` (guion de Blender solo de
  prueba) y aceptación `crates/redes-cli/tests/pieza_propia.rs`; capturas en `out/f20-15/`.
  Límite conocido: `biblioteca aplicar` no gira la pieza propia según sus tubos.
  Consejo (D24, ratificado por el usuario el 09/12): piso de 1 cm³ (el de 0,0001 m³ ocultaba el vástago; la
  fixture declaraba mal el cuerpo y el vástago y se corrigió), `redes_piezas` obligatorio si un objeto
  es más de una pieza, `sin_dato` sin objeto con `—` y motivo, vértices soldados por distancia y
  aristas con ≠ 2 caras como malla abierta o no múltiple, sólidos solapados como límite escrito en la
  skill, cifras pequeñas con tres cifras significativas (inspector y CSV) y a 6 decimales en
  `cantidades`, temporal de Blender `<clave>.tmp.<pid>.<ext>`; capturas rehechas de cerca en `out/f20-15/`.
- **Lote F20 del 09/12 (aprobado por el usuario el 09/12)**: F20-09c (fichas de tema desde el objeto que
  declara el componente: índice `temas` con `familias` y `componentes`, `find_topic_sheets`,
  botón «Ficha de tema» del inspector), F20-09d (la OS.090 no pide Parshall tras el secundario:
  5.3.3.1 es tras cribas y desarenadores), F20-08c (el «0,60 x 0,0 m» de OPS/CEPIS es errata
  de la copia; sin segunda copia), F20-09b (evaluación de la skill con 4 planes ambiguos,
  docs/03 §5.1) y el paso 1) de F20-07b (receta del tanque séptico `build_plant_septic_tank`
  con piloto). Pasos 2) y 3) de F20-07b el mismo día (aprobadas por el usuario el 09/12, D87 ratificada por el usuario el 09/12):
  `build_plant_septic_filter` (FAFA, con `largo_filtro` nuevo y el medio al 85 % del RAS 2000
  E.4.7.9.3) y `build_plant_imhoff_tank` (sedimentador en V, zona de espumas, digestor en tolva,
  toma de lodos a 0,15 m de la OS.090 5.4.2.5 b; inclinaciones, ranura y traslape opcionales en
  ámbar), con pilotos y capturas en `out/f20-07b/`. Paso 4) hecho el mismo día (aprobado por el usuario el 09/12, D90 ratificada por el usuario el 09/12): la familia
  `saneamiento.filtro_percolador` con su ficha, `build_plant_trickling_filter` y el caserío FP-001
  (ver la entrada de F20-07b paso 4 arriba). Las tres primeras unidades están en la demo desde F20-13b.
- **Consejo de F20-09 aplicado (01/12, ratificado por el usuario el 09/12)**: decisiones Q1–Q5 en D20; la boca de
  600 mm del pozo dice «fila de pozo tangencial, aplicada por analogía» (pilotos del pozo con clave
  nueva); `biblioteca aplicar` devuelve `conexiones_ancladas` y la CLI compila sin avisos; tickets
  F20-09b, F20-09c y F20-09d.
- **Decisiones del consejo sobre F20-13 aplicadas (01/12, ratificadas por el usuario el 09/12; D17).** B1/B3:
  `redes_core::atomic_file` (`write_atomic`: temporal en la misma carpeta y renombrado;
  `FileLock`: `<archivo>.lock` con `create_new`, reintento cada 20 ms hasta 10 s, `E_IO_BLOQUEADO`)
  y `Biblioteca::update_under_lock` (cerrojo, relectura, fusión y escritura atómica);
  `Biblioteca::guardar` es atómico también para el manifiesto de cada proyecto. Un manifiesto
  compartido ilegible da `W_BIBLIOTECA_COMPARTIDA`, se deja de lado y no se sobrescribe; publicar en
  la compartida ya no hace fallar el horneado del proyecto. Q1: sin carpeta por defecto (fuera
  `user_library_root` y `%LOCALAPPDATA%\redes`); solo `$REDES_BIBLIOTECA` o `--compartida`;
  `--sin-compartida` se queda. B2: «sin catálogo» en el inspector y en `lista` (`origen`). Q2: una
  línea en docs/17. Q3: `--red agua` por defecto en `--help`, campo opcional `red` en
  `redes.catalogo/1` y `E_CATALOGO_RED` en `hornear --catalogo` e `importar catalogo`. Prueba nueva
  de que otro catálogo da otra clave al mismo codo. Tickets F20-13b (codos y tees en la cadena),
  F20-13c (limpieza de la compartida) y F20-13d (qué catálogo manda). Mutaciones nuevas:
  `compartida-sin-cerrojo`, `compartida-sin-releer`, `compartida-escritura-directa`,
  `compartida-manifiesto-roto`, `compartida-sin-catalogo`, `compartida-red-del-catalogo`.
- **F20-13 hecho (01/12), aprobado por el consejo (01/12), ratificado por el usuario el 09/12.** Biblioteca compartida de piezas comerciales
  (precisión de D17, docs/17 §14): `Recipe::is_shared` (pieza `colocacion: puertos` que no lee el
  sitio), `PortFrameRule::HandFree` (codo y tee con bocas `boca__N` y referencia que gira a la
  izquierda: izquierda y derecha son una pieza; el ángulo sigue en la clave), material y DN escritos
  igual; `hornear` busca y deja esas piezas en la compartida indicada (antes `%LOCALAPPDATA%\redes`) y las copia a la caché del
  proyecto (`de_compartida`); `--catalogo` hornea el juego de un catálogo (8 codos y 4 tees del PVC
  demo en 2,6 s) y `lista --compartida` lo lista; `anclas_de_glb` lee las anclas `boca`;
  `piece_anchors` y `model_placement` usan el marco anotado en `horneado.marco`. Piloto de la tee
  rehorneado y piloto compartido del codo DN 110 de 90° del catálogo PVC. Las pruebas de la CLI usan
  una compartida temporal y el paquete hornea su demo con `--sin-compartida`. Mutaciones nuevas: `compartida-con-mano`, `compartida-material-escrito`, `compartida-sin-ancla-boca`, `compartida-sin-copiar`. Capturas en
  `out/f20-13/`.
- **Decisiones del consejo sobre F20-08 aplicadas (01/12, ratificadas por el usuario el 09/12; D20).** Q1: la
  caseta o cámara de válvulas del tanque es su propio nodo (`agua.arqueta` · `valvula` o
  `agua.camara`) y la ficha del tanque solo la referencia. Q2: sin `cota_rebose` el tanque no se
  hornea; `W_PARAMETRO_FALTANTE` la nombra (núcleo y contrato con el binario, sin Blender). Q3:
  atributo opcional `funcion` (`aforo`/`mezcla`) en `comun.aforador` y fila «función» en el
  inspector (`—` sin él; nunca deducida, ninguna receta la lee). Q4: la cifra «0,60 x 0,0 m» de
  OPS/CEPIS se cita literal como dudosa y la receta no la usa (ticket F20-08c). `accessory_azimuth_deg`
  y `drain_offset_deg` pasan a `dibujo`; pilotos del tanque rehorneados (`35dbd6d0…`, `b9ca8893…`).
  Fichas de F20-08 «borrador, aprobado por el consejo (01/12), ratificado por el usuario el 09/12». Mutaciones
  nuevas: `tanque-colocacion-ambar`, `tanque-rebose-sin-clave`, `aforador-funcion-deducida`.
- **F20-08 hecho (01/12), aprobado por el usuario el 09/12.** Fichas en borrador `agua.tanque` (apoyados y
  elevado), `agua.tanque.accesorios`, `agua.bombeo`, `saneamiento.bombeo` y `agua.caseta-valvulas`
  con OS.030 (copia de terceros, sin verificar), RAS 2010 Título B (edición anterior; Res. 0330 no
  leída), OPS/CEPIS 04.108, 05.160 y 05.161 (copias SSWM), MAPAS tanques 2007, Rotoplas, Eternit y
  Flygt (aguas residuales, gráficas no leídas). No se pudieron leer: OS.040, CPE INEN 5, MAPAS de
  bombeo, el anexo de la RM 192, Amanco/Pavco y guías de Grundfos/KSB. Registro: `material_escalera`,
  `lado_tapa_acceso`, `dn_ventilacion`, `dn_rebose`, `dn_desague`, `indicador_nivel` en
  `agua.tanque`. `build_tank` lee además `cota_rebose` (obligatorio en el registro) y dibuja cada
  accesorio solo si se declara; sin él, `—` con el atributo que falta. Peldaños (0,30 m, 19 mm),
  brocal (0,05 m) y ventilación (0,30 m) citan su fuente. Pilotos `build_tank.json` (rehorneado) y
  `build_tank_accesorios.json` (nuevo). Mutaciones nuevas: `registro-tanque-sin-dn-rebose`,
  `tanque-rebose-sin-motivo`, `inspector-ventilacion-sin-nombre`. Capturas en `out/f20-08/`. Sin
  receta de tanque rectangular, elevado, estación de bombeo ni caseta: la cadena demo no tiene
  ninguno (tickets en cada §8).
- **Decisiones del consejo sobre F20-06 aplicadas (01/12, ratificadas por el usuario el 09/12; D20).** Q1: la
  Parshall mezcladora sigue en `comun.aforador`; la función «mezcla» la dicen `agua.mezcla` y la
  ficha mínima nueva `comun.aforador`, y su tabla de dimensiones es «sin dato» (no hay atributo de
  función que el inspector o el despiece puedan mostrar: ticket). Q2: `gravel_material` y
  `sand_material` del lecho de secado citan RAS 2000 E.4.10.7.3 y OS.090 5.9.6.5 (piloto del lecho
  rehorneado). Q3: las siete fichas dicen «RAS 2010 Título C, edición anterior; Res. 0330/2017 no
  leída». Q4: «borrador, aprobado por el consejo como borrador (01/12)» hasta citar OPS/CEPIS y
  OS.020 o INEN. Floculador: asbesto-cemento como cita heredada, láminas como «cita de producto en
  una norma», Alabama y lechos porosos sin subtipo. Sedimentador: alta tasa es lo que se construye y
  no tiene receta. Filtro: drenajes del rápido y del lento separados; corte de sección como ticket.
  `in_front_range` con prueba unitaria exacta. **Mutaciones:** F20-06 añadió 3 (el «8» eran los
  casos de su prueba); se añaden 6, todas detectadas con `-Solo`: `floculador-paso-sin-diseno`,
  `filtro-grava-sin-diseno`, `registro-sin-paso-pantalla`, `registro-sin-espesor-grava`,
  `lecho-secado-capas-por-subtipo`, `tramo-delante-al-reves`.
- **F20-09 hecho (01/12), aprobado por el usuario el 09/12.** Las fichas se buscan por familia y subtipo con
  `docs/familias/fichas/indice.json` (`redes_core::family_sheet`; una prueba exige que el índice
  solo nombre claves del registro y cubra toda ficha de la carpeta) y su estado se lee de la
  cabecera de la ficha. El inspector muestra «Ficha» (archivo y estado, botón que la abre con el
  programa del sistema) o «sin ficha»; `redes ficha <familia> [subtipo]` da ruta y estado en el
  sobre. La skill de ingesta tiene `references/fichas-familia.md` y un paso nuevo en su flujo:
  elegir subtipo con «Cuándo se usa y cuándo no», preguntar si duda, traer atributos opcionales
  sin inventarlos. `empaquetar.ps1` copia las fichas. Mutaciones nuevas (170 en total):
  `ficha-sin-familia-entera`, `ficha-idem-sin-heredar`, `ficha-subtipo-inexistente`,
  `inspector-ficha-callada`. Captura en `out/f20-09/`. Sin prueba con fixtures de que «el agente
  elige bien el subtipo» (la skill es texto, D5): ticket propuesto.
- **Decisiones del consejo sobre F20-07 aplicadas (01/12, ratificadas por el usuario el 09/12; D20).** Q1: el
  RAS 2000 Título E va «derogado», junto a la Res. 0330/2017 y el Título E de 2021, con su geometría
  como referencia histórica (el Título E de 2021 nunca para geometría). Q2: el filtro percolador
  sigue como ticket en `saneamiento.reactor` y será `saneamiento.filtro_percolador` con receta. Q3:
  el vertedero de salida del secundario es forma de la receta (ámbar) y la Parshall no se dibuja;
  ticket de salida opcional. Q4: F20-07b (séptico, FAFA, Imhoff, filtro percolador). Mutaciones
  conciliadas con `scripts/mutar.ps1` (166, con `ptar-alimentacion-sin-cita` y
  `ptar-barra-sin-ambar`, detectadas con `-Solo`). `DENSIDADES` rotulado densidad de referencia. La
  banda de la laguna no alimenta el despiece (prueba). Diez citas `fuente` de recetas muestreadas:
  todas con su fila en la ficha. Fichas de F20-07 «borrador, aprobado por el consejo (01/12),
  ratificado por el usuario el 09/12».
- **F20-07 hecho (01/12), aprobado por el usuario el 09/12.** Fichas en borrador `comun.reja`,
  `saneamiento.sedimentador` (séptico, séptico con filtro anaerobio, Imhoff, secundario),
  `saneamiento.reactor` (UASB; el filtro percolador no está en el registro), `saneamiento.laguna`, §10
  de `comun.desarenador` (en la PTAR) y `comun.lecho_secado` completada, con RAS 2000 Título E
  (derogado), RNE OS.090 (copia regional sin fecha), la guía OPS/CEPIS/05.163 y CONAGUA MAPAS 26 y 47.
  Recetas: materiales sin fuente `sin_dato` en reja, desarenador de dos naves, UASB y secundario;
  atributos opcionales `profundidad_barra` (`comun.reja`, ámbar si falta) y `altura_alimentacion`
  (`saneamiento.reactor`, 0,20 m citado del RAS y la OS.090 si falta); `anaerobia` en la receta de
  laguna; la banda de terreno bajo la laguna es `dibujo`. Pilotos de planta y de la cadena
  rehorneados. Capturas en `out/f20-07/` (`LEEME.md`). Sin receta: séptico, Imhoff, filtro
  anaerobio y filtro percolador (tickets en cada §8). Faltan IS.020, Resolución 0330, Ecuador y
  toda fuente de producto.
- **Decisiones del consejo sobre F20-05 aplicadas (01/12, ratificadas por el usuario el 09/12; D20).** Q1: sin
  `hormigon_armado` en los guiones de estructuras (pozo, captación, planta). Q2: tubo de hormigón de
  2,44 m con la ficha Concretec citada. Q3: escalones de cámara solo con `material_escalones`
  (atributo nuevo de `agua.camara`); el piloto de quiebre ya no los tiene y el de carga los declara.
  Q4: recetas que faltan, por orden: manantial, pase aéreo, dado de anclaje, galería. Contrato de
  receta: toda `forma` lleva `fuente`, `sin_fuente` o `dibujo` (tablas: `fuente_en`/`sin_fuente_en`)
  o la receta no carga; se citaron las formas del pozo (ESSMAR, CYPE, MAPAS), hidrante, ventosa,
  purga y válvula, y las de PTAR y tanque quedaron en ámbar. Inspector: decimales suficientes y
  «material —». Fichas de F20-05 «aprobadas por el consejo (01/12), ratificadas por el usuario el 09/12», salvo
  `agua.bocatoma` («pendiente de verificar RM 192»: no se pudo abrir el anexo oficial y las cifras
  [R2*] quedan sin verificar). **Todos los pilotos rehorneados.** Tickets propuestos: clase opcional
  «armado» / f'c en estructuras; válvula flotadora, rebose y limpia de la CRP (P8, P9 de
  `agua.camara`).
- **F20-06 hecho (01/12), aprobado por el usuario el 09/12.** Fichas en borrador `agua.mezcla` (con la Parshall
  como mezclador), `agua.floculador`, `agua.sedimentador`, `agua.filtro`, `agua.desinfeccion`,
  `agua.tanque.contacto` y `comun.lecho_secado`, con el RAS Título C 2010 (Colombia) y las normas de
  INAA (Nicaragua, copia OCR). No se pudieron leer: RNE OS.020 (Perú), CPE INEN 5 Parte 9-1 (Ecuador),
  MAPAS libro 24 (México, descarga rechazada), el manual OPS/CEPIS de 2004 (403) ni la Resolución
  0330 de 2017 (descarga incompleta); ninguna fuente de producto. Registro: `paso_pantalla`
  (`agua.floculador`) y `espesor_grava` (`agua.filtro`). Recetas de planta: formas sin fuente en
  ámbar, materiales sin fuente `sin_dato` (`plant_units.py` dibuja gris un material sin dato y no lo
  cuenta), pantalla difusora (RAS C.S.1) y grava de soporte (RAS C.Fi.1) con `fuente`. Pilotos de
  planta y de la cadena con `plant_units.py` rehorneados. Capturas en `out/f20-06/`. Abiertos
  (tickets en cada §8): recetas de sedimentador de placas y filtro lento, canaletas dentadas,
  `cota_canaleta_lavado`, material de pantallas, floculador vertical y Alabama, geometría del tanque
  de contacto y del lecho de secado sin fuente.
- **Decisiones del consejo sobre F20-04 aplicadas (01/12, ratificadas por el usuario el 09/12; D20).** Las
  cuatro fichas pasan a «aprobada por el consejo (01/12), ratificada por el usuario el 09/12», con la nota de que
  Ecuador y Perú no están cubiertos. `redes.receta/1`: una `forma` puede citar su `fuente` (origen
  «forma de la receta, según …», sin ámbar); la caja de válvula cita AyA y el tubo guía EMCALI, la
  pared del tubo guía sigue en ámbar; la profundidad dice «tapa − solera (dato del diseño)»; la
  retención con `caja_valvula` lo dice en el despiece. Correcciones de fichas: EN 558 ≠ AWWA C509,
  pautas de separación que la app no aplica, Pavco solo gamas, PVC y fundición por separado, boca de
  bomba del diseño, colores de EMCALI, caja y cámara sin doble cuenta, NCO-SE-DA-008 pendiente.
  **TB-401/TB-402:** la reimportación no los perdía (el horneado avisaba `W_PARAMETRO_FALTANTE` por
  `espesor_pared` y se dibujaban paramétricos); el visor descartaba de cerca el tubo paramétrico con
  un extremo detrás de la cámara. Corregido en `view.rs` (`in_front_range`); captura rehecha en
  `out/f20-04/codo-AX-401.png`. Tickets propuestos: profundidad de caja ≈ DN/2 si la solera es el eje
  de la válvula; reunir fuentes de Ecuador y Perú antes de v1; el codo se ve partido en dos
  embocaduras y los tubos no entran centrados.
- **F20-04 hecho (01/12), aprobado por el usuario el 09/12.** Fichas en borrador `comun.accesorio`,
  `agua.valvula`, `agua.hidrante` y `agua.arqueta` (cajas y cámaras de válvulas); fuentes y
  pendientes en cada §9 (faltan normas de Ecuador y Perú, AWWA C504/C509/C515 e ISO 7259, y cotas de
  accesorios de cualquier fabricante). Registro: `caja_valvula` (`agua.valvula`) y
  `diametro_boca_bomba` (`agua.hidrante`). `redes.receta/1`: fuente `tapa_menos_solera_si`. Receta de
  válvula: con caja, dado de maniobra, tubo guía y cubre válvulas, componentes `caja_valvula` y
  `tubo_guia`; hidrante con boca de bomba; formas sin fuente en ámbar en las siete recetas de
  accesorios. Pilotos rehorneados y piloto nuevo `fittings/compuerta_caja.json`. Capturas en
  `out/f20-04/` (`LEEME.md`). Abiertos (tickets propuestos en cada §8): campos de catálogo de
  válvula y accesorio (cara a cara, brida, altura, longitud y radio), recetas de curva, cruz, tapón,
  collarín, válvulas de control e hidrante de arqueta, válvula de aislamiento de la ventosa, ramal de
  purga desde la batea, brida del hidrante sobre la rasante y receta de cámara de válvulas
  (`agua.arqueta`, tipos EMCALI).
- **F20-05 hecho (01/12), aprobado por el usuario el 09/12.** Fichas en borrador `agua.bocatoma`,
  `agua.captacion`, `comun.desarenador`, `agua.camara`, `comun.cruce` y `agua.dado_anclaje` (fuentes y
  pendientes en cada §9; la RM 192-2018 de bocatoma y captación se leyó por resumen automático y hay
  que comprobarla). Recetas: todas las formas de `build_intake_weir`, `build_intake_desander` y las dos
  cámaras van en ámbar (parámetro `origenes`); tapa, escalones y purga con material `sin_dato`; la boca
  de acceso de la cámara sale de `diametro_tapa` (atributo opcional; sin él, 600 mm con fuente). Sin
  receta: captación de manantial, galería, pase aéreo y dado de anclaje (tickets propuestos en cada
  §8). Pilotos de captación rehorneados. Capturas en `out/f20-05/` (`LEEME.md`).
- **Consejo del 30/11 sobre F20-03 (ratificado por el usuario el 09/12).** Las tres fichas de
  tuberías quedan «aprobadas por el consejo»; decisiones Q1–Q6 en D20. La junta tubo–pozo ya no se
  dibuja: `junta_conexion` se cuenta en el despiece (función nueva `counted_without_shape` de
  `redes_bake.py`) y sale `seal_thickness_m`. Tubo: el anillo solo en la junta `elastomerica` y con
  material `sin_dato`; la campana sin junta declarada no lleva anillo; tabla de longitudes con `prfv`,
  sin `hormigon_armado`, y claves sin fuente (`pead`, `fundicion`, `asbesto_cemento`, `gres`, `otro`)
  en ámbar con `tabla_por`/`sin_fuente_en`. Todos los pilotos rehorneados (cambió el guion común).
  Tickets propuestos: `junta_conexion` por tubo, valor `rollo` para PEAD en el catálogo.
- **F20-03 hecho (30/11), aprobado por el usuario el 09/12.** Fichas en borrador `tuberia.materiales`,
  `tuberia.juntas` y `tuberia.union-pozo` (fuentes y pendientes en cada §9). Receta del tubo: juntas
  `electrofusion`/`mecanica` (parte `manguito`) y `brida` (parte `bridas`, 2 por tubo); todas las
  formas de la junta con `sin_fuente` y parámetro `origenes`. Pozo: atributo opcional
  `junta_conexion` → collar por tubo y componente `junta_conexion` del despiece. Capturas en
  `out/f20-03/` (`LEEME.md`). Abiertos (tickets propuestos): campos de catálogo para campana,
  manguito y brida (P4, P5 de `tuberia.juntas`), longitud útil frente a total, PEAD en rollo, la
  forma «resto → campana con anillo» en PVC cementado, `conexiones_pozo` en el catálogo, y que el
  tramo cortado de un tubo con bridas no reubica la brida del extremo.
- **Consejo del 30/11 sobre F20-02 (ratificado por el usuario el 09/12).** Las cinco fichas de
  alcantarillado quedan «aprobadas por el consejo»; decisiones Q1–Q11 en D20. Registro: 311
  subtipos (fuera `saneamiento.pozo` · `inspeccion_rectangular`, `camara.compensacion`,
  `descarga.pozo_infiltracion` y `descarga.rebose_tanque`); acometida sin `caja` ni `trampa_grasa`;
  `patio`, `tipo_ranura`, `emisario_talud` y `cso_reja` rotulados «(sin fuente)». `build_outfall`
  dibuja `saneamiento.descarga` · `emisario_muro` (DS-001 en la cadena; `comun.cuerpo_receptor` sin
  receta). Pozo: `sin_fuente` en `redes.receta/1` (ámbar «forma de la receta, sin fuente»),
  `material_escalones` sin dato → `—`, losa superior = Ø exterior del fuste + 2 × 0,15 m (sin fuente),
  atributos opcionales `altura_base`, `relacion_canal`, `pendiente_banqueta`. Tickets propuestos:
  el río como objeto propio de la cadena (sin receta), `cover_material` también como dato del
  producto, enum `tipo_descarga` con `rebose` sin subtipo.

- **F20-02 hecho (30/11), pendiente de aprobación del usuario.** Parte A: fichas de alcantarillado en
  borrador en `docs/familias/fichas/` (`saneamiento.pozo.caida`, `.camara`, `.sumidero`,
  `.acometida`, `.descarga`), con OS.070 (Perú), CPE INEN 5 9-1 y EMAAP-Q (Ecuador) leídos por
  fin; sus «qué cambia en la receta» son propuestas. Parte B: la receta del pozo de inspección sigue
  la ficha aprobada (P1–P3, P5–P9): fuente `atributo_opcional` + `origenes` en `redes.receta/1`
  (`sistema_constructivo`, `tipo_cono`, `diametro_tapa`, `tipo_tapa`, `material_escalones`; sin el
  dato, forma de la receta y el inspector lo dice), cuerpo prefabricado en base, anillos, cono y
  ajuste; losa superior; cañuelas semicirculares por tubo y banqueta al 5 %; escalones 0,25/0,25 m;
  losa de fondo DI + 0,60 m. `redes_bake.py` cambió (componente opcional «sin dato del diseño»), así
  que todos los pilotos se rehornearon. Capturas en `out/f20-02/` (`LEEME.md`). Abiertos: P4 (junta
  tubo–pozo, a F20-03), juntas entre anillos, P10; la banqueta es un campo de alturas facetado y pesa ≈ 160 kB del `.glb` (ticket: malla alineada con cada cañuela); la app no tiene corte por línea de comandos (las vistas interiores salieron de Blender).

- **F20-10 y F20-11 hechos (30/11), pendientes de que el usuario apruebe `out/f20-10/` (3 capturas y
  `LEEME.md`) y la lista de materiales `out/f20-11/lista-materiales.csv`.** Cada receta escribe
  `<clave>.despiece.json` según el contrato `despiece` de su `.receta.json` (docs/04 §5.7); el pozo
  es ahora losa de fondo, fuste y cono como objetos separados; `redes cantidades --grupo despiece`
  suma el proyecto y el inspector muestra el despiece de la pieza. La cadena no tiene catálogo con
  sus DN (el de PVC llega a DN 160), así que sus tubos salen `—`; en la copia de las capturas la
  entrega pasa TB-106 a DN 160 S 12,5 (21 tubos). Pendientes vistos en las capturas: dientes de sierra
  en la unión fuste–cono del pozo (caras coincidentes entre sólidos), el tinte verde de la selección
  tapa los materiales, la línea de fuente del catálogo es larga en el despiece, el inspector no se
  desplaza en `--snap`. Pilotos de `tools/blender/piloto/` rehorneados con su despiece.

- **F20-08b hecho (30/11), pendiente de que el usuario apruebe `out/f20-08b/` (capturas y
  `LEEME.md`).** La cadena queda **90 de 90** con pieza horneada y `cantidades --grupo despiece` sin
  objetos en `sin_despiece` ([informe](familias/F20-08b-cadena.md)): reja manual con la receta de la
  mecánica; recetas nuevas de purga, Parshall (fila de la tabla declarada por el diseño, nunca
  calculada), desinfección (losa y tanque como dato, nunca desde la capacidad), casetas, reservorio
  apoyado, laguna (bordos sin contar, D4) y cabezal de descarga; atributos nuevos en el registro,
  datos de ejemplo en el demo y `demo/cadena-completa.redes` regenerado; pilotos en
  `tools/blender/piloto/chain/`. Abierto: la Parshall y la descarga se niegan sin su único tubo de
  llegada y hacen fallar el lote de su receta; la purga sale siempre al lado +Y del marco.

- **Siguiente sesión (traspaso 01/12, tras la noche del consejo):** F20 tiene hechos F20-00…14 salvo F20-15. Lo que hizo el consejo de revisores (D20, un párrafo por ticket de F20-02 a F20-08) está **pendiente de que el usuario lo ratifique**; las fichas de F20-02…08 son borradores aprobados por el consejo (faltan Perú, Ecuador y la Res. 0330 en casi todas). Falta: (1) F20-15 (MAM-1203, piezas propias con despiece); (2) arreglos del consejo sobre F20-09 (avisos de clippy de la CLI en `main.rs` 467/646/656, matiz de MAPAS 2.32 en la ficha del pozo, nota «sin ficha» en el LEEME de `out/f20-09/`, comprobar UTF-8) y sus tickets (evaluación de elección de subtipo con planes de prueba, enlace a fichas temáticas); (3) consejo sobre F20-13 y sus preguntas (¿biblioteca compartida por defecto en `%LOCALAPPDATA%\redes` u opcional?, puertos con nombre de flujo en piezas rectas, `--red agua` por defecto); (4) ~~pasada completa de `mutar.ps1`~~ hecha el 01/12: 196 mutaciones en 37,8 min, 0 supervivientes y 3 patrones renovados (`tee-referencia-en-el-ramal`, `inspector-forma-sin-ambar`, `camara-boca-sin-diseno`); (5) seguimientos MAM-1200, 1201, 1202, 1204 y las recetas F20-07b (séptico, FAFA, Imhoff, percolador). Después, F21.
- F20-01 hecho, pendiente de que el usuario apruebe la plantilla: método de las fichas (fuentes, enlace con registro, skill de ingesta y receta, criterio de aprobación) en `docs/familias/fichas/LEEME.md`, `_plantilla.md` y la ficha del pozo de inspección con fuentes leídas (RAS, ESSMAR, CONAGUA, CYPE, Andece) y diez diferencias con `build_manhole` como tickets propuestos (P1–P10, para F20-02 y F20-10). Faltan OS.070 (Perú), CPE INEN (Ecuador) y un manual de fabricante de pozo.
- F20-00a, F20-00b, F20-00c, F20-00e y F20-00f hechos y aprobados por el usuario.
- F20-00d hecho (trazado flexible o rígido), pendiente de que el usuario apruebe out/f20-00d/. Seguimiento hecho (29/11): un giro que no casa con un codo del catálogo se acepta si la diferencia con el codo más próximo cabe en la deflexión de junta, con un hallazgo `informativo` (no es incumplimiento); `no_aplica` = 0° y `no_publicado` deja la diferencia `no_evaluable` con motivo. La lista de la app agrupa los `no_evaluable` por regla y la cámara encuadra el hallazgo a su tamaño; captura en `out/f20-00d/cambio-direccion.png` (rehecha el 30/11) y `.redes` de `out/f20-00e/` y `out/f20-00f/` regenerados (los catálogos ya llevan `trazado`). Abierto: la vista 3D no curva el tubo flexible (F20-14); el cambio de pendiente y los giros en válvulas o pozos pasan a F20-12.
- Capturas de F20-00d y F20-12 rehechas (30/11): el usuario rechazó las de la fixture mínima («no representan algo real»). Ahora son una copia de la cadena demo (terreno real, piezas horneadas) con defectos puestos por la entrega (`out/f20-12/proyecto/hacer_plan.py`, `importar reimportar`), uno por regla, cada uno listado en `out/f20-12/LEEME.md`; `out/f20-00d/cambio-direccion.png` es el ramal de PEAD DN 110 con el catálogo de Pavco Wavin. La app rodea el hallazgo elegido con un **anillo magenta** y su mensaje, sobre la vista, con y sin `--gpu3d` (`validacion::marker`), y `--scene validar` acepta `--regla`, `--vista planta|perfil` y `--distancia`, a escala real. Pendientes que se vieron: `importar reimportar` no aplica el `catalogo` de los objetos del plan (hubo que asignarlo con `importar catalogo --tramos`); el tubo flexible horneado sigue la cuerda (F20-14) y en las capturas el trazado se lee por su línea; una pieza con una boca libre no se hornea (queda la de respaldo).
- Segunda ronda de capturas (30/11): el usuario aprobó `extremo_suelto`, `duplicado`, `piezas_solapadas`, `cruce_sin_nodo` y `cambio-direccion` y pidió rehacer `puerto_libre`, `union_incompatible` y `curva_vertical`. Hecho F20-14 (pendiente de aprobar capturas): el tubo horneado de un catálogo `trazado: flexible` sigue su trazado en planta y en perfil (un barril por tramo recto del trazado, con solape en las esquinas); sin catálogo o rígido sigue por la cuerda. La te AX-201 se hornea con su ramal sin tubo como boca abierta (`ramal_libre_deg` 90° del contrato de la te: convención de dibujo, el plan no dice el lado). El hallazgo elegido encabeza la lista del panel Validación. `--scene validar` acepta además `--azimut`, `--elevacion` y `--rotulo arriba`. El pintor corta en el plano de la cámara el tubo comercial que pasa junto a ella (antes desaparecía entero en las vistas cercanas). TB-102 pasa a DN 63 en la entrega de prueba (con DN 110 la diferencia apenas se veía; `out/f20-12/LEEME.md`). Capturas nuevas en `out/f20-12/` y `out/f20-00d/`; las anteriores en `out/f20-12/anterior-rechazado/ronda-30-11/`. Pendiente: la selección tiñe de verde el tubo y la te elegidos (no se ve el negro del PEAD) y la soldadura a tope no se dibuja en los tubos que curvan.
- Tercera ronda (30/11, tarde): `cambio-direccion` y `curva_vertical` rehechas más cerca (5 m y 7 m, oblicuas, con la cámara sobre el terreno). El tubo de PEAD salía como cinta porque el pintor pintaba el tubo horneado elegido de un verde liso; ahora lo sombrea en ese verde. El pintor recorta además en el plano de la cámara el triángulo del terreno que pasa detrás de ella (antes se descartaba entero y dejaba una franja oscura en las vistas cercanas). Las otras seis capturas se regeneraron con los mismos comandos (solo cambia el sombreado del tubo elegido); comandos de las ocho en `out/f20-12/LEEME.md`. Pendiente de aprobar las ocho.
- F20-12 hecho (integridad de la red en `validar`), pendiente de que el usuario apruebe `out/f20-12/`: `extremo_suelto`, `puerto_libre` (salvo `extremo_libre` del plan), `union_incompatible`, `duplicado`, `piezas_solapadas` y `cruce_sin_nodo`, con la tolerancia del proyecto `tolerancia_posicion_m` (sin valor de referencia: sin ella, un `no_evaluable` por regla); `cambio_direccion` mide la curva vertical cuando las cotas son dato y juzga el giro en válvulas rectas; no lo juzga dentro de pozos, cámaras y unidades de planta (su receta toma `conexiones`). Cadena demo (`redes proyecto cadena`, `--reglas` con `tolerancia_posicion_m` 0,01 m): las seis reglas de integridad salen limpias tras declarar `extremo_libre` en VL-112 (válvula de fin de línea de F17-08: es una declaración que faltaba, no un arreglo del trazado). Siguen, de antes de F20-12 y sin corregir: `recubrimiento` en las 12 conducciones TB-001…TB-013 y en CL-307…CL-312 (cota segura sin DI ni espesor; TB-001 ≤ −1,40 m y TB-013 ≤ −3,80 m: el tubo sale del terreno, defecto real del demo), `nodo_aislado` en los 12 pozos PZ-201…PZ-212 (las calles del pueblo no tienen colectores entre ellos), `longitud` sin longitud declarada (36) y `cambio_direccion` `no_evaluable` en todos los giros de PVC porque el demo no tiene catálogo (111, 6 de ellos en válvulas, nuevos con F20-12); `union_incompatible` da 2 `no_evaluable` en la ventosa VL-001 con TB-003 y TB-004: va sobre la tubería (su DN es el de su salida) y su material es el del cuerpo, así que no queda nada que comparar; conviene que esa pieza no se evalúe en lugar de salir sin dato (pendiente). Abierto: A4 (qué otras piezas admiten giro).
- Abierto de F20-00c: clases y catálogo para la cadena demo (DN 200/250 frente a un catálogo hasta DN 160), discrepancia entre el dato del tramo y el catálogo (con F20-12), coincidencia exacta de material y clase, válvulas e hidrante en `redes.catalogo/1`. Hecho con F20-00e: el inspector ya muestra cada valor de la pieza horneada en español con su unidad y su fuente (`crates/redes-app/src/piece_labels.rs`).
- Rediseño de la app aprobado: prototipo en Rune (`cargo run -p redes-app --example rediseno -- --snap out/rediseno/principal.png --size 1280x800 --scale 2`), tickets F18-13…21. La capa «Estructuras comunes» (9 `comun.*`) se separa de Alcantarillado.
- Prueba final de la v1: F16-14 (dos proyectos vitrina); falta decidir de dónde sale su diseño.

Pendientes conocidos de F17:

- F17-08 aprobado por el usuario (28/11). Los 9 objetos sin receta (RJ-001, VL-002, AF-001, DI-001, CS-001/002, TQ-002, LG-001, CR-001) pasan a F20-08b; los ajustes de escenas, piezas de respaldo, conteo del terreno en el inspector y la malla 3D del banco, a F17-14: **hecho y aprobado por el usuario (28/11)** de `out/f17-14/` (docs/familias/F17-08 §7): escena `pueblo`, `detalle` a 356 m, iso sobre la red con los tubos lejanos como líneas en `--gpu3d`, una sola pieza de respaldo para el pintor, el pase 3D y el glTF, «puntos de terreno 8400» y banco 34,3 → 32,7 MB con la causa en docs/21 §4.4.
- El usuario aprueba las capturas de `out/f17-04…07/`, `out/f17-08/` y `out/f17-09/` y las particiones dato/forma de cada informe de `docs/familias/`.
- El dibujo del tubo en el ancla de tipo (`entrada`/`salida`) de una pieza propia usa su distancia en planta y no el giro de la pieza (F15-14e).
- Válvulas de EPANET como enlace (sin nodo) no se hornean; subtipos sin receta (5 bocatomas, 4 desarenadores, 6 cámaras, otros aforadores, otras desinfecciones y tanques, lagunas aireada y anaerobia) siguen con la pieza de respaldo (F20).
- Discrepancias de la demo sin corregir: BC-001 `altura_barraje` 1,4 frente a cresta − fondo 1,8; CA-002 `altura_caida` frente al tubo que llega.
- El pase 3D no corta (el corte solo sin `--gpu3d`) y el pintor ordena mal a veces caras grandes de las unidades de planta.
- Hornear todas las recetas de un proyecto en una llamada; limpieza de la caché.
- F17-09: con `--gpu3d` lo enterrado de la cadena no se ve (tuberías a 1,2–1,55 m, válvulas sobre la
  solera del tubo, fustes de pozo y cuerpos de las unidades bajo su coronación a 0,3 m): lo resuelven
  los recortes de excavación de F21-09. En ladera, la esquina alta de algunas obras queda bajo el
  terreno (LS-001 ~1,1 m, LG-001 ~1,0 m, CA-002 ~0,3 m). `redes validar` marca recubrimiento corto en
  los tramos que entran a obras por encima del terreno (TB-013 al reservorio, la toma TB-001, la
  PTAR y el emisario): es la geometría del demo, no se corrige.

Pendientes conocidos de F14 (fase cerrada; no bloquean F17):

- `ClaveMalla` supone que todo cambio del proyecto sube `revision` (o cambia el `Arc` del proyecto).
  Un cambio que no pase por `commit` dejaría la malla del pase 3D desfasada hasta el siguiente. Desde
  F14-08 deshacer y rehacer cambian el proyecto en su sitio (mismo `Arc`): dependen de que cada paso
  registrado mueva `revision`, como hacen hoy todas las ediciones de la app.
- F14-08: cada edición de la app sigue clonando el proyecto entero un momento (para no dejarlo a medias
  si el dominio la rechaza) y compara nodos y tramos para sacar la diferencia; es memoria transitoria,
  no se guarda. La pila no sigue `terrain`, `entorno`, `fuentes` ni `enlaces`: la app no los edita (D12).
- F14-04 pedía escena ≥ 3×: con el mismo perfil da ×2,7 a 20k encuadrada y ×3,7 a 50k (×4,3 a 20k contando
  F14-09). **El usuario lo acepta como hecho**; si algún día se quiere el ×3 estricto a 20k, lo que queda es
  el teselado de tubos y pozos.
- La rejilla de selección (F14-07) se rehace al primer clic tras cada `rebuild`; con 20k encuadrados una
  celda junta hasta ~3 000 objetos (filas lejanas apiñadas). Es O(1) amortizado por cámara, no por densidad.
- F14-05: el `.glb` comparte la malla de las piezas con la misma `ClavePieza`, pero no parte las
  piezas como `scene3d`. Pozos de distinta altura siguen siendo mallas distintas. El lector de la
  biblioteca (`leer_glb`) corta en 10 000 nodos, así que el `.glb` de una red de más de 10k piezas
  no se puede volver a importar como modelo (no es su uso).
- F14-05: en `--gpu3d` la caja (LOD 0) de un pozo lejano usa el color medio de la pieza y, en una red
  encuadrada de 20k, se ve como puntos. Es correcto, pero es poco: la selección y los colores de
  revisión siguen siendo del camino 2D.
- `gpu3d.rs`: el campo `Resources::depth` da el aviso `dead_code` (ya estaba antes de F14-02; solo se
  guarda para mantener viva la textura de profundidad).

## Cómo retomar

**Traspaso del 17/12 (Paridad CLI–app construida, falta `revisar`).** Rama `cambio/paridad-cli-app`, cambio `docs/changes/archive/2026-12-17-paridad-cli-app/` (estado en su `progress.md`). Tickets 01–12 construidos en serie, cada uno con `check` en verde; el 12 dejó la prueba de feature (`redes-cli/tests/paridad_cli_app.rs`), la demo `scripts/demo.ps1 paridad-cli-app` (CLI con vhs), las capturas de aprobación de CA-25 rehechas en `out/paridad-cli-app/final/` con su `.commit`, la prueba de punta a punta de CA-29 (`banco_lectura.rs`) como paso propio de `check -Completo`, las cifras (docs/21 §4.44), D154 (docs/22) y `check -Completo` (`evidencia/12-check-completo.txt`). La spec ganó en el cierre la lista de pruebas que cambiaron ticket a ticket (enmienda). Siguiente: `revisar`. Aparte, en docs/18 §PC: el límite de tamaño común para `.redes` y rescate (PC-07, épica 14); los errores de uso de clap fuera del sobre (UX-06) y la prueba inestable de `atomic_file` (`2026-12-17-paridad-cli-app-r0-FIA-01`) siguen en la épica 14.

**Traspaso del 16/12, noche (arreglo de la ronda 2 de Vista de cerca).** `revisar` ronda 1 dio CAMBIOS REQUERIDOS (B1–B5, `docs/changes/archive/2026-12-16-vista-de-cerca/verify.md`); el arreglo los cierra con pruebas que fallaban antes (`evidencia/r2-rojo-*.txt`), 57 mutaciones `-Solo` detectadas, los escenarios del adversario repetidos con el release (`evidencia/r2-binario.txt`), la rejilla medida antes y después (docs/21 §4.43) y la demo regrabada. VR-14 quedó hecho con B2. Siguiente: la ronda de cierre de `revisar` con un revisor nuevo; después, la puerta 3.

**Traspaso del 16/12 (vista de cerca construida, falta `revisar`).** Rama `cambio/vista-de-cerca` (sale de `fabrica/retro-2026-12-16`; se entregan juntas), cambio `docs/changes/archive/2026-12-16-vista-de-cerca/` (estado en su `progress.md`). Tickets 01–09 construidos en serie, cada uno con `check` en verde; el 09 dejó la prueba de feature (`versioned_scripts.rs`, recorre el guion `demos/vista-de-cerca.guion.json` paso a paso), la demo `scripts/demo.ps1 vista-de-cerca` (el manifiesto gana `preparar`: órdenes de `redes` sobre una copia del proyecto del repo, aquí `biblioteca fijar` de VL-111), las capturas de aprobación rehechas en `out/vista-de-cerca/` con su `.commit`, las cifras (docs/21 §4.43), D149 y D151 cerradas y D152–D153 (docs/22), y `check -Completo` en verde (`evidencia/09-check-completo.txt`). Siguiente: `revisar`. Si se toca una receta, rehornear la cadena demo con `scripts/hornear-cadena.ps1` (AGENTS.md, Trampas). Pendientes aparte en docs/18 §VR: junta de la cadena demo (VR-11), `proyecto diff` y la pieza horneada (VR-12), la escena de Blender con el elemento fijado (VR-13), la marca lejana de un nodo sobre un tramo corto (VR-14, con F24-12), `Tab` en la tarjeta y la cinta (VR-15), el tubo elegido sin tinte en la GPU de cerca (VR-16, hallazgo `2026-12-16-vista-de-cerca-r0-UX-01`) y la barra de estado que acorta avisos (VR-17, con UX-03).

**Traspaso del 15/12 (F25-06 construido, falta `revisar`).** Rama `cambio/fijar-elemento`, cambio `docs/changes/archive/2026-12-15-fijar-elemento/` (estado en su `progress.md`). Tickets 01–08 construidos en serie, cada uno con `check` en verde; el 08 dejó la prueba de feature, la demo `scripts/demo.ps1 fijar-elemento -Cambio 2026-12-15-fijar-elemento` (video en `~/.fabrica/demos/redes/2026-12-15-fijar-elemento/`), las cifras (docs/21 §4.42), D136 cerrada en docs/22 y docs/28 §8.6. Las capturas de la app (CA-02, CA-16) son las del ticket 05 en `out/f25-06/` (con su LEEME y `captura.ps1`). Sigue `revisar` (lo lanza el agente) y luego la puerta 3. Salieron como tickets aparte: **F25-24** (reimportar conserva el `elemento` fijado; condición de v1), F25-25 (`aplicar --comandos` con `--sin-oficial`), F25-26 (pista de `importar --glb` sin `--capa`) y F25-27 (`keep_model_data` con F25-07). Para `revisar`: la rama `Step::Whole` que aporta sus árboles al conjunto conservado no tiene mutación propia (ticket 05b); el cambio de `importar --glb --capa` que no copia un despiece fuera de metros (`W_DESPIECE_INVALIDO`, ticket 06) va fuera de la letra de su ticket.

**Traspaso del 10/12 (F25-12 hecho).** Las 36 recetas son la capa oficial de la biblioteca:
- `biblioteca-oficial/<familia>/<nombre>/1.0/`, una por receta, con `indice.json` al día. Nivel 0 el tubo y los accesorios; nivel 1 el resto (válvulas, hidrante, pozo, captación, cámaras, descarga, Parshall, alcantarilla, caseta, tanque, desinfección, laguna y las catorce `plantas/<unidad>-obra-civil`). CC-BY-4.0, autor Redes.
- `fuente/` lleva la receta, su guion, `redes_bake.py` y sus módulos, byte a byte iguales a `tools/blender`. `tools/blender` sigue siendo donde se escriben: cambiar una receta exige publicar otra versión de su elemento, y `redes-core/tests/biblioteca_oficial.rs` lo vigila (también que cada `modelo.glb` sea un piloto de su receta, sin avisos y con el índice al día).
- El modelo es un piloto versionado (git guarda el blob una vez). Cinco recetas no tenían piloto: se hornearon en `tools/blender/piloto/oficial/` (reducción, ventosa, adaptador brida–espiga, junta de desmontaje y alcantarilla vial).
- Ficha de dibujo (`se_cuenta: false`, cita de la receta y del piloto) y despiece sin cantidades: la muestra no se cuenta; en un proyecto se hornea con el plan. Las partidas `m`/`m2` de una receta no entran (el contrato de filas solo admite `m3` y `u`). Conexiones desde las anclas del piloto con el DN del piloto; uniones: espiga/campana, campana, brida, brida/espiga y `pasamuro` (valor nuevo de `union`) en obra civil; la purga, la ventosa y el hidrante sin conexiones porque su receta no dibuja la unión; las anclas que caen bajo la losa, fuera de la caja del modelo (entrada y salida de la desinfección, salida del tanque), tampoco son conexión.
- `hornear --receta X`: `--recetas` → capa oficial (`layer_recipes`) → `tools/blender` junto al programa; `--catalogo` sin `--receta` usa la oficial. Blender corre una copia de los archivos (`LoadedRecipe::run_files` en `horneado/lote-<pid>/`, que se borra): la capa no gana `__pycache__` y las claves no cambian (la cadena demo cuenta igual).
- `biblioteca validar … --estricto`: avisos sin errores dan `E_BIB_ESTRICTO` y `--indexar` no escribe. El CI lo corre sobre `biblioteca-oficial` tras el release.
- `biblioteca importar --glb X --familia F --capa usuario|empresa --licencia L [--nivel 0|1]`: la pieza propia entra como elemento (modelo sin normalizar, despiece, `apoyo`, ficha de dibujo, sin conexiones), escrito al lado del `.glb` y borrado tras importarlo. Sin `--capa`, el camino de F20-15 a la biblioteca del proyecto sigue (lo necesita `biblioteca aplicar` hasta `asignar_elemento`).
- `empaquetar.ps1` copia `biblioteca-oficial` como `biblioteca/`.

Decisiones menores (docs/28 §13.1): variante de muestra en vez de variantes por DN; sin `parametros` en el manifiesto (los declara la receta); `pasamuro`; sin conexiones donde la receta no dibuja la unión; `--nivel` 1 por omisión al importar un `.glb` suelto.

Queda: comparar una menor con la anterior (D140); que F25-05/F25-06 coloquen y fijen estos elementos y generen la variante desde `origen.fuente` (§8.3); F25-13 (válvula SolidCraft).

**Traspaso del 10/12 (F25-05 hecho).** Un nodo del plan ya dice qué elemento de la biblioteca usa, y Redes lo fija, lo coloca y lo une a sus tubos. Si no lo encuentra, dibuja el respaldo.
- `redes.plan/1` admite `elemento: {ref, parametros, fuente}` por nodo (`ingest::PlanElement`; `ELEMENT_FIELDS` rechaza otros campos). El nodo guarda `elemento: {pedida, referencia, parametros, fuente, motivo}` (`pinned_element::NodeElement`).
- `library_pin::pin_asked_elements` corre tras `importar plan` por `session::aplicar_con_bibliotecas` (y `apply_batch_in_layers` en `aplicar`), con las `LibraryRoots` que arma la CLI (`importar plan --sin-oficial`). Fija con `resolve_assembly`, pasa cada elemento del árbol por `check_element` y guarda en `Project.elementos` (el `.redes`, que sube a `redes.project/10` sin conversión) el árbol con capa, versión, huella y archivos (tamaño y BLAKE3), y en memoria los bytes. `project_io::save_in` los escribe en `biblioteca/elementos/<16 hex>/` junto al `.redes`; guardar en otra carpeta copia desde la de origen. El proyecto abre sin bibliotecas.
- Si no lo encuentra (ninguna capa, referencia o versión que no está, `@MAYOR`, parámetro fuera de rango, elemento que no pasa su validación): `ok:true`, `W_ELEMENTO_NO_ENCONTRADO` con el nodo y la referencia, `motivo` en el nodo, pieza de respaldo, hallazgo `elemento_sin_biblioteca` y una línea `elemento` «sin dato» en el despiece (`breakdown::element_not_found`).
- `library_placement::element_placement` gira el elemento hacia sus tubos (candidatos por par tubo y conexión del mismo DN; gana el que asigna más, luego el que respeta entrada y salida, luego el de menor error) y da las anclas `<conexion>__<tramo>`. `bake::model_placement` y `piece_anchors` las usan primero, así que `pipe_layout::wall_offset` dibuja los tubos desde las bocas: solo dibujo (D46 P1). La app dibuja la copia (`element_pieces`, `drawn_piece_id`) y el inspector tiene la sección «Elemento», con «elemento no encontrado» en ámbar.
- `validar`: `elemento_sin_biblioteca`, `elemento_conexion` y `elemento_parametro` (aviso).

Decisiones menores (docs/28 §8.5):
- el árbol fijado vive en el `.redes`, no en `biblioteca.json`;
- la carpeta de la copia lleva 16 hexadecimales de la huella;
- la discrepancia de parámetros tiene su propia regla (`elemento_parametro`);
- `@MAYOR` se rechaza en el plan;
- un elemento que no pasa `check_element` cuenta como no encontrado.

Pruebas: `library_pin/tests.rs` y `library_placement/tests.rs` (`FuentesMemoria`/`MemoryStorage`), y tres pruebas nuevas en `redes-cli/tests/biblioteca_jerarquica.rs` con el binario real (fijar, abrir sin capas, `proyecto diff` sin cambios, referencia inexistente con aviso, hallazgo y «—»).

Queda:
- la ida y vuelta por DXF y `reimportar` no traen el `elemento`;
- el código del nodo antepuesto a la subpieza y la instancia del árbol (F25-07, F25-10): hoy se dibuja la malla del elemento raíz;
- `W_ELEMENTO_ALTERADO` y `asignar_elemento` (F25-06).

**Traspaso del 10/12 (F24-25b hecho).** La tornillería ya es de la unión (D112, D113, D117, D119). Módulo `joint_breakdown` en `redes-core`: `project_joints` recorre los nodos y da cada unión una vez (`<nodo> ↔ <tramo>`): las bocas de una válvula de compuerta, mariposa o retención y de una junta de desmontaje, la boca de referencia del adaptador brida–espiga (su único tramo, o el primero del marco de bocas) y la brida interna de ventosa y purga (sobre su collarín o te, sin tramo). La brida se busca por DN y `taladrado` (atributo nuevo, opcional, de `agua.valvula`, `comun.accesorio` y las dos tuberías en `familias.json`; mayúsculas y espacios no cuentan) en el catálogo de la pieza y luego en la norma de bridas del usuario de su red; sin fila, el `numero_pernos` del plan (D139; la base oficial llegará con F25-12/F25-07). Pernos, tuercas y arandelas (pernos × `tuercas_por_perno` / `arandelas_por_perno`) y un empaque por unión, cada línea con su fuente; lo que falta, «—» con el motivo, y `missing` nombra el campo. Caras con DN o taladrado distinto → `mismatch` y las cuatro líneas «—» (D117). En un codo, tee, reducción, unión o tapón, cada boca con junta elastomérica (la única del catálogo del tubo, o `tipo_junta` del tramo) cuenta un `anillo` con la sección y el material de la fila del tubo. `count_flange` es público para que F25-07 cuente las uniones de un ensamble por sus `conexiones`. `breakdown::project_bill` suma esas filas con las de los objetos (`Bill.joints`; `add_to_line` sale de la función) y `cantidades --grupo despiece` da `data.uniones`. `validar` gana `brida_discrepante` (aviso por unión) y `pieza_sin_especificacion` (informativo, uno por pieza, con `falta`) en `validar/joints.rs` (25 reglas). Las recetas `build_valve`, `build_air_valve`, `build_purge_valve`, `build_flange_adapter` y `build_dismantling_joint` dejan de declarar `pernos` y `empaques`, y `build_elbow`, `build_tee` y `build_reducer` sus `empaques` de boca; los `.despiece.json` de los pilotos pierden esas filas (la clave del horneado no lee el contrato, así que los `.glb` no cambian y no hubo que rehornear; los docstrings de los `.py` que aún las nombran no se tocaron para no cambiar la clave: se corrigen en el rehorneado de F24-25c). Pruebas en `redes-core/tests/despiece_uniones.rs` (válvula entre dos adaptadores: 4 uniones × 8 pernos una vez; sin catálogo «—»; PN 10 frente a PN 16; plan; ventosa; anillos; taladrado que falta); 9 mutaciones `union-*`. Decisiones menores: una línea se cuenta si su cantidad tiene fuente aunque falte parte de la especificación (diámetro o largo), que `pieza_sin_especificacion` nombra; el plan solo da el número de pernos; una válvula sin receta de bridas (reductora, etc.) aún no cuenta uniones; la pieza propia de ejemplo (`valvula_compuerta_ejemplo`) sigue declarando sus pernos «—». Sin captura todavía (`--scene validar --seleccion VL-111`). Sigue F24-25c; F25-07 ya puede empezar.

**Traspaso del 10/12 (F25-04 hecho).** Los ensambles ya se resuelven hasta las piezas base. Módulo `library_assembly` en `redes-core`:
- `resolve_assembly(fuentes, library, referencia, parámetros)` hace dos pasos. El primero (`graph.rs`) lee cada elemento una vez, en profundidad: resuelve sus referencias en las capas y detecta ciclos por la pila. También comprueba el nivel de cada componente (≤ el del padre), las uniones contra las conexiones del componente, la altura (≤ 6) y las instancias de debajo (≤ 10⁶, por cantidad y con aritmética saturada). Todo eso antes de armar nada.
- El segundo paso arma `AssemblyNode` por `(elemento, parámetros)`, compartidos con `Arc`, y comprueba cada parámetro contra lo que declara el componente (valores o rango con paso; nunca se ajusta).
- `Assembly::placed` aplana lo que se dibuja, en preorden y en el orden de los manifiestos. Da la subpieza `<parte>/<índice>` (índice corrido por parte, desde 1), la ruta (`route_text`: `valvula_2 1 › pernos_bonete 8`) y la `Transform` compuesta en `f64` (cuaternión `[x, y, z, w]` normalizado al leerlo).
- `UsedElement` lleva capa, versión exacta y huella (BLAKE3 de los bytes del manifiesto): es lo que F25-06 fijará.
- Módulo nuevo `library_ref` (`Layer`, `Version`, `VersionRequest`, `ElementRef`, `is_identity_part`), debajo de `library_element` y `library_layers`, que lo reexporta. `check_element` gana `component_problems`, que da `E_BIB_REFERENCIA` en `validar` e `importar` para lo que se ve sin abrir otro elemento: referencia mal formada, cantidad 0 o ≠ instancias, giro no unitario, unión a una parte que no existe o repetida.

CLI (`crates/redes-cli/src/assembly.rs`): `redes biblioteca resolver <ref> [--parametros p.json] [--sin-oficial]` y `redes biblioteca arbol <ref>`, sin proyecto y en solo lectura. Códigos nuevos: `E_BIB_REFERENCIA`, `E_BIB_CICLO` y `E_BIB_ENSAMBLE_GRANDE` (salida 1), con archivo y campo en `details`.

Pruebas: `library_assembly/tests.rs` con `MemoryStorage` (sala de 2 válvulas y 16 pernos idéntica en dos corridas, transformaciones compuestas, `@1` y sombreado, ciclo y autociclo, nivel mayor, mismo nivel admitido, parámetros fuera de valores, rango y paso, raíz con parámetros, referencia que no está, unión a conexión que no hay, 10⁶ y 10⁶ + 1 instancias directas y multiplicadas, cadena de 7 y de 8, elemento ya leído que se vuelve a medir donde cuelga, manifiesto roto o fuera de su carpeta), `library_element::tests::components_and_joins_are_checked_as_far_as_the_manifest_tells` y cinco pruebas nuevas en `redes-cli/tests/biblioteca_jerarquica.rs` con el binario real. 13 mutaciones; dos de F25-03 cambian de archivo a `library_ref.rs`.

Decisiones menores, apuntadas en docs/28 §6.6:
- el índice de la subpieza empieza en 1 y corre por parte sobre todo el árbol;
- un parámetro declarado que no se pide no es error;
- un ciclo de más de 7 elementos da `E_BIB_ENSAMBLE_GRANDE` antes que `E_BIB_CICLO`;
- `resolver` admite `@MAYOR` en la raíz;
- el elemento pedido no cuenta en las instancias resueltas.

Queda:
- que `validar --capa` resuelva los ensambles de la capa contra las demás (ciclos y niveles al importar): hoy solo lo hacen `resolver` y `arbol`;
- contar la tornillería de las uniones de un ensamble (F25-07, D113);
- colocar desde el plan con el código del nodo antepuesto a la subpieza (F25-05);
- fijar el árbol (F25-06);
- instanciar en la GPU (F25-10).

**Traspaso del 10/12 (F25-03 hecho).** La biblioteca ya tiene capas, versiones e índice. Módulo `library_layers` en `redes-core`:
- `LibraryRoots {official, company, user}` lo da quien llama; el núcleo no lee el entorno. La CLI (`crates/redes-cli/src/layers.rs`) lo arma con `user_library_root`, `company_library_root` y `official_library_root`: `REDES_BIBLIOTECA_USUARIO` o `%APPDATA%\Redes\biblioteca`, `REDES_BIBLIOTECA/elementos`, y `REDES_BIBLIOTECA_OFICIAL` o `biblioteca\` junto al programa. `--sin-oficial` la apaga.
- `Version` `MAYOR.MENOR` (sin ceros a la izquierda, orden numérico), `VersionRequest` exacta o mayor, `ElementRef` `[capa/]familia/nombre@versión`.
- `LayerIndex` usa `indice.json` (`redes.biblioteca.indice/1`) solo si nombra exactamente las carpetas; si no, recorre la capa y avisa `W_BIB_INDICE_DESACTUALIZADO`. Tiene mapas por `(id, versión)` y `(familia_redes, subtipo)`. `Library::resolve` busca con capa o por cercanía, avisa `W_ELEMENTO_SOMBREADO` y comprueba la huella del manifiesto al usarlo.
- `import_element` valida con `check_element` antes de copiar (la capa queda intacta si falla), toma el cerrojo de `indice.json`, rechaza tocar una versión publicada (`E_BIB_VERSION_PUBLICADA`; la misma con los mismos archivos da `ya_estaba`), copia con el `elemento.json` el último y anota el índice.
- `check_layer` y `write_index` dan `validar --capa [--indexar]`.
- `MemoryStorage` implementa `Fuentes`: una capa escrita y releída sin disco.

CLI: `biblioteca importar --elemento <carpeta> --capa usuario|empresa`, `biblioteca lista --capa oficial|empresa|usuario|todas --nivel N --versiones --sin-oficial` (sin esas opciones, `lista` sigue como antes) y `biblioteca validar --capa <raíz> [--indexar]`. Códigos nuevos: `E_BIB_VERSION_PUBLICADA` (salida 5), `E_BIB_CAPA` (salida 2), `W_ELEMENTO_SOMBREADO`, `W_BIB_INDICE_DESACTUALIZADO` y `W_BIB_ELEMENTO_ILEGIBLE`.

Pruebas: `library_layers/tests.rs` con `MemoryStorage` (usuario sombrea oficial, capa apagada, índice viejo con el mismo resultado, huella editada, ruta del índice fuera de sitio, mayor y menor, importar, rechazado intacto, versión publicada) y `redes-cli/tests/biblioteca_jerarquica.rs` con el binario real, cuatro `importar` a la vez a la misma capa incluidos. Las pruebas de la CLI fijan las tres variables y quitan `APPDATA`: ninguna toca el perfil real. 12 mutaciones.

Decisiones menores, apuntadas en docs/28 §6.5: `REDES_BIBLIOTECA_OFICIAL`; huella del índice = BLAKE3 de los bytes del manifiesto; reimportar lo mismo no es error; `lista` cambia de modo solo con las opciones nuevas.

Queda:
- comparar una menor con la anterior (D140);
- `--estricto` (F25-12);
- `E_BIB_REFERENCIA` con su campo y la resolución de ensambles (F25-04);
- el panel Bibliotecas de la app (F25-14).

**Traspaso del 10/12 (F25-02 hecho).** El validador de un elemento ya no se fía del elemento. El puerto `sources::Fuentes` gana `list_files` y `canonical`:
- `FuentesDisco` recorre la carpeta sin seguir enlaces ni uniones y resuelve con `std::fs::canonicalize`.
- `FuentesMemoria` admite `with_link` para las pruebas.
- Por omisión los dos métodos dan `E_INTERNO`.

El submódulo `library_element/folder.rs` hace tres cosas:
- Recorre la carpeta: un enlace que sale da `E_BIB_RUTA_FUERA`, un archivo fuera de la lista blanca da `E_BIB_ARCHIVO_NO_ADMITIDO` y más de 256 MB da `E_BIB_ELEMENTO_GRANDE`.
- Confina `elemento.json`, `modelo`, `modelo_simple` y `origen.fuente`, por su forma (absoluta, unidad, UNC, `..`, `:`) y por su ruta canónica.
- Lee el manifiesto (8 MB) y el `.glb` (64 MB) con `take`: nunca entero si pasa del tope.

En `biblioteca.rs`:
- `mesh_objects_within` con `MeshReadLimits`: 2 millones de triángulos y 128 MB de accesores, contando cada repetición. `mesh_objects` sigue sin límites.
- La cola de nodos no pasa de 10 000: un nodo que se listaba un millón de veces como hijo llenaba la memoria.
- Los vértices que una matriz lleva al infinito no se miden.
- El soldador suma con saturación. Un vértice a 1e30 m desbordaba en debug: era un pánico real, y lo encontró el fuzz de la prueba.

Pruebas:
- En `library_element/tests.rs`: rutas, enlaces, extensiones, topes en el borde, JSON anidado, `.glb` que repite una malla o relee un accesor, nodo que se lista a sí mismo, truncados y mutados al azar, y una prueba que vigila que el validador no nombre `std::process`.
- En `sources.rs`: unión real con `mklink /J`.
- En `redes-cli/tests/biblioteca_jerarquica.rs`, con el binario real, las fixtures versionadas de `tests/fixtures/elemento_hostil/` (`rutas_fuera.json`, `instalar.bat`, `fuente/receta.py`, que deja `EJECUTADO.txt` si alguien lo corre). Cada caso sale ≠ 0 y deja la capa intacta.

Decisiones menores, apuntadas en docs/28 §7:
- tope del manifiesto en 8 MB;
- un enlace que no sale de la carpeta se admite;
- un enlace a carpeta cuenta como archivo sin extensión;
- un enlace que sale da solo `E_BIB_RUTA_FUERA`, sin el aviso de extensión.

Queda para F25-03:
- `importar --elemento` debe reusar `check_element` antes de copiar;
- la profundidad y las instancias del árbol (`E_BIB_ENSAMBLE_GRANDE`) son de F25-04.

**Traspaso del 10/12 (F25-01 hecho).** Primer ticket de la biblioteca jerárquica: módulo `library_element` en `redes-core` (contrato `redes.biblioteca/1` y `check_element`, que lee por `Fuentes` y no escribe) y `redes biblioteca validar --elemento <carpeta>` (`crates/redes-cli/src/element_check.rs`). Comprueba esquema, campos obligatorios y ajenos (con archivo y campo en `details`), `id`/`version` iguales a la carpeta `<familia>/<nombre>/<MAYOR.MENOR>`, nivel 0–3 (nivel 0 sin `componentes`), `familia_redes` por `Family::of`, licencia, autor, origen, ficha (sin fuente o sin cita → `W_DESPIECE_INVALIDO`; dibujo con `se_cuenta` → `W_DESPIECE_CANTIDAD`), parámetros, conexiones (`E_BIB_CONEXION`; a más de 1 cm fuera de la caja del `.glb` → `E_BIB_UNIDADES`), despiece con las reglas de `user_piece` (partidas en `rows_problems` y `parts_problems`; la `parte` de un componente puede dibujarse) y triángulos declarados = medidos (`MeshObject` gana `triangles` y `bounds`), con `W_BIB_TRIANGULOS` sobre 20 000 / 60 000 / 300 000 (D143). El `biblioteca.json` del proyecto pasa a `redes.biblioteca.proyecto/1` (D135, `PROJECT_LIBRARY_SCHEMA`, comparación exacta; sin conversión). Pruebas: `library_element/tests.rs`, `biblioteca::tests::the_project_manifest_is_read_only_under_its_own_schema` y `redes-cli/tests/biblioteca_jerarquica.rs` con el binario real. Decisiones menores (apuntadas en docs/28): triángulos distintos de los medidos es error; las conexiones no se exigen ni se prohíben por nivel; `descripcion` de una fila del elemento puede faltar en el JSON y da `W_DESPIECE_INVALIDO` (no rechaza); `medir_del_modelo` se lee y no se usa hasta F25-08; `componentes` y `uniones` solo se leen (F25-04). Las rutas que nombra el manifiesto se leen sin confinar: lo cierra F25-02, el siguiente.

**Traspaso del 10/12 (F25, decisiones, solo documentos).** El usuario respondió «sí a todo» a A38–A46 con la recomendación: quedan como D135 (esquemas `redes.biblioteca/1` y `redes.biblioteca.proyecto/1`), D136 (`op` `asignar_elemento` en lugar de `asignar_modelo`, `redes biblioteca fijar`), D137 (condición de v1: F25-01…F25-07, F25-12 y F25-21), D138 (guiones solo de la oficial por omisión, `--confiar-capa`, nunca desde la app), D139 (catálogo o norma del usuario → plan → base oficial → «—»), D140 (`MAYOR.MENOR`), D141 (CC-BY-4.0 en la oficial), D142 (`%APPDATA%\Redes\biblioteca` o `REDES_BIBLIOTECA_USUARIO`, `--sin-oficial`) y D143 (topes 20 000 / 60 000 / 300 000 con aviso); docs/28, el ADR 0001 y F25 de docs/18 citan las D# y ningún ticket F25 queda bloqueado por una A#. Siguen F25-01 y F25-02.

**Traspaso del 10/12 (F25, solo documentos).** Entrevista de tres rondas con el usuario sobre la biblioteca como «pieza central» del producto («sí a todo»): P1–P22 quedan como D127–D134 en docs/22 (una biblioteca de elementos `redes.biblioteca/1` en cinco niveles, de Blender o SolidCraft, que Redes solo lee; referencias en lugar de copias de malla; tres capas oficial, empresa y usuario con versiones fijas y el árbol resuelto fijado en el proyecto; colocación desde el plan con respaldo; conteo `--grupo nivel` y medido del modelo; LOD derivado; base oficial v1 con las 36 recetas, la válvula del piloto SolidCraft y un floculador de nivel 3). Spec en [docs/28](28-biblioteca-jerarquica.md), primer ADR en `docs/adr/0001-biblioteca-jerarquica.md` (no había GLOSSARY.md: los términos van en docs/28 §3). Fase F25 nueva en docs/18 (23 tickets, 48 días), en paralelo con F23 y F24 y antes de F22 y F16; absorbe F24-31, F24-32 y F24-33 y enlaza F24-25b, F24-25c y F24-27. Filas «ticket» en docs/02 §8 y §16. Abiertas para el usuario: A38 (nombres de esquema; el `biblioteca.json` del proyecto ya usa `redes.biblioteca/1`), A39 (`op` `asignar_elemento` en lugar de `asignar_modelo`), A40 (qué parte de F25 es condición de v1), A41 (ejecutar guiones de capas que no son la oficial), A42 (precedencia de la pernería frente a D116), A43 (formato de versión), A44 (licencia de la oficial), A45 (ruta de la capa de usuario y apagar la oficial), A46 (topes de triángulos). Primeros tickets: F25-01 (tras A38) y F25-02, que no tocan archivos de F24. Sin código todavía.

**Traspaso del 10/12 (F24-02).** Luz por píxel y tono en el pase 3D (R1, R8): las piezas se alumbran en el fragmento con la normal interpolada (hemisferio cielo/suelo, el sol del terreno y brillo Blinn-Phong; `piece_light`), con el ojo de la cámara en el uniforme (`SceneView`), y un tono con rodilla en 0,6 (`tone`) que comparten piezas, terreno y otras superficies; lo de bajo la rodilla sigue igual que el pintor. La luz del rediseño no cambia. Prueba `the_pieces_are_lit_per_pixel_on_the_interpolated_normal`, 4 mutaciones. Banco sin diferencia medible (docs/21 §4.38). Capturas antes y después en `out\f24-02\` (VL-111 a 2 m, PZ-403 sin terreno, iso de la cadena), pendientes de aprobar. Sigue F24-03 (material); el brillo apenas se ve hasta que el material dé metal y rugosidad.

**Traspaso del 09/12 (F24-01).** Recetas suaves: tubo, pozo, accesorios en línea, hidrante y lo redondo del tanque se sombrean suaves alrededor de su eje con los anillos de esquina vivos (`redes_mallas.RoundShell` y `shade_round`; solo banderas de sombreado, `.glb` idéntico byte a byte entre dos horneados). Rehorneados los pilotos de pozo, tubo, accesorios, la purga y los tanques de la cadena y el codo compartido. Capturas antes y después en `out\f24-01\` (VL-111 a 2 m, PZ-403 con y sin terreno, AX-001), pendientes de aprobar. Queda F24-01b (alcantarilla vial, tapa del pozo y cámaras de captación aún facetadas).

**F24-25a hecho (09/12, catálogo de bridas, pernos y juntas, D106, D116).** `redes.catalogo/1` admite, opcionales, la forma de la junta por fila de tubo (`insercion`, `campana`, `anillo`) y una lista `bridas` por DN y taladrado (`numero_pernos`, `diametro_pernos`, `largo_pernos`, `tuercas_por_perno`, `arandelas_por_perno`, `circulo_pernos`, `diametro_agujeros`, `diametro_brida`, `empaque`, `cara_a_cara`), cada dato `{valor, unidad, referencia}` con `material` opcional. `importar catalogo` los valida sin rellenar: sin valor, sin unidad, en otra unidad o sin referencia → `E_FMT_CAMPO` con fila y clave; ≤ 0 o un conteo no entero → `E_CATALOGO_VALOR`; brida repetida → `E_CATALOGO_DUPLICADO`; sin los campos el catálogo sigue valiendo. La norma de bridas del usuario es otro archivo de catálogo con solo `bridas` (`Catalogue::is_flange_table`): queda junto al de la línea sin reemplazarlo y ningún tubo ni accesorio se busca en ella; Redes no trae ninguna tabla. `catalogue::flange_entry` y `Entry::datum` dan cada valor como `Dato` con su fuente: es lo que leerá F24-25b para contar la tornillería por unión. Skill `redes-catalogo` al día (contrato §2.1 y §3.1, con un ejemplo de forma que la prueba de la CLI importa; `fichas.md`; `SKILL.md`). Pruebas en `redes-core/tests/catalogo.rs` (brida DN 150 PN 10 → 8 pernos con su referencia).

**F23-01 hecho (09/12, cota de implantación en el plan, D96 a).** La importación del plan lee de `datos` de un nodo `cota_implantacion` y `margen_implantacion` (m) y `talud_corte` y `talud_relleno` (H/V), cada una `Dato` con su fuente y sin convertir: otra unidad, un margen negativo o un talud ≤ 0 rechazan todo el plan con `E_FMT_CAMPO`, nombrando el nodo y la clave; en un tramo se descartan con aviso. La tabla de las cuatro claves vive en `redes_core::implantation` (la usarán F23-02…F23-06). El `.redes` no cambia de versión: el dato viaja en `datos` y en `REDES_INFO`, y vuelve igual del DXF sin cambios para `proyecto diff`; el inspector lo muestra con su fuente (`api::inspector::imported_data`). Skill de ingesta al día (`plan.md` §2.6 y §4, `dxf-civil3d.md`, `tablas.md`, `topografia.md`, `SKILL.md` §Preguntar). Pruebas en `redes-core/tests/ingesta.rs` (`implantation*`) y `implantation::tests`; 4 mutaciones `implantacion-*`. Sigue F23-05.

**Traspaso del 09/12 (F23, F24, decisiones; solo documentos).** El usuario aprobó A11–A24 tal como se proponían (D98–D111) y dio la dirección «gemelo digital, hasta el perno pequeño» (D112), precisada con A25–A32 de Fable (D113–D120): la tornillería es de la unión y se cuenta una vez con fuente o «—», las subpiezas son partes `<código>/<parte>/<índice>` sin `Comando` nuevo, se detectan en la vista, el inspector, la CLI y `validar`. F23 queda sin bloqueos. Fase F24 nueva en docs/18 (31 tickets, ≈ 67 días; F24-25 sube a P0 y se parte en 25a/25b/25c, más F24-27 selección e inspector, F24-28 banco de 10⁵ pernos y F24-29 vitrina E), en paralelo con F23 y antes de F22 y F16; filas en docs/02. Primeros seis tickets: F24-01, F23-01 y F24-25a en paralelo; luego F24-03 con F24-25c (misma tanda de rehorneado), F23-07 y F24-25b. Sin código todavía.

**Traspaso del 09/12 (F23, solo documentos).** El usuario decidió D96 (cota de implantación en el plan y explanación dibujada, o la discrepancia si falta) y D97 (modo Recorrido en vuelo por rutas de la topología, `redes recorrido`). Spec en [docs/26](26-implantacion-y-recorrido.md), fase F23 en docs/18 (12 tickets, 23,5 días) tras lo que está en curso de F18, F19 y F21; filas «ticket» en docs/02. A11–A16 decididas después el mismo día (D98–D103). Sin código todavía.

**Traspaso del 06/12 (noche).** `main` = 11509b7, **sin subir** (`origin/main` = b11a5c1 del 04/12;
nada se sube sin «sube»). `cargo test --workspace` en verde: 1118 pruebas, 64 binarios (tras
F15-14e; `main` con F15-05 y F15-14f verificado aparte con los fuentes tocados: 1114). `mutar.ps1
-Comprobar`: 515 patrones aplican. **Falta la pasada completa de mutación del bloque F15** (≈ 60
mutaciones de archivos tocados por F15-14d no se corrieron con `-Solo`): correrla, o dejar que la
haga el CI al subir.

Hecho el 06/12 (todo en `main`), F15:
- Canal único de cambios cerrado: F15-14a (Comando, Efecto, Sesion), 14b (CLI, un solo guardado,
  D50), 14c (la app por su `Sesion`, D53), 14d (importaciones con el puerto `Fuentes` y la huella en
  el journal, D55), 14e (`asignar_modelo` y `asignar_piezas_horneadas` por el canal; el anclaje solo
  cambia el dibujo, D46 P1; D57), 14f (`redes aplicar --comandos lote.json`, D58).
- Fachada `api` (F15-13a–c, D48), sin `unreachable!` (F15-10b), densidad del catálogo (F15-11c,
  D51), familias como datos en `familias.json` (F15-03, 03b, D52), `mutar.ps1` en UTF-8 con
  `-Comprobar` (F15-03c), claves de familia en una sola tabla `Family` (F15-04, D56), funciones
  ≤ 150 líneas salvo 4 en lista que solo encoge (F15-05 parcial), `redes esquema` al día (F15-16).
- Idiomas: D54 (app y mensajes en inglés y portugués; órdenes y códigos en español), fase F22
  antes de la v1.
- Ratificadas por el usuario el 06/12: D48–D56. **Ratificadas por el usuario el 07/12: D57 (F15-14e) y D58
  (F15-14f)**; conviene ratificarlas juntas, porque fijan desde dónde se leen las rutas relativas
  (`biblioteca` desde la carpeta del proyecto en la orden suelta y desde la del lote en un lote; el
  journal guarda la misma cadena).

Lección de orquestación (06/12): con agentes en paralelo cada worktree compila con su propio
`target/` (con uno compartido, cargo reutiliza el `redes-core` de otro worktree, porque el hash de la
ruta es relativo al workspace) y lo borra al terminar; antes de la verificación final se tocan los
fuentes de `crates/`. Los worktrees nacen del commit subido, no de `main`: el primer paso de cada
agente es `git rebase main`.

Por dónde seguir:

1. D60–D64 ratificadas por el usuario el 07/12; F15-11d cerrada (la pieza de respaldo no pesa: decisión del usuario, opción a). Subido el 07/12 con la mutación completa del bloque en los 4 trozos del CI.
2. Lo que queda de F15: F15-13d (cerrar módulos a pub(crate)) y F15-02 (encapsular el agregado Project); hechas el 07/12 F15-05b, F15-15b, F15-08b y F15-11d. A medias en worktrees al cortar el 07/12: F18-08 (commit 977dc67 sin revisar) y F18-03c–f (sin commit); F18-04 cerrado. Con 3 agentes en paralelo,
   repartir por archivos: 05b toca la CLI y la ingesta; 13d y 02 tocan casi todo el núcleo (mejor
   solos y al final).
3. Capturas aprobadas por el usuario el 09/12: `out/rd-i2/`, `out/rd-i3-i5-i7/`, `out/rd-i8-m5-f15-11b/`,
   `out/rd-m7/`, `out/f15-09/`, `out/rd-i7b-i7c-m10/`, `out/f15-14c/`, `out/f15-14e/`, `out/f15-11d/`, `out/f18-03/`, `out/f18-05/`, `out/f18-04/` (sus LEEME dicen
   «aprobado por el usuario el 09/12»; en `f15-14e` decidir si el pozo piloto necesita anclas genéricas
   `entrada`/`salida`).
4. Seguimientos: RD-I7d, RD-I7e; `W_GLB_PESADO` aún recomienda `--gpu3d`; los avisos
   `W_TOPO_*` no llegan a los diagnósticos de un lote; pruebas inestables con la máquina cargada
   (`banco_20k_tramos_dentro_del_umbral`, `concurrent_publishers_keep_each_others_pieces`,
   `rendimiento`). Salió de la lista `session::batch::tests::a_batch_applies_every_command_each_in_its_journal_entry`
   (07/12): comparaba los nodos del lote con los de sus comandos uno a uno, y las observaciones llevaban
   la hora de pared al segundo (`fecha_utc`, `cerrada_utc`; antes de F15-08b la leía el núcleo); con
   la máquina cargada un segundo pasaba entre las dos corridas. Reproducido con un reloj de pared y
   1,1 s entre las corridas; la prueba da a las dos la misma hora fija y comprueba que se sellan.
5. Después de F15: F18 → F19 → F22 → F16 (docs/18 §Orden de fases vigente).
   F18-03 (inspector completo) se hizo por adelantado el 07/12: todos los atributos de la familia con
   unidad y fuente, longitudes del tramo con su origen y la declarada al lado, filas en
   `api::inspector` para el inspector flotante de F18-17; cierra también F21-13. **D63 pendiente de
   ratificar** (la fuente de un atributo es la entrega de red, la única que haya). La regla `longitud` de
   `redes validar` ya lee `datos.longitud_origen`, la clave que escribe la skill de ingesta (F18-03b,
   07/12).
   F18-05 (teclado y capturas con selección) hecho el 07/12: las flechas giran la vista (← → 15°,
   ↑ ↓ 5°) y el aviso de Foco lo dice con la misma constante; `--seleccion <código>` selecciona un
   nodo o tramo en cualquier escena (después de ella) y un código que no existe corta con salida 2
   sin captura. Sin decisión nueva.
   F18-22 (vista de revisión al seleccionar, pedido del usuario el 08/12) hecho el 08/12: **Foco**
   (botón o tecla `F`) y `--seleccion` ponen la cámara en la vista de revisión del objeto (nodo o
   unidad de cerca en isométrica con sus tramos; tramo entero desde detrás de su primer extremo,
   con grosor); el clic solo selecciona. La distancia es la menor que deja todo en el lienzo, siempre
   finita: cierra RD-M5c («d inf m» de la escena `fuente`). Si «Obras visibles» está en «no», el foco
   la pasa a «selección» para ver lo enterrado. **D69 ratificada por el usuario el 08/12**; capturas en
   `out/f18-22/` aprobadas por el usuario el 09/12. F18-22b lo enterrado de agua y las
   etiquetas (abajo).
   F18-01 y F18-21 (buscar y filtrar) hechos el 08/12: `Ctrl K` o el campo **Buscar** del panel
   izquierdo abren un `Combobox` de rune-kit (ahora dependencia de la app) por código, familia y red;
   elegir selecciona y encuadra con la vista de revisión de F18-22. El panel **Filtro** (estado de
   revisión y familia) oculta lo demás en el pintor y en la GPU (`api::escena::ReviewFilter` dentro de
   `Layers`), la leyenda lo dice y un clic no elige lo oculto; chip **Nodos**; `--filtro-estado` y
   `--filtro-familia` en las capturas, la búsqueda con `--script`. **D74 ratificada por el usuario el 08/12**
   (ocultar y no atenuar); capturas en `out/f18-21/` aprobadas por el usuario el 09/12. El campo se muda a la
   barra lateral con F18-14.
   F18-22b (08/12): la vista de revisión de un nodo sube la elevación desde 30° lo justo para ver lo
   enterrado por la ventana de obras (en la GPU el borde de la zanja tapaba la válvula VL-103 y su
   tubo, y el colector que llega a PZ-302), encuadra la pieza tal como se dibuja con su tapa y los
   tramos cercanos, y la etiqueta del objeto seleccionado (también la de un tramo, sobre su eje)
   siempre se dibuja. D69 (g) ratificada por el usuario el 09/12; capturas en `out/f18-22b/` pendientes del
   consejo. Sale F18-22c: la etiqueta de CL-302 cae sobre el terreno, lejos del tubo visible.
   F18-04b (08/12): `--corte-tramo` encuadra de cerca el último extremo del tramo cortado (CL-302:
   PZ-302 a 14 m, antes el tramo entero a 136 m), desde el lado del corte.
   F18-21b (08/12): activar un filtro (o **Encuadrar** con filtro) encuadra lo que deja a la vista y
   lo nombra aunque esté lejos. D74 (f) ratificada por el usuario el 09/12. Sale F18-21d: a 1,7 km lo filtrado es
   un punto y las etiquetas del borde se cortan.
   F18-21c (08/12): tras elegir en la búsqueda el teclado vuelve a la vista (flechas y `F`); D74 (g).
   F18-22c, F18-21d, F18-02e y F18-22d (09/12): la etiqueta de un tramo seleccionado va sobre el
   tubo que no tapan sus pozos (CL-302 ya no cae en el terreno delante de PZ-301); con un filtro, lo
   lejano es un rombo de 7 px en su tinte también sobre el pase 3D, y toda etiqueta de objeto queda
   dentro del lienzo (a la izquierda del objeto junto al borde derecho); la tarjeta del acta parte la
   ruta en los separadores y nunca el nombre del archivo; la fixture de RD-M9 cae en la franja libre
   de la demo catálogo con su terreno (CR-01 estaba dentro de TQ-001 en la copia de las capturas; los
   cabezales delgados son su espesor declarado de 0,30 m, no un error). Sin decisión nueva; capturas
   en `out/f18-vista-2/` aprobadas por el usuario el 09/12.
   F18-03d (07/12): una cota se escribe igual en todo el inspector, al milímetro (`3028.570 m`,
   `api::inspector::elevation`); los demás números, como se declararon. **D65 ratificada el 08/12**.
   F18-03e (07/12): las etiquetas de `familias.json` llevan sus tildes («Número entradas», «Tipo
   válvula»); las claves no cambian y una prueba vigila las 27 palabras que se escribían sin tilde.
   F18-03f (07/12): el pozo de la cadena demo declara `espesor_pared` como atributo (antes `Dato`), así
   que ya no da nota de dibujo; los tramos y las unidades de planta siguen con datos de demo que su
   familia lista como atributo (F18-03g, por decidir).
   F18-03g (08/12, decidido por el usuario): los tramos y las 21 estructuras y unidades de planta de la
   cadena demo declaran sus 87 valores de diseño (paredes, losas, muros, medidas, fila Parshall) como
   atributos de su familia en la unidad del registro; la cadena ya no lleva ningún `Dato` y las recetas
   hornean igual; `demo/cadena-completa.redes` regenerado.
   F18-03h (08/12): «Datos importados» escribe cada `Dato` como los atributos (filas del núcleo,
   `api::inspector::imported_data`): la cota al milímetro y los demás números como se declararon; la
   regla de los números pasa de tres decimales a «sin ceros de sobra, al micrómetro», así que la pared
   de 0,0367 m sale completa también en «Atributos». **D72 ratificada por el usuario el 08/12**.
   F18-03c (07/12): los colectores de la cadena demo declaran la solera de sus extremos (primera y
   última Z del trazado), y la fuente de la «referencia de Z» va en su propia línea; capturas en
   `out/f18-03/despues-2/` aprobadas por el usuario el 09/12.
   F18-04 (corte orientable y exageración vertical) hecho el 07/12: el corte es un plano vertical
   (`api::escena::SectionPlane`, módulo `section_plane`) a lo largo del tramo seleccionado, a través
   del E local por un nodo o por el objetivo, que quita el lado de la cámara; **Girar corte** (15°),
   `Alt + rueda` y `Shift + rueda` lo giran y lo desplazan; **Vertical ×N** pasa por ×1, ×2, ×5 y ×10
   (solo el dibujo; las cotas mostradas son las declaradas); `--corte-tramo`, `--corte-angulo` y
   `--exageracion` en las capturas. **D66 ratificada el 08/12**; capturas en `out/f18-04/`,
   aprobadas por el usuario el 09/12.
6. Al cerrar cada jornada, poner al día docs/02.


```powershell
cargo test --workspace                       # 1118 pruebas
powershell -File scripts/mutar.ps1           # ≈ 440 mutaciones (≈ 6 h en serie); por ticket, -Solo <nombre>
powershell -File scripts/mutar.ps1 -Parte 1 -Partes 4   # un trozo, como el CI
powershell -File scripts/mutar.ps1 -Comprobar # segundos: ¿aplican todos los patrones? (sin compilar)
powershell -File scripts/empaquetar.ps1      # zip portable
gh run list --limit 3                        # CI
```

El proxy decimado (F6-05) está hecho: sin pase 3D, el pintor dibuja la silueta del modelo con
`modelos::proxy(malla, paso)` (rejilla de 5 cm); si el `.glb` no está en disco queda la pieza
paramétrica.

## Deuda conocida

- `redes-cli/src/main.rs` declara todos los comandos y aún implementa algunos (`importar`, `biblioteca`, `esquema`, `objeto`); los demás viven en su módulo (`hornear`, `validar`, `perfil`, `acta`, `diff`, `reimportar`, `superficie`, `exportar`, `cantidades`, `vista`, `crear`…) y `run()` solo despacha y guarda (F15-05b).
- El índice de `Project` detecta altas y vectores cambiados de tamaño, pero no reescribir un objeto
  en su sitio (cambiarle id, código o extremos): quien lo haga debe llamar a `reindexar()` hasta que
  F15-02 cierre los campos públicos.
- El `journal` no guarda identidad (decisión D2); si algún día se pide, es un campo opcional más.
- El `.glb` del catálogo y de la ciudad incluyen el terreno: las cifras de triángulos de `docs/21`
  lo tienen en cuenta.
