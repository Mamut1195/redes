# Plan: Un solo escritor por `.redes` y manifiesto de la biblioteca bajo cerrojo

Spec: ./spec.md (aprobada por Jonnathan el 15/12, puerta 1)

## Diseño
El cambio vive en el núcleo y se ofrece por `api`; la CLI y la app solo lo llaman (ADR 0002,
puertos y adaptadores). Cuatro piezas:

1. **Cerrojo de proyecto en el puerto `Storage`.** Hoy `Storage::lock` usa `FileLock`
   (`atomic_file.rs:79`): un archivo creado con `create_new` que nadie toma si su dueño murió, a
   propósito (comentario de `FileLock::acquire`). CA-08 pide lo contrario para el `.redes`, así que el
   proyecto lleva su propio cerrojo y el del manifiesto no cambia (lo usan `shared_cleanup` y
   `redes biblioteca limpiar`, que ya limpia los cerrojos de procesos muertos).
   - Mecanismo (lo elige `plan`, spec §Decisiones): **cerrojo del sistema operativo** sobre un archivo
     de cerrojo junto al `.redes`, con `File::try_lock` de la biblioteca estándar (estable desde Rust
     1.89; la máquina tiene 1.95). El sistema lo suelta cuando el proceso muere, así que un muerto no
     bloquea y dos vivos nunca lo «heredan» a la vez. No hace falta tabla de procesos en el núcleo.
   - La espera y el plazo son los de `FileLock` (`LOCK_TIMEOUT` = 10 s, reintento cada 20 ms; esperar
     mientras pasa de mano no cuenta). En Windows el bloqueo del SO impide leer el archivo bloqueado,
     así que la ficha del dueño (`proceso.n`, como `hold_token`) va en un archivo aparte, legible,
     que el dueño escribe al tomar el cerrojo y borra al soltarlo; el que espera la lee para medir
     «el mismo dueño».
   - El archivo bloqueado **no se borra** al soltar: borrarlo abre la carrera clásica (un tercero
     crea uno nuevo mientras otro espera sobre el viejo). Queda un archivo vacío junto al `.redes`
     (pregunta 1 de la puerta 2). D2: ninguno de los dos archivos guarda usuario ni máquina.
   - Nombre: sale de la ruta del `.redes` (SEG), nunca del contenido.
   - `MemoryStorage` lo simula: lleva la cuenta de las rutas retenidas y una segunda retención de la
     misma ruta mientras vive la primera falla al instante con `E_IO_BLOQUEADO` (sin esperar).
2. **Revisión en disco y guardado con revisión base** (`project_io`). Una lectura acotada de la
   cabecera del `.redes` (los campos `schema` … `revision` van antes que el terreno y los objetos,
   `model.rs:613-624`) da la revisión sin construir el proyecto. El guardado retenido compara esa
   revisión con la abierta **antes** de escribir nada (terreno, ortofoto, copias de elementos,
   `.redes`): si no coinciden, `E_PROJ_CAMBIO_EN_DISCO`; si el archivo no existe, escribe; si su
   cabecera no se lee como proyecto, devuelve ese error y no escribe. Después llama a `save_in` tal
   cual (atómico, rechazo de no finitos).
3. **Bordes.**
   - CLI: `run` retiene el proyecto antes de abrirlo (salvo `--dry-run`) y lo suelta al terminar; el
     único `save` guarda con la retención y la revisión abierta. Las órdenes que crean proyecto pasan
     por el mismo `save`, que retiene, no compara (no hay revisión abierta) y escribe. Una retención
     que vence da el sobre `E_IO_BLOQUEADO` (salida 7) sin abrir el proyecto.
   - App: el `Saver` guarda la **revisión base** (la del proyecto al construir la ventana) y se la
     pasa al escritor al **arrancar** cada guardado (no al pedirlo: un pedido en cola usa la base que
     dejó el guardado anterior). Un guardado bueno la sube a la revisión de su instantánea. El
     escritor por defecto es «guardar si no cambió» de la fachada (retiene, compara, escribe, suelta).
     `apply_save` reconoce `E_PROJ_CAMBIO_EN_DISCO` por su código y escribe el aviso de la barra; la
     ventana sigue sucia.
