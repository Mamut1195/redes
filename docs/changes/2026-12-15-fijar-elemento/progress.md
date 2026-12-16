# Progreso: Cambiar el elemento o la versión de un nodo (F25-06)

Rama de integración: `cambio/fijar-elemento`
Estación actual: revisar, arreglo de la ronda 2 (B1–B5 y observaciones 1–3) construido
Siguiente paso: ronda de cierre de revisar con un revisor nuevo sobre verify.md y el diff del arreglo · lanza: agente · puerta pendiente: ninguna hasta la 3
Ronda de revisión: 1

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido | cambio/fijar-elemento | este commit: `library_pin::pin_on_request` + `resolve_assembly_for_uses`; 6 pruebas nuevas en `library_pin::tests` (CA-07, CA-09, un armado por referencia), las de F25-05 sin tocar en verde; `mutar.ps1 -Solo` 12/12 detectadas (7 nuevas `fijar-*` + 5 de `library_pin`/`library_assembly`); `check.ps1` VERDE |
| 02 | construido | cambio/fijar-elemento | este commit: `Comando::AsignarElemento` + fila de `COMMAND_SPECS` (18 `op` hasta el 06); rama `session::element` del canal con las capas de quien llama; `Efecto` gana `referencia` y `huella`; 9 pruebas en `library_pin::tests::assign_element` (CA-01, CA-05, CA-06, CA-07/08, CA-11, CA-12, sin capas, nodo sin elemento, journal con la referencia completa); golden de `esquema`: fila del `op` + descripciones de `E_BIB_REFERENCIA` y `E_BIB_VERSION_PUBLICADA` con `fijar`; `mutar.ps1 -Solo` 9/9 detectadas; `check.ps1` VERDE |
| 03 | construido | cambio/fijar-elemento | este commit: `undo::Change` guarda los árboles fijados que cambian (solo esos, con su memoria estimada); `Sesion::aplicar_con_bibliotecas`, y un comando que no cambia nada no deja paso; `Storage` gana `folders` y `remove_folder`; `project_io::unused_copies` borra tras escribir el `.redes` las carpetas de `biblioteca/elementos/` que no cita el proyecto, ni el rescate ni otro `.redes` de la carpeta (ilegible → ninguna), y su fallo es error que dice que el `.redes` se guardó; 11 pruebas en `assign_element::undo_and_save` (CA-02, CA-11, CA-12, CA-13, DAT, FIA) y 2 de `storage`; `tests/undo.rs` pasa a `asignar_elemento` con la capa oficial; `propiedades_proyecto` con casos del `op` (CA-17); `mutar.ps1 -Solo` 10/10 detectadas; `check.ps1` VERDE |
| 04 | construido | cambio/fijar-elemento | este commit: orden `redes biblioteca fijar --elemento <ref> (--codigo C… \| --familia F [--subtipo S]) [--sin-oficial]` (`redes-cli/src/fijar.rs`) por `api::aplicar_con_bibliotecas` y el único `save` de `run` bajo el cerrojo; sobre `biblioteca.fijar` con `aplicados`, `codigos`, `referencia`, `huella`, `revision`, `guardado`; `library_layers::library_roots(RootsFromEnvironment)` arma las capas (la CLI solo lee el entorno; la app la usará en el 05); un rechazo del elemento nombra los nodos pedidos (`pin_on_request`); `aplicar --comandos` sin cambios (el `op` ya entraba); 15 pruebas con el binario real en `tests/fijar_elemento.rs` (CA-01, 04, 05, 06, 07, 08, 09, 11, 13, 14, SEG, UX, `--sin-oficial`, esquema) y 2 del núcleo; golden de `esquema`: solo la orden `biblioteca fijar` (+31 líneas); docs/04 §5.7 y §5.3.2; `mutar.ps1 -Solo` 7/7 nuevas detectadas y `cli-sin-cerrojo-hornea-y-poda` reapuntada; `check.ps1` VERDE |
| 05 | construido | cambio/fijar-elemento | este commit: selector «Elemento» del inspector (`redes-app/src/element_picker.rs`): capas armadas al arrancar con `library_roots` y las variables de la CLI, leídas la primera vez que se abre el selector (D-1 (a)), elementos de la familia del nodo con sus versiones de la capa más cercana y la fijada «(actual)»; elegir aplica `asignar_elemento` por `Sesion::aplicar_con_bibliotecas` (referencia con capa) y `Ctrl Z`/`Ctrl Y` lo deshacen y rehacen; estados sin capas (o capas vacías) con la pista, capa ilegible con su motivo, sin elementos de la familia, rechazo en la barra de estado y bajo la lista; el historial del inspector nombra «Elemento fijado»; las piezas se redibujan tras elegir, deshacer y guardar; CA-02 en `cli_equals_app.rs` (selector igual a `biblioteca fijar`, deshacer da el mismo `.redes`) y 11 pruebas en `element_picker/tests.rs` (CA-13, CA-16, FIA, D-1 (a)); capturas en `out/f25-06/`; docs/04 §5.7; `mutar.ps1 -Solo` 10/10 detectadas; `check.ps1` VERDE |
| 05b | construido | cambio/fijar-elemento | este commit: arreglo del hallazgo DAT-01; `History::cited_copies` da las huellas de todos los árboles fijados que un paso de deshacer o rehacer puede devolver (`UndoCopies` en `pinned_element`), `project_io::save_if_unchanged_keeping` (`api::guardar_si_no_cambio_conservando`) las conserva al borrar copias, y la app las pide al guardar (`Saver::request_keeping`); la CLI y todo guardado sin historial no cambian; 2 pruebas en `undo_and_save` (`dat01_*`), `element_picker::tests::dat_01_*` y la variante de CA-02 con guardado en medio en `cli_equals_app.rs`, en rojo antes del arreglo; 5 mutaciones nuevas y `copias-antes-del-redes`/`app-base-fija` reapuntadas |
| 06 | construido | cambio/fijar-elemento | este commit: sale `Comando::AsignarModelo`, su fila de `COMMAND_SPECS` (17 `op` otra vez, `aplicar.rs` igual que `main`) y su rama de `session/presentation.rs` (queda solo `asignar_piezas_horneadas`, con la comprobación SEG-02); sale `Efecto.conservados_por_otra_fuente`; sale `biblioteca::aplicar_a` y sus dos pruebas; `redes biblioteca aplicar` oculta y siempre `E_ARG_INVALID` con la pista de `fijar` (`aplicar_modelo.rs` borrado; sus ayudantes de ruta pasan a `hornear.rs`); sale el selector «Modelos de la biblioteca» de la app; `SCHEMA_VERSION = 11` y `demo/*.redes` regenerados con `redes proyecto …`; opción (a) del bloqueo: el árbol fijado guarda en su `ficha` las filas del despiece del elemento raíz (`despiece`) o por qué no cuenta (`sin_despiece`, sin rutas de la capa) y `breakdown::object_breakdown` las cuenta con fuente y densidad (D51); `biblioteca importar --glb --capa` no copia un despiece que no está en metros o no es `redes.despiece/1` (aviso `W_DESPIECE_INVALIDO`); pruebas CA-15, CA-18, CA-19 en `fijar_elemento.rs` (rojas antes), `pieza_propia.rs` por `importar --capa usuario` + `fijar`, pista de `hornear` en `hornear.rs`; golden de `esquema`: el diff contra `main` es solo CA-15, CA-19 y las dos descripciones de la puerta 2; `mutar.ps1`: 8 retiradas, 7 reapuntadas, 8 nuevas, `-Solo` sin sobrevivientes y `-Comprobar` en orden; `check.ps1` VERDE |
| 07 | construido | cambio/fijar-elemento | este commit: `library_pin::altered_elements` (submódulo `library_pin/altered.rs`) compara la huella de cada elemento de cada árbol fijado con la que anota el índice de su capa (`library_layers::IndexedFingerprints`: lee solo `indice.json`, una vez por capa, y busca sin abrir el manifiesto del elemento; no recorre la capa) y da `W_ELEMENTO_ALTERADO` (en `WARNING_CODES` de `library_pin`) con referencia, nodos y las dos huellas, sin la raíz de la capa; la CLI lo llama en `run` tras abrir y antes de despachar, con las capas de la orden (`--sin-oficial` de `importar plan` y `fijar`), y lo pone en `diagnostics`/`warnings` con `details`; 8 pruebas del núcleo en `library_pin::tests::altered` (CA-10 raíz y elemento de nivel inferior, misma huella, sin índice/ilegible, referencia que la capa ya no tiene, carpeta que ya no está, sin capas o sin árboles no lee nada, solo la capa de la referencia) y 5 con el binario en `fijar_elemento.rs` (CA-10 en `cantidades`/`validar`/`proyecto info` con reindexado, CA-03 con `proyecto diff`, FIA, proyecto sin fijados, CA-15); golden de `esquema`: solo la fila del aviso; `mutar.ps1 -Solo` 7/7 detectadas (`alterado-*`); coste +2 ms por orden con la capa oficial y 30 árboles (evidencia/07-aviso-alterado.txt); `check.ps1` VERDE |
| 08 | construido | cambio/fijar-elemento | este commit: prueba de feature `fijar_elemento.rs::feature_fijar_elemento_a_new_version_is_pinned_by_hand_journalled_and_an_altered_one_warns` en el orden de la demo (CA-03, CA-01, CA-04/05, CA-10); `demos/fijar-elemento.tape` sobre `valvulas/valvula-bridada` de la capa oficial del repo copiada a una carpeta temporal, video `scripts/demo.ps1 fijar-elemento -Cambio 2026-12-15-fijar-elemento` en `~/.fabrica/demos/redes/2026-12-15-fijar-elemento/` con su `.commit`; las capturas de la app (CA-02, CA-16) son las del ticket 05 (`out/f25-06/`); docs/21 §4.42 con las cifras de evidencia/05-lectura-capa-oficial.txt y evidencia/07-aviso-alterado.txt; D136 cerrada y D64 apunta a F25-24 (docs/22); docs/28 §8.6 «Lo que fija F25-06»; docs/02 (fila de fijar, avisos y cuentas de códigos de `redes esquema`), docs/04, docs/18 (F25-06 hecho; F25-24…F25-27), docs/23 y ROADMAP; `clippy::all` volvía a la línea base (18; los tickets 01, 05 y 07 la dejaron en 22 y solo la mide `-Completo`): `resolve_assembly_for_uses` devuelve `Box<UseError>`, `has_read` del selector queda `#[cfg(test)]` y sobra un `to_string` en `library_pin/tests/altered.rs`, sin cambio de comportamiento; `check.ps1 -Completo` (evidencia/08-check-completo.txt) y `regresion.py diff` (evidencia/08-regresion.txt) |

