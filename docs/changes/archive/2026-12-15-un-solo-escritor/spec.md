# Spec: Un solo escritor por `.redes` y manifiesto de la biblioteca bajo cerrojo

Estado: entregada
Épica: P1 de la [auditoría de adopción](../../../audits/2026-12-15-adopcion/auditoria.md), cambio C4
(hallazgos DAT-01, ARQ-03).

## Problema
- Dos escritores sobre el mismo `.redes` se pisan sin aviso (DAT-01). Ni la CLI ni la app bloquean el
  `.redes`, y la revisión que se abrió nunca se compara con la que hay en disco. (a) La app tiene el
  proyecto abierto, un agente corre `redes objeto observar` y guarda; el revisor pulsa Guardar y la
  app pisa la observación del agente; las dos respuestas dicen `ok:true`. (b) Dos procesos cambian la
  superficie a la vez: cada uno borra el archivo de terreno del otro y el `.redes` final cita un
  archivo borrado y no abre (`E_TIN_INVALIDO`).
- El manifiesto de la biblioteca del proyecto se lee, cambia y escribe en la CLI, en dos variantes y
  sin cerrojo (ARQ-03): dos `redes biblioteca importar` a la vez pierden una pieza, la escritura no
  es atómica, y si el guardado del `.redes` falla después de hornear, el manifiesto ya podó piezas que
  el `.redes` en disco sigue citando.

## Solución
1. **Cerrojo del `.redes` en la CLI.** Toda orden que abre un proyecto (salvo `--dry-run`, que no
   escribe) toma el cerrojo del `.redes` antes de abrirlo y lo suelta después de guardar o de
   decidir que no guarda: abrir, aplicar y guardar ocurren sin que otro escritor se meta en medio.
   Otra orden que llega mientras tanto espera; las órdenes que crean un proyecto lo guardan también
   bajo el cerrojo.
2. **Cerrojo y revisión en el guardado de la app.** El guardado en segundo plano de la app toma el
   cerrojo del `.redes` solo mientras escribe. Bajo el cerrojo, antes de escribir nada (ni el
   `.redes` ni los archivos de terreno, ortofoto o copias de elementos), comprueba que la revisión en
   disco es la que la ventana abrió o guardó por última vez. Si no lo es, rechaza con el código
   nuevo `E_PROJ_CAMBIO_EN_DISCO` y no escribe nada; la ventana conserva sus cambios y sigue con
   «cambios sin guardar».
3. **La misma comprobación en la CLI.** El guardado de la CLI hace la misma comprobación (con el
   cerrojo tomado desde la apertura solo falla ante un escritor que no lo respetó).
4. **El núcleo ofrece el guardado con revisión base.** La fachada da una forma de guardar que recibe
   la revisión con la que se abrió el proyecto y hace cerrojo, comprobación y escritura en un solo
   paso, sobre el puerto `Storage`. La CLI y la app solo la llaman.
5. **El manifiesto de la biblioteca, bajo cerrojo desde el núcleo.** Importar una pieza a la
   biblioteca del proyecto y registrar las piezas horneadas son funciones del núcleo en
   `api::biblioteca`, que releen, cambian y escriben el manifiesto con `update_under_lock_in` sobre
   `Storage` (escritura atómica). La CLI solo despacha. La poda de piezas viejas tras hornear ocurre
   solo después de que el `.redes` se guardó, y nunca quita una pieza que el `.redes` en disco cita.

## Historias de usuario
1. Como ingeniero revisor con la app abierta, quiero que si un agente guardó el proyecto mientras yo
   revisaba, mi Guardar me lo diga en vez de borrar lo del agente, para no perder trabajo de nadie.
2. Como agente que corre varias órdenes en paralelo sobre un proyecto, quiero que cada una vea lo que
   guardó la anterior, para que ninguna observación ni cambio de superficie se pierda.
3. Como agente que publica piezas en la biblioteca del proyecto, quiero que dos importaciones a la vez
   dejen las dos piezas, para no rehacer trabajo.

## Criterios de aceptación
- CA-01 DADO un `.redes` y dos `redes aplicar --comandos` lanzados a la vez, cada uno con una
  observación sobre un objeto distinto, CUANDO terminan los dos ENTONCES los dos sobres son `ok:true`,
  el `.redes` trae las dos observaciones y su revisión subió en dos (DAT-01).
- CA-02 DADO un `.redes` con superficie y dos órdenes que importan cada una una topografía distinta,
  lanzadas a la vez, CUANDO terminan ENTONCES el `.redes` abre, cita un archivo de terreno que
  existe y es el de la orden que guardó última (DAT-01).
- CA-03 DADO la app con un proyecto abierto en la revisión N y una orden de la CLI que lo guarda en
  N+1 CUANDO el revisor observa un pozo y pulsa Guardar ENTONCES el guardado se rechaza con
  `E_PROJ_CAMBIO_EN_DISCO`, el `.redes` en disco sigue siendo el de la CLI byte a byte, la barra dice
  que el `.redes` cambió en disco con las dos revisiones y que no se guardó nada, y la ventana sigue
  con «cambios sin guardar» y la observación en memoria (DAT-01).