4. **Manifiesto de la biblioteca del proyecto en el núcleo** (`api::biblioteca`). Tres funciones
   sobre `Storage`, todas con `Biblioteca::update_under_lock_in` (relee, cambia y escribe atómico):
   importar una pieza (normaliza el `.glb`, lo escribe atómico y la añade), registrar piezas
   horneadas (añade, nunca poda; sirve a la biblioteca del proyecto y a la compartida, y sustituye a
   `record_pieces` y `record_in_manifest` de `hornear.rs`) y podar piezas viejas de una receta frente
   al proyecto ya guardado. La CLI despacha: `biblioteca importar` llama a la primera; `hornear`
   registra antes de guardar y pide la poda a `run`, que la ejecuta **solo si el guardado entró** (o
   si no hubo nada que guardar), todavía con el `.redes` retenido, así que el proyecto en memoria es
   el del disco.

### Diagrama (no generado; describir para archify en `construir` si se pide)
Secuencia «guardar con revisión base», tres carriles: **CLI** (`run`: retener → abrir → aplicar →
`save` → poda → soltar), **App** (botón Guardar → `Saver` hilo → escritor con base → `apply_save`),
**Núcleo** (`api` → `project_io`: retener por `Storage` → revisión en disco → ¿igual a la base? →
sí: `save_in` (terreno, ortofoto, copias, `.redes`) / no: `E_PROJ_CAMBIO_EN_DISCO` sin escribir).
Un cuarto carril **Disco** con el archivo de cerrojo (bloqueo del SO), la ficha del dueño y el
`.redes`. No cambian módulos ni esquema; por eso no es obligatorio.

## Arquitectura
Sin desviaciones.
- `fachada-unica`: todo lo nuevo se reexporta elemento a elemento en `api` (raíz y `api::biblioteca`).
- `io-por-puertos`: el cerrojo del SO vive en `atomic_file` (ya exento) y se ofrece por `Storage`;
  la lectura de cabecera y las funciones de manifiesto leen y escriben por `Storage`.
- `canal-unico-de-cambios`: la CLI sigue guardando en un solo `save`; la guardia `canal.rs` pasa a
  contar la nueva función de guardado retenido (sigue exigiendo una, y cero `api::guardar(` en la
  CLI). Cambio listado en la spec, «Tests existentes que cambian».
- `capas-sin-ciclos`: `project_io` ya depende de `storage` y `atomic_file`; `biblioteca` ya depende
  de `storage`; las funciones de manifiesto nuevas que leen el proyecto guardado usan `model`, capa
  inferior. Sin aristas nuevas hacia arriba.
- Desviación conocida «la CLI usa `std::fs`»: baja el uso para el manifiesto en `main.rs` y
  `hornear.rs`; los dos archivos siguen en la lista por otros usos (leer el `.glb` de entrada, el
  archivo de trabajos de Blender), así que la fila no cambia de archivos.

## Interfaces
Nombres en inglés (D13) en el núcleo; los alias de la fachada siguen la costumbre de `api`
(`abrir`, `guardar`).

Núcleo:
- `atomic_file::ProcessLock` — `acquire(target: &Path, timeout: Duration) -> Result<ProcessLock, RedesError>`;
  se suelta al soltarse el valor (y el SO lo suelta si el proceso muere). Error al vencer:
  `IoLocked`, nombrando el archivo de cerrojo y diciendo que lo retiene el mismo dueño.
- `Storage::lock_project(&self, project: &Path) -> Result<StorageLock, RedesError>` (método nuevo del
  puerto; `DiskStorage` con `ProcessLock`, `MemoryStorage` con la simulación). `StorageLock` gana la
  variante interna; su forma pública no cambia.
