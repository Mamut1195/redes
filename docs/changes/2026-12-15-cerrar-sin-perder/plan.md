# Plan: Cerrar la app sin perder la revisión

Spec: ./spec.md (aprobada por Jonnathan el 15/12, puerta 1)

## Diseño
Encaja en el estilo de puertos y adaptadores (ADR 0002) sin reglas nuevas: el rescate es un formato
más del núcleo, como el `.redes`, y la app solo decide cuándo escribirlo, cuándo leerlo y qué mostrar.

Módulos que se tocan y por qué:
- **Núcleo, módulo nuevo `rescue`** (misma capa que `project_io`, debajo de `api`): escribe, lee y
  borra el archivo de rescate por el puerto `Storage`. Reutiliza lo que ya hace `project_io::save_in`
  para el proyecto (validar finitud, guardar los archivos de terreno y ortofoto que faltan, citar sus
  nombres al serializar) y lo que hace `load_from` para leer (esquema, identidad, extremos de tramo,
  terreno y ortofoto junto al `.redes`). Nunca escribe el `.redes` ni llama a `remove_stale`.
- **Núcleo, `project_io::save_in`**: antes de `terrain_file::remove_stale` y
  `ortho_file::remove_stale` suma a lo que se conserva los hashes que cita un rescate vivo junto al
  `.redes`. Lee solo las citas del rescate (no el proyecto entero) y, si el rescate no se puede leer,
  no borra nada que pudiera citar (falla segura: conserva). Como la CLI guarda por `save_in`, la
  protección vale para la CLI sin tocar la CLI (CA-08).
- **Núcleo, `api`**: reexporta elemento a elemento el tipo y las funciones del rescate.
- **App, `saving`**: `finish_running` convierte el `Err(payload)` de `join` en
  `RedesError` `Internal` (`E_INTERNO`) en vez de `resume_unwind`; el `Drop` ya no puede propagar un
  pánico (FIA-06).
