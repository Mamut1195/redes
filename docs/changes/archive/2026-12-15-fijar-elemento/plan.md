# Plan: Cambiar el elemento o la versión de un nodo (F25-06)

Spec: ./spec.md (aprobada por Jonnathan el 15/12, puerta 1, con D-1 (a), D-2 (a) y D-3 (a))

## Diseño
El cambio vive en el núcleo y se ofrece por `api`; la CLI y la app solo arman las capas y llaman
(ADR 0002). Se hace como **expandir → migrar → contraer**: primero entra `asignar_elemento` junto a
`asignar_modelo` (la lista tiene 18 `op` solo en la rama de integración), la CLI y la app pasan al
nuevo, y un ticket final quita `asignar_modelo`, sube el esquema a `redes.project/11` y deja la
lista otra vez en 17. Así cada ticket compila y deja `check` en verde por sí solo.

Seis piezas:

1. **Fijar a petición (`library_pin`).** Hoy `pin` devuelve `Result<String, String>` porque la
   importación solo avisa. Se separa en una función que fija **una** referencia para un conjunto de
   nodos y devuelve un error de la tabla (`RedesError`) con el motivo; `pin_asked_elements` (la
   importación del plan, F25-05) la llama y convierte el error en el aviso
   `W_ELEMENTO_NO_ENCONTRADO` de siempre, con el mismo texto. La resolución del árbol (manifiestos,
   capas, huellas) no depende de los parámetros: el árbol se arma **una vez** por referencia y los
   parámetros de **cada** nodo se comprueban contra lo que declara el elemento raíz
   (`parameter_problems` de `library_assembly`, sin rearmar el ensamble). Eso cumple CA-06 («el árbol
   se resuelve una sola vez»).
2. **El `op` `asignar_elemento` (`base`, `session`).** Variante nueva de `Comando` con los campos de la
   spec (`elemento`, `codigos`, `familia`, `subtipo`, `huella`) y su fila en `COMMAND_SPECS`. No es
   presentación (no lee manifiesto plano) ni importación (no lee un archivo de entrega): va por una
   rama propia de `apply_in_layers` que recibe las capas (`Option<&LibraryRoots>`), como
   `importar plan`. Pasos, todos **antes** de tocar el proyecto:
   - objetivos: por códigos (canónicos, cada uno nodo vivo; un tramo se rechaza como hoy) o por
     familia y subtipo (al menos un nodo), nunca los dos ni ninguno;
   - referencia: gramática de `ElementRef`, versión exacta; con capas, `Library::load` +
     resolución + `check_element` de cada elemento del árbol; sin capas, solo una referencia con capa
     que el proyecto ya tiene en `elementos` (como F25-05);
   - familia: si el elemento declara `familia_redes`, debe ser la de cada nodo;
   - parámetros: los de cada nodo contra el elemento nuevo;
   - huella: si la petición la trae y no es la del manifiesto que se leyó, rechazo (CA-05).
   Después cambia el proyecto de una vez: inserta el árbol (si no estaba), escribe en cada nodo
   `pedida` = la referencia pedida y `referencia` = la completa, conserva `parametros` y `fuente`
   (un nodo que no tenía elemento queda con parámetros vacíos y fuente vacía; ver Dudas), quita de
   `elementos` todo árbol que ya no cita ningún nodo (CA-12) y hace **un** `commit` con la referencia
   completa, la huella y, si se pidió por código, los canónicos. Si ningún nodo cambia (ya tenían esa
   referencia completa), no hay `commit` ni sube la revisión (CA-11). El `Efecto` lleva `aplicados`,
   `codigos`, la referencia, la huella y los avisos de las capas (`W_ELEMENTO_SOMBREADO`, CA-09).
3. **Deshacer con los árboles (`undo`).** Un paso por diferencias hoy no guarda `Project.elementos`.
   `Change` gana el lado antes y después de los árboles que cambiaron (solo las entradas distintas,
   como `Settings`), así deshacer devuelve el árbol quitado y quita el puesto; la entrada del journal
   ya la devuelve `VecChange`. `Sesion` gana la variante con capas (`aplicar_con_bibliotecas`) que la
   app llamará desde `State::apply`. No se usa `record_whole` (un proyecto entero por paso pesaría
   lo de una importación).