- `project_io::revision_on_disk(storage: &dyn Storage, path: &Path) -> Result<Option<u64>, RedesError>`
  — `None` si no existe; error de lectura o de esquema si la cabecera no es de proyecto.
- `project_io::ProjectHold` (retiene la ruta mientras vive) y
  `project_io::hold(storage: &dyn Storage, path: &Path) -> Result<ProjectHold, RedesError>`.
- `project_io::save_held(storage: &dyn Storage, hold: &ProjectHold, p: &Project, opened: Option<u64>) -> Result<(), RedesError>`
  — con `Some(base)` compara; con `None` (proyecto recién creado) no compara.
- `project_io::save_if_unchanged(storage: &dyn Storage, p: &Project, path: &Path, opened: u64) -> Result<(), RedesError>`
  — retiene, `save_held`, suelta (la app).
- `error.rs`: fila `ProjectChangedOnDisk => "E_PROJ_CAMBIO_EN_DISCO", CONFLICT, …` con la descripción
  de la spec; descripción de `IoLocked` ampliada al cerrojo del `.redes`. Mensaje: «el .redes en disco
  está en la revisión R y se abrió en la B; otro proceso lo guardó después; no se escribió nada».
- `biblioteca` (o un módulo hermano si `biblioteca.rs` crece):
  - `import_piece(storage, folder: &Path, glb: &[u8], piece: PieceRequest) -> Result<Entrada, RedesError>`;
    `PieceRequest { id, family, subtype, dn_mm, scale, licence, author, breakdown, no_breakdown }`.
  - `record_baked_pieces(storage, folder: &Path, recipe: &LoadedRecipe, sets: &BTreeMap<String, ParamSet>) -> Result<(), RedesError>`.
  - `prune_stale_pieces(storage, folder: &Path, recipe: &LoadedRecipe, saved: &Project) -> Result<usize, RedesError>`
    — quita las entradas con el prefijo de la receta que el proyecto guardado no cita.

Fachada (`api`): `retener_proyecto` (= `hold`), `ProyectoRetenido` (= `ProjectHold`),
`guardar_retenido` (= `save_held`), `guardar_si_no_cambio` (= `save_if_unchanged`),
`revision_en_disco` (= `revision_on_disk`); en `api::biblioteca`: `import_piece`, `PieceRequest`,
`record_baked_pieces`, `prune_stale_pieces`. `api::guardar` y `guardar_en` se quedan (pruebas, banco,
demos).

CLI: `save(p, path, command, base)` con `base` = retención y revisión abierta, o «proyecto nuevo»;
`Answer` gana una forma de pedir la poda tras guardar (`hornear`).

App: `saving::Writer = Arc<dyn Fn(&Project, &Path, u64) -> Result<(), RedesError> + Send + Sync>`;
`Saver::opened_at(revision: u64)` en lugar de `Saver::default()` al construir el estado.

## Puntos de prueba
- Núcleo, `MemoryStorage` (pruebas de `project_io` o `tests/` del núcleo): CA-10; rechazo antes de
  escribir cualquier archivo; archivo ausente escribe; cabecera ilegible no escribe; revisión leída
  sin construir el proyecto (un `.redes` cuyo cuerpo tras `revision` está cortado da su revisión).
- Núcleo, disco: `ProcessLock` — proceso hijo (el binario de pruebas reinvocado) que toma el cerrojo y
  se mata → el siguiente lo toma al instante (prueba de abuso de la premisa del SO); cadena de 8
  retenciones cortas no vence; mismo dueño > 10 s vence con el archivo nombrado.
- CLI con el binario real (`crates/redes-cli/tests/`, archivo nuevo de la feature): CA-01, CA-02,
  CA-07, CA-08 y CA-09 con procesos en paralelo; el que retiene en CA-07 y CA-08 es un proceso hijo
  que toma el cerrojo por la fachada. CA-11 (dos `biblioteca importar`), CA-12 (hornear desde la caché
  sin Blender con un `.redes` en el que el guardado falla, p. ej. con un no finito o con la carpeta de
  terreno de solo lectura) y CA-14 (golden de `esquema`).
