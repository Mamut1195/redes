# Verify: Un solo escritor por `.redes` y manifiesto de la biblioteca bajo cerrojo

Ronda: 1 · Revisor: Claude (contexto limpio, solo lectura; sin compilar ni correr cargo, por la compilación en curso)
Commits: `33b3590`, `07e61a9`, `8e7b967`, `7c5c16c`, `31d1c81`, `49fbbe5` (rama `auditoria/p1`)

## Veredicto: APROBADO

Sin bloqueantes. Cinco observaciones (máximo de REVIEW.md), con destino. Límites de esta revisión:
no corrí `check`, la demo, la mutación ni los tests (otra compilación corre); me apoyo en el
`check -Completo` verde que declara `progress.md` y en la lectura del diff y de las pruebas. Las
observaciones 1 y 2 salen de leer el código y no las reproduje con el binario. No escribí en
`docs/fabrica/hallazgos.jsonl` (revisión de solo lectura): las observaciones de abajo están por
registrar con id `un-solo-escritor-r1-<DIM>-<NN>`.

## Criterios de aceptación

| CA | Implementación | Prueba | ¿Falla sin el arreglo? |
|---|---|---|---|
| CA-01 | `open_project` retiene antes de abrir y `run` guarda con la revisión abierta (`main.rs:656`, `:681`) | `un_escritor.rs::ca01_two_batches_at_once_keep_both_remarks` (3 rondas, revisión +2) | Sí: progress.md anota rojo (5 de 6 notas) |
| CA-02 | misma retención; el guardado borra el terreno viejo bajo cerrojo | `ca02_two_surveys_at_once_leave_the_terrain_of_the_last_save` (compara con el terreno de cada orden a solas, abre el `.redes`, archivo existe) | Sí: rojo con `E_TIN_INVALIDO` |
| CA-03 | `Saver::opened_at` + `guardar_si_no_cambio`; aviso por código en `apply_save` (`redes-app/main.rs:471`, `changed_on_disk_notice`) | `redes-app` `ca03_a_save_over_a_redes_another_process_saved_is_refused` (bytes del `.redes`, ambas revisiones, «no se guardó nada», sigue sucio, observación en memoria) | Sí (progress.md) |
| CA-04 | `refuse_if_changed` corre antes de `save_in` (`project_io.rs`, `save_held`) | `ca04_a_refused_save_leaves_every_file_beside_the_redes` (carpeta idéntica byte a byte, abre con terreno) y núcleo `ca10…` (MemoryStorage con terreno y ortofoto) | Sí |
| CA-05 | `Saver.base = running.revision` al terminar bien, antes de `start(next)` | `saving::ca05…` (secuencia (rev, base) exacta) y `ca05_the_window_saves_again…` | Solo la de `saving`, vía mutaciones `app-base-*`; la de la ventana pasa también sin el arreglo (lo admite el implementador; la base solo sube) |
| CA-06 | `revision_on_disk`: `NotFound` → `None` (escribe); cabecera ilegible → error de lectura | `ca06_a_removed_redes_is_written…` y núcleo `a_head_that_is_not_a_project_refuses_the_save` / `a_missing_redes_is_written` | Sí, con el escritor viejo falla CA-06 (progress.md) |
| CA-07 | `ProcessLock::acquire` + `HolderWatch` por ficha de dueño; plazo 10 s con el mismo dueño; pista `io_hint` | `ca07_a_command_waits…` y `ca07_one_same_holder_past_ten_seconds…` (salida 7, nombra `p.redes.cerrojo`, hint, bytes intactos); núcleo `a_chain_of_short_project_holds_does_not_time_out` | Sí |
| CA-08 | cerrojo del SO (`File::try_lock`), lo suelta el sistema | `ca08_a_dead_holder_does_not_block` (hijo muerto con `kill`) y núcleo `a_process_that_dies_holding…` | Sí por construcción: con `FileLock` (create_new) quedaría bloqueado |
| CA-09 | `open_project(.., dry)` no retiene | `ca09_a_dry_run_does_not_wait_for_the_holder` (no espera al dueño, bytes intactos) | Sí |
| CA-10 | `save_if_unchanged` / `save_held` sobre `Storage` | `project_io::hold_tests::ca10…` y `library_pin/tests.rs` (MemoryStorage, mensaje con ambas revisiones, almacenamiento idéntico) | Sí |
| CA-11 | `library_manifest::import_piece` con `update_under_lock_in` | `manifiesto_bajo_cerrojo.rs::ca11_two_imports_at_once_keep_both_pieces` y el núcleo en memoria | Sí: rojo ronda 3 (pierde una pieza) |
| CA-12 | poda movida a `Answer::ReportThenPrune` tras el guardado (`main.rs:696`); `prune_stale_pieces` usa el proyecto guardado | `ca12_a_failed_save_after_a_bake_keeps_the_pieces_the_redes_cites` (`.redes` de solo lectura) | Sí |
| CA-13 | CLI solo despacha a `api::biblioteca` | `ca13_the_cli_never_writes_a_manifest` (recorre fuentes) | Sí: 7 líneas con la CLI vieja |
| CA-14 | fila `ProjectChangedOnDisk` (CONFLICT=5) y descripción nueva de `IoLocked` en `error.rs` | golden `golden_esquema__esquema.snap` (código, descripción, salida 5; `E_IO_BLOQUEADO` ampliada, salida 7) | Sí |