- CA-04 DADO el caso de CA-03 con un cambio de superficie en los dos lados CUANDO la app rechaza el
  guardado ENTONCES no escribió ni borró ningún archivo de terreno, ortofoto ni copia de elemento
  junto al `.redes`, y el `.redes` de la CLI abre con su terreno (DAT-01).
- CA-05 DADO la app que guardó en la revisión N+2 CUANDO el revisor vuelve a cambiar algo y guarda
  ENTONCES el guardado entra (la revisión base es la que la propia ventana guardó) (DAT-01).
- CA-06 DADO la app con un proyecto abierto cuyo `.redes` se borró del disco CUANDO pulsa Guardar
  ENTONCES el `.redes` se escribe; y DADO un `.redes` en disco que no se puede leer como proyecto
  CUANDO pulsa Guardar ENTONCES se rechaza con el error de lectura y no se escribe nada (DAT-01).
- CA-07 DADO una orden de la CLI que tiene el cerrojo de un `.redes` CUANDO otra orden sobre el mismo
  `.redes` llega ENTONCES espera y corre al soltarse el cerrojo; si un mismo dueño lo retiene más de
  10 s, la segunda termina con `E_IO_BLOQUEADO`, salida 7, nombrando el archivo, y no toca el
  proyecto (DAT-01).
- CA-08 DADO un proceso que tomó el cerrojo de un `.redes` y murió sin soltarlo CUANDO otra orden
  abre ese `.redes` ENTONCES no queda bloqueada por el muerto (DAT-01).
- CA-09 DADO una orden con `--dry-run` CUANDO otra tiene el cerrojo ENTONCES la de `--dry-run` corre
  sin esperarlo (DAT-01).
- CA-10 DADO el núcleo sobre `MemoryStorage`, un proyecto abierto en la revisión N y otro guardado
  en N+1 en la misma ruta CUANDO se guarda el primero con revisión base N ENTONCES el resultado es
  `E_PROJ_CAMBIO_EN_DISCO` y el almacenamiento no cambió (DAT-01).
- CA-11 DADO dos `redes biblioteca importar` de piezas distintas lanzados a la vez sobre el mismo
  proyecto CUANDO terminan ENTONCES el manifiesto trae las dos piezas y sus `.glb` (ARQ-03).
- CA-12 DADO un hornear cuyo guardado del `.redes` falla CUANDO termina ENTONCES el manifiesto
  conserva todas las piezas que el `.redes` en disco cita (ARQ-03).
- CA-13 DADO el código de la CLI CUANDO se busca dónde se lee, cambia y escribe el manifiesto de la
  biblioteca del proyecto ENTONCES no hay ningún sitio: la CLI llama a las funciones de
  `api::biblioteca`, y una prueba guardia lo comprueba (ARQ-03).
- CA-14 DADO `redes esquema` CUANDO se lee ENTONCES publica `E_PROJ_CAMBIO_EN_DISCO` con salida 5 y su
  descripción, y la descripción de `E_IO_BLOQUEADO` incluye el cerrojo del `.redes` (DAT-01).

## Decisiones
- **D147 (propuesta, se registra en docs/22 con el commit del código)**, decidida por Jonnathan el
  15/12: un solo escritor por `.redes`. La CLI toma el cerrojo del `.redes` alrededor de
  abrir-aplicar-guardar; la app, alrededor de su guardado. Al guardar, si la revisión en disco no es
  la abierta, se rechaza con `E_PROJ_CAMBIO_EN_DISCO` y no se escribe nada. El manifiesto de la
  biblioteca del proyecto se escribe bajo cerrojo desde el núcleo y la CLI solo despacha.
- **Código nuevo** (una fila de la tabla de errores, D41), aprobado por Jonnathan:

  | Variante | Código | Salida | Descripción que publica `redes esquema` |
  |---|---|---|---|
  | `ProjectChangedOnDisk` | `E_PROJ_CAMBIO_EN_DISCO` | 5 (`CONFLICT`) | guardar: el .redes en disco ya no es la revisión que se abrió (otro proceso lo guardó después); no se escribió nada; el mensaje dice la revisión en disco y la abierta |

  Salida 5 como la otra negativa por conflicto de la tabla (`E_BIB_VERSION_PUBLICADA`). Pista en la
  CLI: volver a correr la orden, que abrirá la revisión vigente. Mensaje en la app: el `.redes`
  cambió en disco, las dos revisiones, «no se guardó nada; sus cambios siguen en la ventana».
- `E_IO_BLOQUEADO` (salida 7) amplía su descripción al cerrojo del `.redes`; la espera y el plazo son
  los del cerrojo del manifiesto (10 s con el mismo dueño; esperar mientras el cerrojo cambia de mano
  no cuenta).