## Notas
- D136 es la decisión de Jonnathan que exige AGENTS.md para el `op` nuevo.
- Hallazgos del código (para `plan`): `W_ELEMENTO_ALTERADO` no existe aún; la app no arma
  `LibraryRoots` (las funciones `user_library_root`, `company_library_root` y
  `official_library_root` del núcleo reciben el entorno ya leído y sirven para la app); el paso de
  deshacer por diferencias no guarda `Project.elementos` (hay que añadirlo para CA-02/CA-12);
  `asignar_modelo` hoy va por la rama de presentación de la sesión sin capas, `asignar_elemento`
  irá con las capas como `importar plan` (`aplicar_con_bibliotecas`, `apply_batch_in_layers`).
- `asignar_modelo` lo usan: la orden `biblioteca aplicar`, el selector del inspector, `hornear`
  (ayudas de ruta del manifiesto), la propiedad de proyecto, deshacer, reimportar (D64) y la
  prueba de pieza propia (ver «Tests existentes que cambian» de la spec).
- Una compilación a la vez en esta máquina.

## Bitácora
### 2026-12-15
- Hecho: spec en borrador con 19 CA y tres decisiones abiertas (D-1, D-2, D-3), con recomendación.
- Verificado: `documentos.py spec spec.md` → salida 1 con un único problema: «quedan [POR ACLARAR]»
  (D-1…D-3). Secciones, CA-NN y ARQ en orden. Al decidirlas, se quitan los marcadores y debe salir 0.