Pruebas guardia de arquitectura: `canal.rs` actualizada (una sola llamada a `guardar_retenido`, y
prohíbe `guardar(`, `guardar_en(`, `guardar_si_no_cambio(` en la CLI); es el cambio previsto por la spec
("Tests existentes que cambian"). No vi tests ajenos borrados ni apagados.

## Adversarial: lo que intenté romper y no cedió

- Carrera CLI+CLI: el cerrojo se toma antes de `abrir` y se suelta al volver `run` (después de guardar
  y de podar), así que abrir-aplicar-guardar-podar es una sola sección.
- CLI+app: la app toma el cerrojo solo al escribir y compara la revisión con la cabecera bajo el
  cerrojo; una orden larga de la CLI hace esperar a la app hasta 10 s y luego sale `E_IO_BLOQUEADO`
  en la barra («No se pudo guardar»), sin perder cambios.
- Cerrojo tras pánico o salida temprana: lo suelta el SO al morir el proceso; `Drop` borra la ficha
  del dueño antes de desbloquear (no pisa la del siguiente). La ficha huérfana de un muerto la
  sobrescribe el siguiente dueño y no bloquea (no se lee para decidir nada si el cerrojo se toma).
- `.redes.cerrojo` huérfano: queda vacío por diseño; no bloquea (el bloqueo es del SO, no del archivo).
  `.gitignore` cubre `*.redes.cerrojo*`. Ningún limpiador de terreno lo confunde con un sidecar
  (los sidecars acaban en `.redes-terreno|redes-teselas`).
- Rename atómico con otro proceso leyendo: el guardado ya era por rename; `revision_on_disk` abre
  con el cerrojo tomado y solo lee la cabecera.
- «Guardar como» en la app: no existe (`State.path` fijo), así que no hay base vieja tras cambiar de ruta.
- Poda: usa `in_use` del proyecto ya guardado y corre bajo el mismo cerrojo; no quita una pieza que
  el `.redes` en disco cita. (Otros proyectos que compartan la misma carpeta de biblioteca ya perdían
  piezas antes: preexistente.)
- Docs: D147 (docs/22:149), docs/04 (sección de cerrojo y filas de «Qué hacer si») y la descripción
  de los códigos coinciden con el comportamiento del código (la espera con el mismo dueño, salida 5 y 7,
  `--dry-run` sin cerrojo, ficha `pid.n` sin usuario ni máquina, `.cerrojo` vacío que no se borra).

## Observaciones (máximo 5)