4. **Guardar sin copias huérfanas (`project_io`).** `store_element_copies` ya escribe las copias de
   los árboles. Falta lo contrario: tras escribir el `.redes`, `remove_stale_sidecars` borra las
   carpetas `biblioteca/elementos/<huella16>/` que no cita ningún árbol del proyecto **ni** el
   rescate de al lado (D148: mismo trato que terreno y ortofoto; un rescate ilegible no deja borrar
   nada). Una carpeta compartida por dos árboles (un perno común) se queda mientras uno la cite.
5. **Bordes.**
   - Núcleo: una función que arma `LibraryRoots` con los valores del entorno ya leídos (usuario,
     `APPDATA`, compartida, oficial, carpeta del programa, sin oficial), que hoy está en
     `redes-cli::layers::roots`; la CLI y la app la llaman con lo que leen. El núcleo sigue sin leer
     el entorno.
   - CLI: `redes biblioteca fijar --elemento <ref> (--codigo C… | --familia F [--subtipo S])
     [--sin-oficial]` despacha a `api::aplicar_con_bibliotecas` como `importar plan`; `run` guarda
     en su único `save` (D147, cerrojo). `redes aplicar --comandos` ya usa `apply_batch_in_layers`:
     solo gana el `op`. `biblioteca aplicar` queda declarada en clap y falla con la pista de
     `fijar` (D-2 (a)).
   - App: `State` guarda las capas armadas al arrancar y la biblioteca leída **la primera vez** que
     se abre el selector (no al abrir el proyecto, D-1 (a)); `State::apply` con capas. El selector
     «Elemento» reemplaza a «Modelos de la biblioteca».
6. **`W_ELEMENTO_ALTERADO` (D-1 (a)).** Función del núcleo que compara, para cada elemento de cada
   árbol fijado, la huella guardada con la que la capa de su referencia trae en el índice
   (`LayerIndex::find`, sin `verify`, sin abrir manifiestos) y devuelve un aviso por elemento
   distinto con la referencia, los nodos que lo usan y las dos huellas. Una referencia que la capa
   ya no tiene, o una capa ilegible, no da el aviso (FIA). La CLI la llama en `run` tras abrir, si
   el proyecto tiene árboles fijados, con las capas que usa la orden; el aviso va al sobre y el
   proyecto no se toca.

### Diagrama (no generado; describir para archify en `construir` si se pide)
Secuencia «fijar un elemento», cuatro carriles: **CLI / App** (arman `LibraryRoots` desde el entorno
→ `aplicar_con_bibliotecas` / `State::apply`), **Canal** (`apply_in_layers` → rama
`asignar_elemento`: objetivos → `Library::load` → resolver → `check_element` → familia →
parámetros por nodo → huella → cambiar nodos + árbol + quitar huérfanos → `commit`),
**Historial** (`Change` con nodos, journal y árboles), **Disco** (`save`: copias nuevas → `.redes`
→ borrar copias no citadas salvo las del rescate). No cambian módulos ni capas; cambia el esquema
del `.redes` (`/11`) y la lista de `op`.

## Arquitectura
Sin desviaciones.
- `fachada-unica`: lo nuevo (variante de `Comando`, `Sesion::aplicar_con_bibliotecas`, la función
  de raíces, la comprobación de alteración y su código de aviso) se reexporta elemento a elemento
  en `api` (`api::biblioteca` para lo de capas).
- `capas-sin-ciclos`: `session` ya depende de `library_layers` y `library_pin`; `undo` ya depende de
  `model`, y `pinned_element` está por debajo de `model`. Sin aristas nuevas hacia arriba.
- `io-por-puertos`: el núcleo lee capas por `Fuentes` y escribe y borra copias por `Storage`; las
  raíces las arma quien llama con el entorno ya leído.
- `canal-unico-de-cambios`: todo cambio por `aplicar_con_bibliotecas` / `apply_batch_in_layers`; la
  app por `State::apply`; la CLI sigue con un solo `save`. La guardia de la app
  (`cli_equals_app`, lista de prohibidos con `aplicar_a(`) se queda.
- `fs-en-los-bordes`: la app lee variables de entorno, no el disco; la biblioteca la lee el núcleo
  por `FuentesDisco`. Ningún archivo nuevo de la CLI o la app abre el disco.