- Siguiente: puerta 1.

- 15/12: puerta 1 aprobada (D-1 a, D-2 a, D-3 a). Pendiente fuera de alcance: reimportar no traslada el `elemento` fijado; necesita ticket propio de F25 antes de la v1.
- 15/12, plan: `plan.md` y 8 tickets (expandir → migrar → contraer: el `op` nuevo convive con
  `asignar_modelo` hasta el 06). Orden recomendado en serie 01→08; paralelo posible solo 03 ∥ 04 con
  `target/` propio. Verificado: `documentos.py spec spec.md --tickets tickets/` → «documentos en
  orden», salida 0. Seis dudas para la puerta 2 en `plan.md` (tests que la spec no lista por `/11`,
  códigos de rechazo, alcance de `W_ELEMENTO_ALTERADO` con el índice, nodo sin elemento previo,
  estado «sin elementos de la familia», `--sin-oficial` en lotes). Sin compilar.
- Siguiente: puerta 2.
- 15/12: puerta 2 aprobada. Construcción en serie en la rama `cambio/fijar-elemento` (sin worktrees: una compilación a la vez y el disco ya se llenó); cada implementador hace commit en la rama tras `check` en verde y el orquestador revisa su diff.
- Ticket aparte de F25: que `aplicar --comandos` respete `--sin-oficial` (duda 6 de la puerta 2).
- 15/12, ticket 01 construido: el núcleo fija una referencia para varios nodos o rechaza con código
  (`E_BIB_REFERENCIA`, el `E_BIB_*` de `validar`, `E_ARG_INVALID` por familia) sin tocar el proyecto;
  la importación lo usa con los mismos avisos. Cada manifiesto se abre 3 veces por fijación
  (resolver, `check_element`, copia), igual con 1 que con 3 nodos. Sin capas no se comprueban
  parámetros (como F25-05).