1. **Una orden sobre un proyecto inexistente deja archivos y carpetas.** `redes-cli/src/main.rs:1562-1569`
   retiene antes de `abrir`, y `ProcessLock::acquire` (`redes-core/src/atomic_file.rs`, `create_dir_all`
   del padre y `OpenOptions::create`) crea `<ruta>.cerrojo` y las carpetas que falten aun cuando el
   `.redes` no existe. Escenario: `redes -p carpeta-mal-escrita/x.redes objeto lista` termina con
   `E_IO_NOT_FOUND` pero crea la carpeta y `x.redes.cerrojo` (vacío, no se borra y el `.gitignore` solo lo
   cubre si el nombre acaba en `.redes`). Severidad: media (FIA/DAT, no bloquea: ninguna entrada de la
   lista «Bloquea»; ensucia disco, no daña el proyecto). Cierre mínimo: comprobar que el `.redes`
   existe antes de retener (o no crear el directorio padre en `acquire`). No reproducido con el binario.
2. **Órdenes de solo lectura fallan donde antes funcionaban: carpeta de solo lectura o sistema de
   archivos sin bloqueo.** La retención es obligatoria sin `--dry-run` (decisión de la spec: la CLI no
   tiene lista de órdenes que escriben), pero `acquire` devuelve error si no puede crear el `.cerrojo`
   (`io_at`) o si `try_lock` da `TryLockError::Error` (`atomic_file.rs`, rama `Error(e)`). Escenario:
   un revisor abre un proyecto de un recurso de red o unidad de solo lectura y `proyecto info` o
   `objeto lista` ya no corren (`E_IO_PERMISSION`/`E_IO_FALLO`) salvo con `--dry-run`, que no lo dice
   ninguna pista. Severidad: media (FIA; Windows con rutas de red). Destino: ticket nuevo o nota en
   docs/04 (la pista de `E_IO_PERMISSION` podría sugerir `--dry-run`); decisión de Jonnathan si
   se degrada a sin cerrojo en solo lectura. No reproducido.
3. **`import_piece` escribe el `.glb` fuera del cerrojo del manifiesto.** `redes-core/src/library_manifest.rs`
   (`storage.write(&file, ..)` antes de `update_under_lock_in`). CA-11 pide piezas distintas y se
   cumple; con el mismo id en dos órdenes a la vez, el `.glb` puede ser de una y la entrada
   (`bytes`, `triangulos`, medidas) de la otra. Severidad: baja (caso no pedido por la spec; mismo id
   a la vez). Destino: ROADMAP/backlog (docs/18) o descartada si el id repetido se considera uso erróneo.
4. **Registro de hallazgos editado en sitio.** `49fbbe5` cambia las líneas existentes
   `auditoria-adopcion-r0-DAT-01` y `…-ARQ-03` de `abierto` a `cerrado`; `docs/fabrica/clases.md`
   (sección Cierre) pide una línea de cierre nueva y la fábrica dice que no se edita una línea ya
   escrita. Además el implementador cierra su propio hallazgo antes de la revisión. Severidad: baja
   (forma/proceso). Cierre mínimo: restaurar las dos líneas y añadir sus líneas de cierre cuando este
   `verify.md` quede aprobado (las escribe el revisor en el triage).
5. **Tras un rechazo la ventana queda atascada hasta reabrir.** `saving.rs`: la base no se mueve en un
   guardado rechazado (lo prueba `ca05_a_good_save_moves_the_base…`), así que todo Guardar siguiente
   vuelve a fallar con `E_PROJ_CAMBIO_EN_DISCO` mientras el `.redes` en disco no vuelva a la base. Es
   lo que la spec deja fuera («guardar de todos modos», fusión, rescate de C5). Severidad: info.
   Destino: C5 (rescate al cerrar) y su spec debe decir cómo sale la ventana de este estado.

## Hecho cuando

APROBADO. Siguiente: `/entregar` · lanza: Jonnathan · puerta pendiente: 3 · estado en: `progress.md`.
Antes de entregar: pasar `hallazgos.py validar` tras registrar las observaciones y las líneas de cierre
de DAT-01 y ARQ-03; volver a correr `check -Completo` y regrabar la demo si se toca código por la
observación 1 o 2.

## Ronda 3