- `error-tragado`: la importación convierte el error de fijar en aviso **con** su mensaje (no
  `map_err(|_| …)`); el borrado de copias huérfanas propaga o avisa, nunca `let _ =`.
- Contratos (sección no normativa de ARCHITECTURE.md): «`redes.project/10`» → «`/11`» y «17 `op`»
  sigue en 17. Se actualiza en el ticket 06.

## Interfaces
Núcleo (nombres en inglés, D13; los de la fachada siguen la costumbre de `api`):
- `base::Comando::AsignarElemento { elemento: String, codigos: Vec<String>, familia: Option<String>,
  subtipo: Option<String>, huella: Option<String> }` → `op` `asignar_elemento`; fila en
  `COMMAND_SPECS` con la descripción de la spec. `imports()` sigue en `false`.
- `library_pin::pin_on_request(p: &Project, sources: &dyn Fuentes, library: Option<&Library>,
  reference: &ElementRef, nodes: &[&Node]) -> Result<PinRequest, RedesError>` (o forma equivalente):
  devuelve la referencia completa, la huella, el árbol a insertar (si falta) y los avisos, sin
  cambiar el proyecto. `pin_asked_elements` la usa.
- `pinned_element` o `library_pin`: `fn unused_trees(p: &Project) -> Vec<String>` (o quitar en
  sitio) para CA-12.
- `undo::Change`: campo nuevo con los árboles distintos de cada lado.
- `session::Sesion::aplicar_con_bibliotecas(&mut self, comando, fuentes, roots)`.
- `library_layers::library_roots(env: RootsFromEnvironment) -> LibraryRoots` con
  `RootsFromEnvironment { user, appdata, shared, official, program_dir, without_official }`.
- `library_pin::altered_elements(p: &Project, library: &Library) -> Vec<LayerWarning>` y la constante
  `ELEMENT_ALTERED_WARNING = "W_ELEMENTO_ALTERADO"` en `WARNING_CODES` de `library_pin`.
- `base::SCHEMA_VERSION = 11`; texto de `E_PROJ_SCHEMA` con `/11`.
- `session::Efecto`: `referencia` y `huella` (opcionales, para el sobre de `fijar`). Sale
  `conservados_por_otra_fuente` si al retirar `asignar_modelo` ya nadie lo llena (ticket 06).

CLI: `BibliotecaCmd::Fijar { elemento, codigos, familia, subtipo, sin_oficial }`; sobre
`biblioteca.fijar` con `data: { aplicados, codigos, referencia, huella, guardado }` y los avisos.
`BibliotecaCmd::Aplicar` queda solo para fallar con la pista. Los ayudantes de ruta que `hornear`
toma de `aplicar_modelo` pasan a `hornear`.

App: `State.library_roots: LibraryRoots` (al arrancar), `State.library: Option<Library>` (perezosa),
`State::fijar_elemento(reference: &str)`; el inspector lista por `id` con sus versiones.

## Puntos de prueba
- Núcleo, `FuentesMemoria` y `MemoryStorage` (módulo de pruebas de `library_pin` y
  `session/tests.rs`): resolución, cada rechazo de CA-07/CA-08 con su código y el proyecto idéntico
  (serialización igual), todo o nada con varios códigos, por familia con un solo armado del árbol
  (contador de lecturas de manifiesto en las fuentes de prueba), huella del lote, CA-11 sin commit,
  CA-12 árbol fuera en el mismo paso, sombreado (CA-09).
- Núcleo, historial (`tests/undo.rs`): deshacer y rehacer devuelven nodos, árboles y journal;
  guardar tras deshacer da el mismo `.redes` que antes (CA-02 en el núcleo).
- Núcleo, `project_io`: copias huérfanas fuera al guardar, la del rescate se queda, la compartida se
  queda (CA-12).
- Propiedades (`tests/propiedades_proyecto.rs`): `asignar_elemento` por código, por familia y
  rechazados en `guardar-abrir-identidad` y `comando-fallido-intacto` (CA-17).