- 15/12, respuestas del orquestador a las dudas del ticket 01:
  1. Basta con que las lecturas de manifiestos no crezcan con el número de nodos (3 por fijación). Reusar los bytes entre resolver, validar y copiar no entra aquí; si una medición lo pide, ticket aparte.
  2. Sin capas no se comprueban parámetros, igual que F25-05: el ticket 02 lo dice en su prueba de lote sin capas (solo referencias ya fijadas, parámetros tal cual).
  3. Confirmado: la huella guardada en el proyecto manda sobre la de la capa; la diferencia es el aviso del ticket 07 y el rechazo del lote de CA-05.
  4. Las descripciones de `E_BIB_REFERENCIA` y `E_BIB_VERSION_PUBLICADA` se amplían en el ticket que regenere el golden (02 o 04).
  5. De acuerdo con retirar la mutación indetectable.
- 15/12, ticket 02 construido: `asignar_elemento` entra por `aplicar_con`/`aplicar_con_bibliotecas`/lotes con la forma de la spec; todo o nada (objetivos, referencia, `check_element`, familia, parámetros y huella antes de tocar el proyecto); sin nodos cambiados no hay entrada; el árbol que ningún nodo usa sale en el mismo paso. Rechazos: familia sin nodos → `E_STATE_NOT_FOUND`; huella distinta → `E_BIB_VERSION_PUBLICADA`; capas todas apagadas = sin capas. Las pruebas del `op` viven en `library_pin/tests/assign_element.rs` (submódulo nuevo: reutiliza las capas de prueba de F25-05 sin quitar líneas de un test existente). Deshacer aún no devuelve `elementos` (ticket 03).
- 15/12, respuestas del orquestador a las dudas del ticket 02:
  1. `crates/redes-cli/tests/aplicar.rs` (17 → 18 `op`) se acepta como parte de expandir y contraer, sin reabrir la puerta 1: el ticket 06 lo devuelve a 17 y el diff contra `main` queda en cero. `revisar` comprueba con `regresion.py diff --base main` al final, no por ticket.
  2. El aviso de `regresion.py` por la sección «Tests existentes que cambian» se debe a las entradas de la puerta 2: esperado.
  3. «Familia sin nodos» con `E_STATE_NOT_FOUND`, como un código inexistente: aceptado (no hay objeto que cambiar; `E_ARG_INVALID` queda para código y familia a la vez, o ninguno).
  4–7. De acuerdo tal como están.