- **App, `keyboard`**: `Ctrl S`, `Ctrl Z` y `Ctrl Y` llaman a `State::save`, `State::deshacer` y
  `State::rehacer`, los mismos métodos que la cinta. Las teclas con el foco en un campo de texto se
  quedan en el campo (Rune: «Keys typed into a focused text field stay the field's»); la prueba de
  CA-12 lo fija.
- **App, `main` (`State`)**: un método de cierre (`on_close`/`on_quit` lo llaman en vez de
  `finish_saving`) que espera los guardados y, con `path` y `dirty`, escribe el rescate con la
  revisión base de la ventana; un estado de rescate pendiente al abrir (elección vigente, aviso de
  rescate viejo, aviso de rescate dañado) que bloquea las acciones de revisión hasta elegir; y la
  marca «borrar el rescate tras el próximo guardado bueno que deje la ventana limpia» después de
  Recuperar.

Diagrama (archify, se genera en `construir` o `revisar` si Jonnathan lo pide; aquí se describe):
flujo de dos carriles. Carril «cerrar»: on_close/on_quit → esperar guardados (Saver.wait, pánico →
E_INTERNO) → ¿path y dirty? → no: fin · sí: `api` escribir rescate → `rescue` → `Storage`
(sidecars que faltan, luego `<nombre>.redes.rescate` atómico). Carril «abrir»: `api::abrir` →
`api` leer rescate → ninguno: revisar · dañado: aviso y revisar · `revision_base` = revisión del
`.redes`: elección Recuperar/Descartar (bloquea revisión) · otra: Descartar/Conservar. Recuperar →
proyecto del rescate en la ventana, dirty, base = la del rescate → guardado bueno y limpio → borrar
rescate. Una flecha lateral: `project_io::save_in` (app y CLI) → lee citas del rescate → conserva
esos sidecars.

## Arquitectura
Sin desviaciones.
- `fachada-unica`: la app solo usa lo que `api` reexporta del rescate.
- `io-por-puertos`: el rescate va por `Storage`; la app no gana `std::fs` (borrar el rescate también
  es una función del núcleo).
- `canal-unico-de-cambios`: Recuperar sustituye el proyecto de la ventana como lo hace abrir (sesión
  nueva sobre el proyecto del rescate), sin `Comando` nuevo ni `Project::commit`. Sin `op` nuevo.
- `capas-sin-ciclos`: `rescue` depende de `project_io`, `model` y `storage`, y nadie del núcleo lo
  importa (solo `api`). Para que no haya ciclo `project_io` ↔ `rescue`, lo que la poda necesita del
  rescate (su nombre y sus citas) vive en `project_io`, y `rescue` usa las piezas internas que se
  extraen de `save_in` y `load_from` (ver Interfaces). La guardia `module_layers.rs` lo comprueba.

## Interfaces
Núcleo (nombres en inglés; reexportes en español en `api`, como `abrir`/`guardar`):
- `rescue::RescueFile { revision_base: u64, project: Project }` — lo leído y validado.
- `project_io::rescue_path(project_path: &Path) -> PathBuf` — `<nombre del .redes>.rescate`, sale
  solo de la ruta (vive en `project_io` porque la poda lo necesita; `rescue` lo usa).
- `rescue::write_rescue_in(storage, project: &Project, project_path: &Path, revision_base: u64) -> Result<(), RedesError>`
  — valida finitud, guarda terreno y ortofoto que no estén junto al `.redes` (mismo nombre que usaría
  el `.redes`), escribe las copias de elementos que falten, serializa
  `{"schema":"redes.rescate/1","revision_base":N,"proyecto":{…redes.project/10…}}` con las citas de
  `terrain_file::citing`/`ortho_file::naming`, y lo escribe con `Storage::write` (atómico). No borra
  nada.
- `rescue::read_rescue_from(storage, project_path) -> Result<Option<RescueFile>, RedesError>` —
  `Ok(None)` si no hay rescate; error con código existente si está dañado: `E_PROJ_SCHEMA` (otro
  esquema, de rescate o de proyecto), `E_FMT_PARSE` (JSON cortado), los de identidad y finitud de
  `load_from`. Sin código `E_*` nuevo: el golden de `redes esquema` no cambia.
- `rescue::remove_rescue_in(storage, project_path) -> Result<(), RedesError>`.
- `project_io::rescue_citations(storage, project_path)` (privada o `pub(crate)`): hashes de terreno
  y de ortofoto que cita un rescate vivo; «hay rescate pero no se lee» = no podar nada en ese guardado.
- Refactor previo dentro de `project_io`: extraer de `save_in` el paso «guardar sidecars y serializar
  con citas» a una función interna `pub(crate)` que comparten `save_in` y `write_rescue_in`, y de
  `load_from` el paso «validar y completar un proyecto leído» que comparten `load_from` y
  `read_rescue_from`. `save_in` y `load_from` no cambian de firma.
- `api` reexporta: `RescueFile as Rescate`, `rescue_path as ruta_de_rescate`,
  `write_rescue_in as escribir_rescate_en`, `read_rescue_from as leer_rescate_de`,
  `remove_rescue_in as borrar_rescate_en`, y las variantes en disco (`escribir_rescate`,
  `leer_rescate`, `borrar_rescate`) que usan `DiskStorage`.

App:
- `saving::Finished.result` sigue siendo `Result<(), RedesError>`; un pánico del escritor llega como
  `Err(E_INTERNO)` con el mensaje del pánico si es texto.
- `State::close_window(&mut self)` — lo llaman `on_close` y `on_quit`; idempotente (Windows puede
  llamar a los dos): reescribir el mismo rescate no daña nada.
- `State` gana: el estado del rescate al abrir (`RescueOffer`: ninguno / vigente con revisiones y
  número de cambios / viejo con ruta / dañado con ruta y motivo) y la marca de borrado tras guardar.
- Número de cambios mostrado = `rescate.proyecto.revision − revision_base`; «de la revisión N a la M».

Formato `redes.rescate/1` (contrato nuevo; se lista en ARCHITECTURE.md §Contratos en el ticket de
cierre): `schema`, `revision_base`, `proyecto`.

## Puntos de prueba
- Núcleo sobre `MemoryStorage` (pruebas del módulo `rescue` y de `project_io`): ida y vuelta del
  rescate, ortofoto pendiente (CA-08), archivos citados que sobreviven a `save_in` con otra superficie
  (CA-08), contenido sin identidad (CA-14), rescate dañado → error con código (base de CA-09).
- CLI con el binario `redes` real (`crates/redes-cli/tests/`): con un rescate al lado, una orden que
  cambia la superficie y guarda deja en disco los archivos que el rescate cita (CA-08).
- App en el `Runtime` sin ventana: `State::close_window` llamado directamente (CA-01…CA-03, CA-13),
  `State::open` con rescate vigente, viejo y dañado y pulsando los botones de la elección
  (CA-04…CA-07, CA-09), teclas con `rt.key` como en `keyboard.rs` (CA-10…CA-12). Escritor de prueba
  que entra en pánico con `Saver::with_writer` (CA-13).
- Prueba de feature `rescate` grabada con el grabador `rune` (`demos/rescate.app.json` y su guion).
- Mutación (`scripts/mutar.ps1 -Solo`), etiquetas reservadas por ticket: `rescate-nucleo` (01),
  `guardado-panico` (02), `atajos` (03), `rescate-cierre` (04: la decisión «escribir rescate»),
  `rescate-abrir` (05: «más nuevo»), `rescate-viejo` (06).

## Calidad
- **ARQ**: ver Arquitectura. Radio de impacto (codegraph): `project_io::save` tiene 19 llamadores en
  el núcleo, la app y la CLI (vía `api::guardar`/`guardar_en`); `save_in` no cambia de firma, así que
  solo cambia su comportamiento de poda (más conservador). `Saver` tiene 2 llamadores, ambos en
  `saving.rs`; `State::save`, `deshacer` y `rehacer` ya los llama la cinta. `finish_saving` solo lo
  llaman `on_close`/`on_quit` en `main()`.
- **SEG**: el rescate es entrada externa: se lee con la misma validación que un `.redes` (esquema,
  finitud, identidad, extremos de tramo, nombres de superficie) y uno dañado no se carga ni se borra.
  El nombre sale de la ruta del `.redes` (`rescue_path`), nunca del contenido. Las citas de terreno y
  ortofoto se resuelven junto al `.redes` como hoy (sin rutas nuevas).
- **DAT**: escritura atómica por `Storage::write`; el rescate nunca escribe el `.redes` ni borra
  archivos; `save_in` conserva lo que cita un rescate vivo (y todo si no puede leerlo). El rescate se
  borra solo en Descartar o tras el guardado bueno posterior a Recuperar. Sin migración: formato nuevo.
- **REN**: escribir el rescate cuesta lo que guardar el `.redes` sin terreno nuevo; `matches_hash`
  evita reescribir sidecars que ya están. Leer las citas de un rescate en cada `save_in` no relee el
  proyecto entero (solo el bloque de citas) y se mide. Cifras al banco y a docs/21 en el ticket de
  cierre.
- **FIA**: pánico del escritor → `E_INTERNO`, `dirty` intacto, la ventana viva; el cierre no entra en
  pánico (sin `unwrap`/`expect`, errores de escritura del rescate se tragan con un registro en la
  barra que ya no se verá: límite conocido de Rune). `close_window` idempotente.
- **UX**: la elección dice cuántos cambios, de qué revisión a cuál y qué hace cada botón; el aviso de
  rescate viejo dice dónde está, por qué no se recupera y que el próximo cierre con cambios lo
  reemplaza; el de dañado dice que no se pudo leer y dónde está. Los atajos son los de la cinta con
  sus avisos. Captura `--snap` de la elección (escena nueva o `--script`) según la plantilla de
  docs/18. docs/04 lista los atajos y el rescate.
- **PRU**: un test que nombra cada CA-NN; prueba de feature `rescate` en `check`; mutación sin
  sobrevivientes en las etiquetas de arriba. Tests existentes que cambian: ninguno (spec).
- **ING**: no aplica (no hay números de ingeniería).

## Riesgos
- **Dependencia de C4 (un solo escritor)**: C5 usa la «revisión base» de la ventana que introduce C4
  (la revisión del `.redes` abierta o guardada por última vez) y su guardado con revisión base, que da
  `E_PROJ_CAMBIO_EN_DISCO` tras Recuperar si el `.redes` cambió. → Los tickets 04, 05 y 06 se
  construyen sobre la rama con C4 ya integrado. Si C4 no llegara antes, el ticket 04 añade a `State` un
  campo mínimo `revision_base` (revisión al abrir y tras cada guardado bueno) y el integrador lo funde
  con el de C4 (pregunta 1 de la puerta 2).
- **Archivo compartido con C4: `crates/redes-app/src/saving.rs`**: C4 cambia la firma del escritor
  (recibe la revisión base) y su módulo de pruebas; el ticket 02 cambia `finish_running` y el `Drop`.
  → Cambios en funciones distintas; quien integre segundo rebasa. El escritor de prueba que entra en
  pánico (CA-13) usa la firma vigente al integrar.
- **Archivo compartido con C4: `crates/redes-core/src/project_io.rs`**: C4 añade cerrojo y
  comprobación de revisión en el guardado; el ticket 01 extrae piezas de `save_in`/`load_from` y suma
  las citas del rescate a la poda. → Conflicto textual probable en `save_in`. El orden recomendado es
  C4 primero; el ticket 01 conserva la poda después de la comprobación de C4 (la comprobación de C4
  ocurre antes de escribir nada; la protección del rescate, al podar).
- **Archivo compartido con C3 (contrato del dato) y C4: `crates/redes-core/src/api.rs`**: todos
  añaden reexportes. → Conflicto trivial de líneas; el integrador une las listas.
- **`crates/redes-core/src/error.rs` y el golden de `redes esquema`**: C3 y C4 los cambian; C5 no
  añade códigos (reutiliza `E_INTERNO`, `E_PROJ_SCHEMA`, `E_FMT_PARSE`). → Sin conflicto si se
  respeta; un revisor que pida un código nuevo para «rescate dañado» lo lleva a la puerta.
- **Registros centrales dentro de C5**: `scripts/mutar.ps1` (etiquetas, reservadas arriba; el archivo
  lleva BOM UTF-8), `State` en `main.rs` de la app (tickets 02–06), docs/02, docs/22, docs/04 y
  `docs/fabrica/features.md`. → Los tickets de app se integran en serie (04 → 05 → 06); 02 y 03 tocan
  `saving` y `keyboard` sobre todo y pueden ir en paralelo con 01; los documentos vivos solo los toca
  el ticket 07.
- **Rune podría pasar `Ctrl Z` de un campo con foco al `on_key` de la ventana**. → La prueba de CA-12
  lo decide; si falla, el ticket 03 mira el foco antes de deshacer (sin tocar `vendor/rune`).
- **El grabador de la app y un proyecto con archivo**: los guiones actuales usan `"proyecto": "demo"`
  (sin archivo, CA-02 no escribe rescate). → El ticket 07 prepara una copia temporal de un `.redes`
  con su rescate; si `demo.ps1` no admite una ruta, lo amplía (es herramienta, no producto).
- **Dos ventanas sobre el mismo `.redes`** comparten el nombre del rescate: fuera de alcance (spec).

## ADRs
- Ninguno. El formato `redes.rescate/1` y el comportamiento quedan como D148 en docs/22 con el commit
  del código (decidido por Jonnathan el 15/12) y en ARCHITECTURE.md §Contratos.

## Tickets
| # | Título | Bloqueado por | Modo |
|---|---|---|---|
| 01 | El núcleo escribe, lee y borra el rescate y ningún guardado borra lo que cita | — (C4 integrado recomendado, ver Riesgos) | AFK |
| 02 | Un pánico del guardado es un error y la ventana sigue viva | — | AFK |
| 03 | Guardar, deshacer y rehacer con Ctrl S, Ctrl Z y Ctrl Y | — | AFK |
| 04 | Cerrar con cambios sin guardar deja el rescate junto al `.redes` | 01, 02, C4 | AFK |
| 05 | Al abrir, la app ofrece Recuperar o Descartar un rescate vigente | 01, 04 | AFK |
| 06 | Un rescate viejo o dañado no se carga y la app dice por qué | 05 | AFK |
| 07 | Cierre: demo `rescate`, cifras y documentos | 03, 06 | AFK |