- CLI con el binario real, archivo nuevo de la feature `fijar_elemento.rs` (con las capas de prueba
  de `comun`, como `biblioteca_jerarquica.rs`, que ya pasa de 1 100 líneas): CA-01, CA-03…CA-15,
  CA-18, CA-19; golden de `redes esquema` para CA-15 y CA-19.
- App: `cli_equals_app.rs` («selector Elemento igual a `biblioteca fijar`», deshacer y rehacer) y
  capturas `--snap` de cada estado (CA-02, CA-16).
- Prueba de feature `fijar-elemento` (guion `.tape`, `scripts/demo.ps1 fijar-elemento`).
- Mutación (`scripts/mutar.ps1 -Solo`) por ticket sobre el código tocado: cero sobrevivientes.

## Calidad
- **ARQ** — ver Arquitectura. Radio de impacto (codegraph): `aplicar_con` (sesión) 31 llamadores, no
  cambia de firma; `aplicar_con_bibliotecas` 3 (`api`, pruebas de `library_pin`), no cambia;
  `apply_batch_in_layers` 3 (`redes-cli::aplicar`, `session`), no cambia; `Sesion::aplicar_con` 12
  llamadores, se añade una variante y no se toca; `COMMAND_SPECS` 2 llamadores más el golden;
  `resolve_assembly` 5 llamadores, no cambia (se reutiliza `parameter_problems`);
  `user_library_root` 2 (`redes-cli::layers`, `api`); `layers::roots` 6 llamadores en la CLI, pasa a
  llamar a la función del núcleo. `AsignarModelo` aparece en 14 archivos (10 de pruebas o guardias):
  la lista coincide con «Tests existentes que cambian» salvo lo que dice Dudas 1.
- **SEG** — la referencia solo se interpreta con `ElementRef::parse`; la carpeta sale de la
  identidad (`entry_folder`), nunca del texto; cada elemento del árbol pasa `check_element` antes de
  copiarse; las copias van a la carpeta de su huella; los códigos se buscan en el índice del
  proyecto. Mensajes con referencia, nodo y huella; sin rutas de capa de otra máquina (la raíz de la
  capa no va al mensaje). El borrado de copias solo actúa dentro de `biblioteca/elementos/` y sobre
  nombres de 16 hexadecimales.
- **DAT** — invariantes: todo nodo con `referencia` tiene su árbol en `elementos`; ningún árbol sin
  nodo sobrevive al paso; las copias en disco son las de los árboles del proyecto (más las del
  rescate). Todo o nada en el `Comando` (comprobar antes de escribir) y en el lote (copia del
  proyecto en `apply_batch_in_layers`). Esquema `/11` sin migración (D10); `demo/*.redes` se
  regeneran. Volumen: un árbol por referencia distinta, no por nodo.
- **REN** — `--familia` resuelve una vez; la comprobación de alteración lee índices, no manifiestos.
  Costo de cargar las capas en cada orden que abre un proyecto con árboles fijados: **sin
  verificar**; se mide con la capa oficial (36 elementos) y con un proyecto de muchos árboles, en
  release, y va a docs/21 (ticket 08).
- **FIA** — un `Comando` rechazado deja el proyecto idéntico (comprobado por propiedad); una capa
  ilegible o sin índice no rompe la apertura ni da un `W_ELEMENTO_ALTERADO` falso; una versión
  alterada no cambia el proyecto.
- **ING** — ningún número nuevo: el conteo sale del árbol fijado con sus fuentes (D133); lo que no
  tiene fuente sigue «—». Al retirar `asignar_modelo` deja de escribirse el volumen y el área con
  fuente `modelo:<id>` (D-2 (a)); lo horneado (D64) no cambia.
- **UX** — inspector con selector por elemento y versiones, el actual marcado; estados: con capas,
  sin capas («No hay bibliotecas encendidas» con la pista de las variables), sin elementos de la
  familia del nodo, error en la barra de estado y tras `Ctrl Z`. Cada uno con captura. Mensajes de la
  CLI que nombran referencia, nodo y `biblioteca lista --versiones`.

## Riesgos
- **Zona sensible `undo`**: hoy un paso por diferencias pierde `elementos` sin que ninguna prueba lo
  vea. → ticket 03 escribe primero la prueba que falla (deshacer un `asignar_elemento` y comparar
  el proyecto entero serializado, no solo los nodos) y la propiedad ampliada; mutación sobre el
  campo nuevo de `Change`.