- CA-13: prueba guardia en `redes-cli/tests` que recorre `src` y falla si la CLI escribe un
  manifiesto (`.guardar(` o `guardar_en(` sobre una `Biblioteca`, `update_under_lock`, `insertar(`,
  `piezas.retain`), con una violación sembrada comprobada.
- App, `Runtime` sin ventana y módulo de pruebas de `saving.rs`: CA-03 … CA-06 contra un `.redes` en
  una carpeta de prueba que otro guardado de la fachada cambia entre medias.
- Mutación (`scripts/mutar.ps1 -Solo`): la comparación de revisión, el «archivo ausente escribe», el
  orden comprobar-antes-de-escribir y la poda solo tras guardar; cero sobrevivientes.

## Calidad
- **ARQ** — ver Arquitectura. Radio de impacto (codegraph): `save_in` 3 llamadores (`project_io`,
  `api`, pruebas de `library_pin`) — no cambia, se envuelve; `Storage` es un trait con 2
  implementaciones en el núcleo (`DiskStorage`, `MemoryStorage`) y ninguna fuera: añadir un método no
  rompe llamadores; `StorageLock` 4 referencias (`api`, `storage`); `update_under_lock_in` 3
  llamadores (`shared_cleanup`, `biblioteca`) — no cambia; `record_pieces` 1 llamador
  (`hornear::from_project`) y `biblioteca_importar` 1 (`main.rs`) — se vacían hacia el núcleo;
  `Saver::default` 1 llamador (estado de la app) más las pruebas de `saving.rs`.
- **SEG** — nombre del cerrojo derivado de la ruta del `.redes`; la cabecera se lee con el mismo
  rechazo de esquema que `load_from`; sin entradas nuevas. `import_piece` hereda la validación de
  `normalizar_glb`; el `id` sigue saliendo de `slug`.
- **DAT** — la comparación ocurre bajo el cerrojo y antes de la primera escritura; la poda solo tras
  un guardado bueno y contra el proyecto guardado; manifiesto siempre por `update_under_lock_in`
  (atómico). Sin cambio de formato del `.redes` (`redes.project/10`) ni migración.
- **REN** — la revisión se lee de la cabecera, sin deserializar terreno ni objetos (prueba con cuerpo
  cortado). Cifra: guardar con y sin comprobación en el banco de 50 000 tramos (release), a docs/21
  con la diferencia medida.
- **FIA** — plazo de 10 s con el mismo dueño y error con el archivo nombrado; un muerto no bloquea (SO);
  la operación sigue todo o nada (`save_in` intacto). Fallo de la poda tras un guardado bueno: el
  `.redes` ya está bien; el sobre lo dice (pregunta 4).
- **UX** — barra de la app: «el .redes cambió en disco (revisión R; esta ventana abrió la B): no se
  guardó nada; sus cambios siguen en la ventana». Pista de la CLI para `E_PROJ_CAMBIO_EN_DISCO`:
  volver a correr la orden. Una orden que espera no imprime nada distinto del sobre final.
- **PRU** — un test por CA-NN que lo nombra; procesos reales para CA-01, CA-02, CA-11; mutación sin
  sobrevivientes en la comprobación; guardia CA-13 con siembra; prueba de feature y demo
  `un-escritor`.

## Riesgos
- **Integración con C5 (cerrar sin perder)**, que corre en paralelo: toca `saving.rs` (pánico del
  guardado como `E_INTERNO`), `apply_save`/`finish_saving` de la app y `project_io::save_in`
  (no borrar lo que cita un rescate), y **depende** de la revisión base de C4 (su spec: «Recuperar pone
  como revisión base de la ventana la del rescate» y compara `revision_base` con la revisión en disco).
  → C4 se integra **antes** que C5 en la rama; C5 debería reutilizar `revision_en_disco` y
  `Saver::opened_at` en vez de leer el `.redes` entero o duplicar la base. Quien integre segundo
  rehace sobre la firma nueva de `Writer`.