- 15/12, ticket 03 construido: deshacer un `asignar_elemento` devuelve el proyecto entero (nodo, árbol quitado, árbol puesto y entrada del journal) y guardar tras deshacer da el mismo `.redes` y las mismas copias byte a byte; rehacer vuelve a `@1.1`. Un comando que no cambia nada (CA-11) no deja paso en el historial. Guardar borra, después de escribir el `.redes`, las carpetas de copias que nadie cita. Hallazgo: la carpeta `biblioteca/elementos/` es de la carpeta del proyecto, no del `.redes`, y la comparten todos los `.redes` de la carpeta (como `demo/`): por eso también se conserva lo que cita otro `.redes` de la carpeta o su rescate, y si alguno no se puede leer no se borra nada (va en Dudas del informe). Un fallo al borrar es error (`E_IO_*`) con «el .redes se guardó» en el mensaje: la CLI daría `ok:false` con el `.redes` ya escrito (ver Dudas).
- 15/12, respuestas del orquestador a las dudas del ticket 03:
  1. Aceptado: `biblioteca/elementos/` es de la carpeta, así que guardar conserva lo que cite cualquier `.redes` o rescate de esa carpeta y no borra nada si alguno es ilegible. Es lo más prudente frente a «proyecto dañado»; la spec no lo prohíbe.
  2. Aceptado `ok:false` con la pista «el .redes ya se guardó»: es la misma convención que la poda tras `biblioteca hornear` (C4, `hornear::prune`), ya revisada y aprobada. El siguiente guardado reintenta el borrado.
  3–4. De acuerdo; `revisar` mira el cambio de `Storage` y que un comando sin cambios no deje paso en el historial.
- 15/12, ticket 04 construido: `redes biblioteca fijar` aplica `asignar_elemento` con las capas que arma `library_layers::library_roots` desde el entorno que lee la CLI; guarda en el único `save` de `run`, bajo el cerrojo, con las copias. `aplicar --comandos` ya aceptaba el `op` (ticket 02): sus pruebas CA-04 y CA-05 con el binario real pasaron sin tocar `aplicar.rs`. Un código repetido cuenta una vez (como decidió el 02), no se rechaza: ver Dudas del informe. El mensaje de un rechazo del elemento nombra los nodos pedidos (hasta cinco y «N más»). La mutación `cli-sin-cerrojo-hornea-y-poda` se reapuntó a la línea que ahora nombra también `Fijar` (misma intención).
- 15/12, respuestas del orquestador a las dudas del ticket 04:
  1. Código repetido (`--codigo VL-111 --codigo vl-111`): se acepta contarlo una vez, como decidió el ticket 02 (idempotente, una sola entrada); la línea SEG del ticket 04 queda superada por esa decisión. `revisar` lo verifica con `seg_a_code_asked_twice_is_one_node_journalled_once`.
  2. CA-14: aceptado; `guardado:false` dice que fue un ensayo.
  3–4. De acuerdo.
- 15/12, ticket 05 construido: el selector «Elemento» del inspector aplica `asignar_elemento` por la sesión con las capas que la app arma al arrancar (mismas variables que la CLI) y lee solo la primera vez que se abre. Elegir y luego `Ctrl Y` tras `Ctrl Z` deja el mismo `.redes`, journal y copias que `biblioteca fijar` (CA-02). Capas cuyas carpetas no traen nada cuentan como «No hay bibliotecas encendidas»: en un arranque real la oficial (junto al programa) y la de usuario (`%APPDATA%`) siempre tienen raíz, así que «ninguna raíz» casi no se da. El rechazo, cortado en la barra de estado, se lee entero bajo la lista. El selector «Modelos de la biblioteca» y `aplicar_modelo` siguen hasta el ticket 06.
- REN (para docs/21 en el 08): `redes biblioteca lista --capa oficial` en release, la misma `Library::load` que hace el selector, con la capa oficial del repo (36 elementos): `meta.duration_ms` 52–60 ms en 6 corridas seguidas (evidencia/05-lectura-capa-oficial.txt; disco local; incluye armar el sobre). La capa se recorrió (`indice: recorrida`): el `indice.json` de `biblioteca-oficial/` no se usó. Sin verificar: una carpeta de empresa en red.
- Hallazgo (ver Dudas del informe): en la app, elegir `@1.1`, guardar, `Ctrl Z` y guardar otra vez deja el `.redes` con `@1.0` sin su copia en `biblioteca/elementos/` (el primer guardado la borró y el árbol devuelto por deshacer no trae bytes para reescribirla).
- 15/12, respuestas del orquestador a las dudas del ticket 05:
  1. Pérdida de datos real (proyecto dañado, bloqueante): se arregla en este cambio con el ticket 05b antes del 06. Hallazgo `2026-12-15-fijar-elemento-r0-DAT-01`.
  2. De acuerdo: el selector viejo y sus pruebas se van en el 06.
  3. Aceptado: capas encendidas pero vacías cuentan como «No hay bibliotecas encendidas».
  4. De acuerdo; los guiones de captura quedan en `out/f25-06/` con su LEEME.