- **Zona sensible `project_io`**: borrar copias es la primera vez que un guardado borra algo de
  `biblioteca/elementos/`. Un error borraría la copia de un proyecto aprobado (CA-13). → solo tras
  escribir el `.redes`, solo lo que no cita el proyecto ni el rescate, nunca con rescate ilegible;
  pruebas con rescate y con carpeta compartida; mutación del filtro.
- **Contrato `redes esquema`**: el golden cambia en cuatro tickets (02 `op` nuevo, 04 orden
  `fijar`, 06 retiro y `/11`, 07 aviso). → tickets en serie; cada uno revisa que el diff del
  snapshot traiga solo su parte; el diff final contra `main` es exactamente el de CA-15 y CA-19.
  Mientras tanto la lista tiene 18 `op` en la rama: no se integra a `main` antes del 06.
- **Esquema `/11` y `.redes` versionados**: al subir la versión, `demo/*.redes` y toda prueba que
  escribe `redes.project/10` a mano fallan. → ticket 06 los regenera con `redes proyecto …` (D10) y
  ajusta las pruebas que nombra Dudas 1.
- **Retiro de `biblioteca aplicar`**: `hornear` usa tres ayudantes de `aplicar_modelo.rs`
  (`absolute`, `as_the_project_records_it`, `LIBRARY_OUTSIDE_HINT`), y `mutar.ps1` tiene entradas
  sobre ese archivo y sobre la rama `asignar_modelo` de `presentation.rs`. → el 06 los mueve a
  `hornear` y reapunta las mutaciones (conservando el BOM de `mutar.ps1`).
- **La app y las capas**: leer las capas en una carpeta de red lenta congela la ventana. → solo al
  abrir el selector por primera vez y una vez por sesión; costo sin verificar, se mide en el 05.
- **Alteración sin reindexar**: si alguien cambia los bytes de una versión y no rehace el índice, el
  índice sigue con la huella vieja y la comprobación barata no lo ve (sí lo ve `fijar`, que lee el
  manifiesto, y `validar --capa`). → Dudas 3.
- **Pruebas de la app**: `cli_equals_app.rs` ya pasa de 900 líneas. → la prueba nueva reemplaza a la
  vieja, no se suma.