- **Integración con C3 (contrato del dato)**: los dos cambian el golden
  `golden_esquema__esquema.snap` (C3: descripción de `E_FMT_CAMPO` y `W_IFC_ETAPA_ILEGIBLE`; C4:
  `E_PROJ_CAMBIO_EN_DISCO` y `E_IO_BLOQUEADO`) y los dos añaden o tocan filas de `error.rs`.
  → el segundo en integrarse se pone al día con la rama y regenera el snapshot (`cargo insta`),
  revisando que el diff del golden traiga solo sus filas más las del otro.
- **Ticket 02 y 04 tocan `run` de la CLI** (`main.rs`). → 04 bloqueado por 02.
- **Órdenes largas con el cerrojo**: `hornear`, `exportar blender` o una topografía grande retienen el
  `.redes` más de 10 s; otra orden sobre el mismo `.redes` (o la app al guardar) termina con
  `E_IO_BLOQUEADO`. Es lo que fija la spec (CA-07), pero cambia la experiencia del agente que corre
  órdenes en paralelo (pregunta 3).
- **Premisa del SO** (el cerrojo se suelta al morir el proceso; `try_lock` es exclusivo entre
  procesos en Windows) → la refuta o confirma la prueba de abuso del ticket 01 (hijo matado con el
  cerrojo; dos hijos que compiten); si falla, se vuelve a `plan`.
- **Pruebas lentas**: CA-07 espera 10 s reales. → una sola prueba la paga; el resto usa retenciones
  cortas.
- **Lectura de cabecera frente a CA-06**: un `.redes` con la cabecera sana y el cuerpo roto da su
  revisión y se sobrescribe (pregunta 2).

## Preguntas para la puerta 2
1. ¿Vale que quede un archivo de cerrojo vacío junto a cada `.redes` después de soltarlo (borrarlo
   abre una carrera)? La ficha del dueño sí se borra al soltar.
2. CA-06 «no se puede leer como proyecto»: el plan lo lee como «su cabecera no es de proyecto» (texto
   suelto, otro esquema, sin `revision`), porque REN prohíbe releer el proyecto entero. Un `.redes`
   con la cabecera sana y el cuerpo roto se sobrescribiría. ¿Correcto?
3. Una orden larga (`hornear`, `exportar blender`, topografía grande) retiene el `.redes` más de 10 s:
   otra orden sobre el mismo `.redes`, o el Guardar de la app, termina con `E_IO_BLOQUEADO`. ¿Se
   acepta así (lo dice CA-07) o se quiere otra regla para esas órdenes?
4. Si la poda tras hornear falla después de un guardado bueno: el plan propone que el sobre falle
   con el error de E/S y una pista que diga que el `.redes` sí se guardó y que la poda se repite en el
   siguiente `hornear`. ¿O un sobre `ok:true` con aviso (exigiría un `W_*` nuevo en el catálogo)?

## ADRs
- Ninguno nuevo. La decisión es D147 (propuesta en la spec), que se registra en docs/22 con el commit
  del código e incluye el mecanismo de cerrojo elegido aquí.

## Tickets
| # | Título | Bloqueado por | Modo |
|---|---|---|---|
| 01 | Guardar con revisión base y cerrojo de proyecto en el núcleo | — | AFK |
| 02 | La CLI retiene el `.redes` de abrir a guardar | 01 | AFK |
| 03 | La app rechaza guardar sobre un `.redes` que cambió en disco | 01 | AFK |
| 04 | El manifiesto de la biblioteca del proyecto, desde el núcleo y bajo cerrojo | 02 | AFK |
| 05 | Cierre: demo, cifra del banco, decisión y documentos | 02, 03, 04 | AFK |

Registros centrales: `error.rs`, el golden de `esquema` y la raíz de `api` solo los toca 01;
`api::biblioteca` solo 04; `run` de la CLI 02 y luego 04 (en serie). 02 y 03 pueden ir en paralelo.