- 15/12, ticket 05b construido (DAT-01 cerrado): causa raíz, el guardado solo conservaba las copias
  que cita el proyecto (y el rescate u otro `.redes` de la carpeta); el árbol que devuelve deshacer
  de un proyecto abierto en su carpeta no trae bytes (`store_element_copies` no tiene qué escribir),
  así que tras borrar la copia en un guardado intermedio ya no había de dónde reponerla. Arreglo:
  la app pasa al guardado las huellas que cita su historial (pasos de deshacer y de rehacer) y no
  se borran. Mientras el paso siga en el historial, la carpeta guarda también la copia de la versión
  anterior; se borra en el primer guardado tras cerrar la ventana o desde la CLI.
- 15/12, respuestas del orquestador a las dudas del ticket 05b:
  1. Aceptado: mientras la ventana tenga el paso en su historial se conserva la copia anterior; se poda en el primer guardado sin ese historial. Prima no perder datos (CA-12 lo admite: «ningún nodo ni historial la usa»); `revisar` lo confirma.
  2. De acuerdo.
  3. Para `revisar`: la rama `Step::Whole` que aporta sus árboles al conjunto conservado no tiene mutación propia.
  4. La carpeta `docs/audits/2026-12-15-paridad-cli-app/` es del orquestador (inventario de paridad CLI–app pedido por Jonnathan); entra en commit aparte.
- 15/12, decisión del orquestador sobre el bloqueo del ticket 06 (CA-18 y el conteo de la pieza propia):
  - Opción (a): el ticket 06 adelanta el trozo mínimo de conteo que la spec ya promete en D-2 (a) («cuenta por su despiece»): un nodo con elemento fijado cuenta las filas del despiece de su elemento raíz, con su fuente, igual que contaba una pieza de `biblioteca.json` (incluido el peso por densidad de D51). Nada de niveles, pernería ni bridas por catálogo: eso sigue siendo F25-07, que reutilizará este camino en vez de duplicarlo. Motivo: (b) perdería una función entregada (regla de la fábrica: una feature nueva no rompe las anteriores) y (c) dejaría el cambio sin poder entregarse hasta F25-07.
  - Dudas 2–4, 6 y 7: aceptadas tal como las propone el implementador.
  - Duda 5: `biblioteca::aplicar_a` con sus dos pruebas unitarias, `reimportar::keep_model_data` y la rama `modelo:` de `cantidades.rs` que ya nadie llama se retiran en este ticket, como parte del retiro de D-2 (a), si `codegraph impact` confirma que no tienen llamadores. Si la rama `modelo:` sigue sirviendo a lo horneado (D64), se queda.