## ADRs
- Ninguno nuevo. El `op` lo decide D136; D-1…D-3 se registran en docs/22 como precisiones de D136
  (o una D# nueva, «Lo que fija F25-06») con el commit del código, y docs/28 gana «Lo que fija
  F25-06».

## Tickets
| # | Título | Bloqueado por | Modo | Tamaño |
|---|---|---|---|---|
| 01 | Fijar un elemento a petición en el núcleo, con error de la tabla | — | AFK | S |
| 02 | El `op` `asignar_elemento` por el canal (expandir) | 01 | AFK | L |
| 03 | Deshacer y guardar con los árboles fijados | 02 | AFK | M |
| 04 | `redes biblioteca fijar` y el `op` en los lotes | 02 | AFK | M |
| 05 | Selector «Elemento» en la app | 03, 04 | AFK | M |
| 06 | Retirar `asignar_modelo` y subir a `redes.project/11` (contraer) | 04, 05 | AFK | M |
| 07 | `W_ELEMENTO_ALTERADO` al abrir en la CLI | 06 | AFK | M |
| 08 | Cierre: demo, cifra, decisiones y documentos | 07 | AFK | S |

Registros centrales: `Comando` y `COMMAND_SPECS` los tocan 02 y 06; el golden de `esquema` 02, 04,
06 y 07; `api` 01, 02, 03, 04, 07; `run` de la CLI 04, 06 y 07; `scripts/mutar.ps1` todos. Por eso
el orden recomendado es **en serie** 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08.

Paralelo posible (solo si cada agente usa su propio `target/` en su worktree y lo borra al terminar;
en esta máquina una sola compilación a la vez): **03 ∥ 04** (núcleo `undo`/`project_io` frente a la
CLI; el único registro común es `api` y `mutar.ps1`, y el segundo en integrarse se pone al día). No
compensa: el tiempo de compilación de un `target/` nuevo (sin verificar) se come la ganancia de un
ticket M, y el disco ya se llenó una vez (46 GB). Recomendación: en serie.

## Dudas para la puerta 2
1. **Tests que cambian y la spec no lista.** Al subir a `/11` cambian además
   `crates/redes-cli/tests/biblioteca_jerarquica.rs` (afirma `"redes.project/10"`) y, en
   `crates/redes-cli/tests/contrato.rs`, las pruebas de D10 que escriben `/10` (el archivo ya está en
   la lista por otro motivo); `crates/redes-core/src/project_io.rs` se adapta solo. Ninguno cambia su
   intención, solo el número. ¿Se añaden a «Tests existentes que cambian» (lo pide `regresion.py`)?
2. **Códigos de los rechazos (CA-05, CA-07).** La spec pide «un código de la tabla» sin código nuevo.
   El plan propone: referencia mal formada, `@MAYOR`, no está en las capas, parámetros fuera →
   `E_BIB_REFERENCIA`; no pasa `validar` → el `E_BIB_*` del elemento; familia distinta, objetivos
   mal pedidos → `E_ARG_INVALID`; código inexistente → `E_STATE_NOT_FOUND`; huella distinta en el
   lote → `E_BIB_VERSION_PUBLICADA` (`CONFLICT`, «la versión publicada tiene otro contenido»). Las
   descripciones de `E_BIB_REFERENCIA` y `E_BIB_VERSION_PUBLICADA` nombran hoy solo `validar`,
   `resolver`, `arbol` e `importar`: o se amplían a `fijar` (dos filas más en el diff del golden,
   fuera de lo que lista CA-15) o se dejan como están. El plan recomienda ampliarlas. ¿De acuerdo?
3. **`W_ELEMENTO_ALTERADO` y el índice.** Comparar con el índice (sin abrir manifiestos, como pide la
   spec) solo ve una alteración si el índice se rehízo; si alguien cambia los bytes y no reindexa, el
   aviso no sale (la capa da `W_BIB_INDICE_DESACTUALIZADO` solo al resolver). La prueba de CA-10
   alterará los bytes **y** reindexará, como hace quien publica. ¿Se acepta ese alcance, o se quiere
   también abrir el manifiesto de cada elemento fijado (más lento, lo que la spec evitó)?
4. **Nodo sin elemento previo.** CA-18 fija un elemento en un nodo que no lo tenía (la pieza propia).
   El plan le pone `pedida` = la referencia, sin parámetros y con `fuente` vacía (el inspector dice
   «—»). ¿Vale, o la fuente debe decir algo como «fijado a mano»?
5. **Estado «sin elementos de la familia».** Además de los dos estados de CA-16, el selector tiene un
   tercero: hay capas pero ninguna trae elementos de la familia del nodo. El plan lo muestra como
   «Ninguna biblioteca encendida trae elementos de `<familia>`» con su captura. ¿De acuerdo?
6. **Las capas en `redes aplicar --comandos`.** Hoy esa orden arma las capas con la oficial siempre
   (sin `--sin-oficial`). CA-04 no lo pide; el plan no lo cambia. Dígase si debe ganar el flag.

## Respuestas de la puerta 2 (15/12)
Desglose aprobado tal cual (8 tickets, en serie de 01 a 08). Cada duda, con la propuesta del plan:
1. Sí: `crates/redes-cli/tests/biblioteca_jerarquica.rs` y las pruebas de D10 en `contrato.rs` entran en
   «Tests existentes que cambian» de la spec (solo cambia el número de versión).
2. Sí: los códigos propuestos, y las descripciones de `E_BIB_REFERENCIA` y `E_BIB_VERSION_PUBLICADA`
   se amplían a `fijar`; esas dos filas del golden entran en CA-15.
3. Sí: `W_ELEMENTO_ALTERADO` compara con el índice; los bytes cambiados sin reindexar los marca
   `validar --capa` (docs/28 §6.3), no este aviso.
4. Sí: sin parámetros y con fuente vacía; el inspector dice «—».
5. Sí: tercer estado del selector, con su mensaje y su captura `--snap` (CA-16).
6. No se cambia: `aplicar --comandos` sigue armando las capas como hoy. Si `--sin-oficial` debe ganar
   ahí, va como ticket aparte de F25 (anotado en progress.md).