- «Revisión abierta» = la revisión del `.redes` que el proceso leyó al abrir o escribió en su último
  guardado bueno. «Revisión en disco» = el campo de revisión del `.redes` en disco, leído bajo el
  cerrojo. Un `.redes` que ya no existe no tiene revisión que proteger: se escribe.
- Un cerrojo de un proceso muerto no bloquea (CA-08): el mecanismo lo elige `plan`. Con `--dry-run`
  no se toma cerrojo: no se escribe y la lectura ya es atómica.
- Una orden que solo lee también toma el cerrojo (la CLI no tiene lista de órdenes que escriben, D50):
  espera mientras otro escribe.
- D2: el cerrojo y el mensaje de rechazo no identifican a nadie; el archivo del cerrojo guarda a lo
  sumo el proceso que lo tiene, nunca el usuario ni la máquina.

## Calidad
- ARQ: el cerrojo y la comprobación viven en el núcleo (`project_io`, `storage`, `atomic_file`) y se
  ofrecen por `api`; el manifiesto pasa de la CLI (`biblioteca importar`, el registro de piezas de
  `hornear`) a `api::biblioteca`. Reglas: `fachada-unica`, `io-por-puertos` (el cerrojo va por
  `Storage`; `MemoryStorage` lo simula), `canal-unico-de-cambios` (la CLI sigue guardando en un solo
  `save`; si cambia la función de la fachada que llama, la guardia `canal.rs` busca la nueva). Baja
  la desviación «la CLI usa `std::fs`» en `main.rs` y `hornear.rs` para el manifiesto.
- SEG: el nombre del cerrojo sale de la ruta del `.redes`, no de texto del archivo. Sin entradas
  nuevas.
- DAT: es el cambio: ninguna escritura pisa otra sin aviso, y el rechazo ocurre antes de escribir
  ningún archivo junto al `.redes`. Sin cambio de formato del `.redes` ni migración.
- REN: leer la revisión en disco no puede releer el proyecto entero. Guardar con y sin comprobación
  se mide en el banco (50 000 tramos) y la cifra va a docs/21; la diferencia se anota, no se supone.
- FIA: un cerrojo que no se suelta tiene plazo y error con el archivo nombrado; un proceso muerto no
  bloquea. La operación sigue siendo todo o nada.
- UX: el rechazo dice qué pasó, las dos revisiones, que no se escribió nada y qué hacer. Una orden que
  espera el cerrojo no imprime nada distinto del sobre final.
- PRU: un test por CA-NN; CA-01, CA-02 y CA-11 lanzan procesos reales en paralelo; CA-10 en el
  núcleo sobre `MemoryStorage`; mutación de la comprobación de revisión sin sobrevivientes.
- ING: no aplica (no hay números de ingeniería).

## Pruebas
Por la CLI (`crates/redes-cli/tests/`), con el binario real: procesos en paralelo (CA-01, CA-02,
CA-07, CA-09, CA-11), proceso muerto con el cerrojo (CA-08), guardado fallido tras hornear sin
Blender, desde la caché (CA-12) y `esquema` (CA-14). Por la app, en el `Runtime` sin ventana: el
guardado frente a un `.redes` que cambió (CA-03…CA-06). En el núcleo sobre `MemoryStorage`: CA-10.
CA-13 con una prueba guardia que recorre las fuentes de la CLI.

## Demo
Prueba de feature que se graba (feature `un-escritor`, guion de terminal): dos `redes aplicar` en
paralelo sobre el mismo `.redes`, `objeto lista --estado observado` con las dos observaciones y la
revisión subida en dos; dos `biblioteca importar` en paralelo y el manifiesto con las dos piezas ·
recorre: CA-01, CA-11.

## Tests existentes que cambian
- `crates/redes-cli/tests/canal.rs` — `the_cli_writes_a_project_in_one_place` cuenta las llamadas a
  `api::guardar(`; si `save` pasa a la función de la fachada que guarda con revisión base, la guardia
  cuenta esa (sigue exigiendo una sola) (CA-10).
- `crates/redes-cli/tests/snapshots/golden_esquema__esquema.snap` — código nuevo y descripción
  ampliada de `E_IO_BLOQUEADO` (CA-14).
- `crates/redes-app/src/saving.rs` (módulo de pruebas) — el escritor de prueba recibe además la
  revisión base, si la firma del escritor cambia (CA-03, CA-05).

## Fuera de alcance
- Fusionar dos revisiones, «guardar de todos modos» o «guardar como» tras el rechazo: la app conserva
  los cambios en memoria y, al cerrar, el rescate de C5 los deja en disco.
- Bloquear el `.redes` mientras la app lo tiene abierto (solo se bloquea al guardar).
- Dos ventanas de la app sobre el mismo `.redes` más allá de lo que da la comprobación de revisión.
- El manifiesto de la biblioteca compartida y la capa de usuario (ya van bajo cerrojo).
- La pista genérica «verifique la ruta» de otros errores de guardado (FIA-07, C10).