- 15/12, ticket 06 construido: `codegraph impact aplicar_a` solo dio sus dos pruebas → retirado con ellas; `keep_model_data` tiene llamador (`keep_library_presentation`, desde `preparar`) → se queda; la rama `modelo:` de `cantidades.rs` está en la comparación de volúmenes de lo horneado (D64) → se queda. El despiece del elemento fijado va en la `ficha` del árbol (`despiece`, `sin_despiece`), así entra en `/11` y en `guardar-abrir-identidad` (los 36 elementos oficiales traen despiece). Hallazgo previo de F25-12 que este conteo hacía peligroso: `importar --glb --capa` no miraba `unidades` ni `schema` del `.despiece.json`; ahora no copia uno que no está en metros. Sin `--capa`, `biblioteca importar --glb` sigue escribiendo en `biblioteca.json`, que ya ninguna orden asigna a mano (ver Dudas del informe).
- 15/12, respuestas del orquestador a las dudas del ticket 06:
  1. Aceptado (`W_DESPIECE_NO_DECLARADO` por parte en `pieza_propia.rs`): misma intención, se dibuja y no se cuenta; `revisar` lo verifica contra CA-18.
  2. Bien atrapado: el despiece en mm ya no se cuenta como metros (`W_DESPIECE_INVALIDO`). Va a `revisar` como cambio de comportamiento de `importar --glb --capa` (F25-12) fuera de la letra del ticket, con su prueba.
  3–4. De acuerdo.
  5. Ticket aparte de F25: pista de `importar --glb` sin `--capa` hacia `--capa usuario` + `fijar`.
  6. De acuerdo (atributo que ya traía el generador).
  7. `keep_model_data` se revisa con F25-07.
- 15/12, ticket 07 construido: `W_ELEMENTO_ALTERADO` lee solo el `indice.json` de cada capa de la que el proyecto fijó algo y busca (sin abrirlo) el manifiesto de cada elemento; no usa `Library::load`, que recorre la capa y, con el índice desactualizado, abre los manifiestos. Una primera versión que validaba el índice contra las carpetas costaba 54–61 ms por orden y la final +2 ms (evidencia/07-aviso-alterado.txt). Consecuencia: un índice que no nombra todas las carpetas se usa igual para las versiones que sí anota y cuya carpeta sigue (ver Dudas del informe).
- 15/12, respuestas del orquestador a las dudas del ticket 07:
  1. Aceptado leer solo `indice.json` (2 ms frente a 54–61 ms, evidencia/07-aviso-alterado.txt): es lo acordado en la puerta 2 (duda 3), y el aviso falso posible solo ocurre si alguien ya alteró una versión publicada. Recorrer las carpetas queda para `validar --capa`.
  2. De acuerdo (mismo ticket aparte que la duda 6 de la puerta 2).
  3–5. Anotado; «Siguiente paso» corregido aquí.