Revisor independiente de contexto limpio, solo lectura (sin compilar ni correr pruebas). Diff: `18ca052`
(C4-R3).

### Veredicto: APROBADO

`18ca052` cierra el hallazgo: con `Hold::Refused` ya no corre ninguna orden que escriba un archivo.

Lo que comprobé:
- **`writes_files_while_running`** (`crates/redes-cli/src/main.rs`, función nueva tras `refused_without_lock`)
  nombra todas las variantes de `Cmd` sin comodín: `Esquema`, `Capacidades`, `Ficha`, `Validar`,
  `Aplicar`, `Objeto`, `Importar`, `Superficie` (false); `Cantidades` (solo con `--csv`), `Perfil` y
  `Acta` (solo con `--salida`), `Vista`, `Exportar` (true); `Biblioteca` (true salvo `Aplicar`);
  `Proyecto` (true salvo `Info` y `Aprobar`). Las únicas escrituras de archivo propias en
  `crates/redes-cli/src` (`std::fs::write`/`rename`/`copy`) están en `perfil.rs`, `vista.rs`, `diff.rs`,
  `exportar_*.rs`, `hornear.rs`, `loose_element.rs` y `cantidades.rs` (CSV), y todas caen en una rama que
  devuelve true o corre sin proyecto. `acta` sin formato deducible falla antes de escribir.
- **Órdenes que siguen** (`validar`, `aplicar`, `objeto`, `importar`, `superficie`, `biblioteca aplicar`):
  no hay `std::fs::write/create/copy/rename` en `validar.rs`, `aplicar.rs`, `observaciones.rs`,
  `superficie.rs`, `reimportar.rs` ni `aplicar_modelo.rs`; cambian el proyecto por `api::aplicar` y las
  guarda el único `save` de `run`, que ya falla con `refused_without_lock` si la revisión cambió.
- **Poda**: `hornear::prune` solo se alcanza desde `run` y ahora exige `Hold::Taken`; con `--dry-run`
  `bake_project` no registra poda (`hornear.rs:406`), así que el cambio de la condición no altera ese caso.
  `hornear` sin proyecto (`--catalogo`/`--parametros`) no devuelve `ReportThenPrune` y no depende del cerrojo.
- **La prueba** `a_command_that_writes_files_does_not_run_without_the_lock`
  (`crates/redes-cli/tests/un_escritor.rs`) fallaría sin el arreglo: sin él `vista`, `cantidades --csv` y
  `exportar geojson` escribían en `salidas/` aunque el cerrojo fuera `Refused` (la aserción de código 7 y
  la de «no escribió» se rompen). La parte de `hornear` también compara los archivos de la carpeta antes
  y después. Además se añadieron mutaciones en `scripts/mutar.ps1`; no las corrí.

### Observaciones (2 de 5, bajas)
1. **Sobre-bloqueo de lecturas de `biblioteca` y `proyecto`.** `main.rs` (`writes_files_while_running`):
   `Cmd::Biblioteca { cmd } => !matches!(cmd, Aplicar)` y `Cmd::Proyecto` salvo `Info`/`Aprobar` devuelven
   true para subórdenes que solo leen. Hoy no importa: esas rutas corren sin proyecto en `run_without_project`
   o no llegan con `Hold::Refused`. Es seguro (falla cerrado) pero el texto de `WITHOUT_LOCK_HINT` lista
   «biblioteca hornear» como la única; si una suborden de lectura de `biblioteca` pasa a requerir proyecto,
   quedará bloqueada sin necesidad. Destino: ROADMAP.
2. **La prueba de `hornear` depende de que falle por otro motivo sin el arreglo.** El ejecutable de
   Blender es falso (`Z:/no-blender-here/...`) y se pide `E_IO*`: sin el arreglo la orden puede fallar
   también con un `E_IO*` distinto y la aserción de «no escribió» es la que discrimina. Fortalecer
   comprobando el mensaje del cerrojo (`.cerrojo`) en el diagnóstico. No bloquea.

## Ronda
Ronda 3 de 3 de C4: APROBADO. Siguiente: `/entregar` (lo lanza Jonnathan, puerta 3).