- 15/12, ticket 08 construido: prueba de feature y demo de terminal de punta a punta (publicar sin fijar, fijar, la entrada del journal en un lote, el aviso de la versión alterada); la app no tiene guion en `demos/` porque `scripts/demo.ps1` toma un solo guion por feature (el `.tape` gana) y un `.app.json` nuevo entraría en `versioned_scripts.rs` sin una demo con elementos fijados; se grabó aparte con `redes-app --video` (release de `0513297`) sobre `redes proyecto cadena` con VL-111 fijada a `oficial/…/valvula-bridada@1.0` y la capa usuario de `out/f25-06/` (selector «Elemento», elegir `usuario/…@1.1`, `Ctrl Z`, `Ctrl Y`): `fijar-elemento-app.mp4` en la misma carpeta de demos, con su `.commit`. CA-02 y CA-16 siguen en las capturas `--snap` del ticket 05. `mutar.ps1` completo del bloque no se corrió aquí (cada ticket corrió `-Solo` sin sobrevivientes): queda para `revisar`.
- 15/12: revisar ronda 1 = CAMBIOS REQUERIDOS (B1 copias compartidas, B2 poda fallida, B3 capturas, B4 tipos copiados, B5 lista de tests ampliada por el orquestador). Ver verify.md.
- 16/12, arreglo de la ronda 2 (código): B1, la carpeta `biblioteca/elementos/` se retiene con el
  cerrojo del puerto `Storage` (`lock_project` sobre `biblioteca/elementos`, archivo
  `elementos.cerrojo`) desde escribir copias hasta podar, en el guardado y en el rescate, siempre
  después del cerrojo del `.redes`; la poda solo saca lo que el `.redes` en disco citaba y el
  guardado ya no cita, ni cita otro `.redes` o rescate de la carpeta (nombres sin distinguir
  mayúsculas, también las carpetas hexadecimales); un guardado que citaría una copia que falta y
  no tiene sus bytes se rechaza con `E_PROJ_COPIA_DANADA` antes de escribir nada (`Ctrl Z` tras
  que otro proyecto quitara la copia). B2, una copia que no se pudo borrar ya no es error:
  `project_io::Saved` la nombra (`biblioteca/elementos/<16 hex>` y el motivo, sin ruta); la CLI
  sale `ok:true` con `data.copias_sin_borrar` y la app avanza su base y lo dice en la barra.
  B4, `Component` y `Dato` bajan a `base/breakdown_row.rs` con `pub use` en `biblioteca` y
  `model`; `PinnedSheet.despiece` es `Vec<Component>`; salen `PinnedRow`, `PinnedDensity` y
  sus dos conversores. B5: el caso SEG-02 sigue en `propiedades_proyecto.rs` con
  `asignar_piezas_horneadas`. Observaciones 1–3: pista de familia y de tramo desde el núcleo; la
  huella se compara sin mayúsculas y el mensaje dice «el proyecto la fijó con» cuando compara con
  el árbol ya fijado; «fuente: —» y el rechazo del selector solo bajo su nodo; fuera de `api` las
  reexportaciones sin uso; D61 anota `folders`, `remove_folder` y el cerrojo de la carpeta de
  copias. Rojo antes: `evidencia/r2-rojo-b1-b2-nucleo.txt` (9 pruebas del núcleo, incluida la de
  dos guardados a la vez en disco) y `r2-rojo-b1-b2-cli.txt` (2 con el binario). `mutar.ps1`:
  19 nuevas o reapuntadas por el arreglo y 2 de otras features reapuntadas sin cambiar su intención
  (`guardar-comprueba-despues`, `pieza-fijada-sin-densidad`); `copias-error-tragado` pasa a
  `copias-sin-nombrar-la-que-queda` (B2) y `copias-sin-filtrar-nombre` se retira (con la poda
  estricta, una carpeta que no es copia nunca está entre lo citado); `-Solo` 30/30 detectadas
  (`evidencia/r2-mutar-solo.txt`), `-Comprobar` 1155 patrones (`r2-mutar-comprobar.txt`).
  `check.ps1` VERDE. Prueba propia que cambia: `fia_a_copy_that_cannot_be_removed_is_an_error_…`
  pasa a `fia_b2_…` (B2) y la última afirmación de `ca12_a_copy_the_rescue_cites_…` (con la poda
  estricta la copia queda: ese guardado no dejó de citarla).
- 16/12, traspaso (pausa por reinicio de la PC): hechos y en commit B1, B2, B4, B5 (confirmado:
  SEG-02 sigue en `baking_into_a_library_outside_the_folder_is_refused`) y observaciones 1–3 en
  `5331e49c`; el sobre de error de `save` en caja (clippy::all vuelve a 18) y `check -Completo`
  VERDE (1842 pruebas, `evidencia/r2-check-completo.txt`) en `4fd16c09`. Nada queda sin commit
  salvo `out/` (no versionado): B3 hecho en disco, entradas regeneradas a `/11` con
  `out/f25-06/regenerar.ps1` y las 9 capturas de `captura.ps1` rehechas con el binario release
  de `4fd16c09` (sin «Modelos de la biblioteca»; «fuente: —» visible); falta anotarlo en
  `out/f25-06/LEEME.md`. Falta: regrabar la demo (`scripts/demo.ps1 fijar-elemento -Cambio
  2026-12-15-fijar-elemento`, interrumpida sin tocar los videos viejos de `0513297d`) y el video de
  la app (guion listo en `out/f25-06/video-app.json`, `redes-app --video` sobre una copia de
  `out/f25-06/cadena-completa.redes`), sus `.commit` y la nota en progress.
- 16/12: demo de la CLI (`scripts/demo.ps1 fijar-elemento`, 94,5 s) y video de la app (`redes-app --video` con `out/f25-06/video-app.json`, 11 s) regrabados con el release de `4fd16c09` (sin cambios de código hasta `1796c418`); los dos `.commit` nombran `1796c418`; B3 anotado en `out/f25-06/LEEME.md`.
