# Spec: Cerrar la app sin perder la revisión

Estado: entregada
Épica: P1 de la [auditoría de adopción](../../../audits/2026-12-15-adopcion/auditoria.md), cambio C5
(hallazgos UX-01, UX-10, FIA-06).

## Problema
- Cerrar la ventana con «cambios sin guardar» pierde la revisión sin avisar (UX-01). Al cerrar, la
  app solo espera los guardados ya pedidos; nadie mira si quedan cambios. Aprobaciones,
  observaciones y elecciones del inspector desaparecen sin rastro. Rune no deja cancelar el cierre,
  pero sí ejecutar código al cerrar.
- La revisión no tiene atajos: guardar, deshacer y rehacer solo están en la cinta (UX-10), y el
  único guardado de producción es el botón.
- Un pánico en el hilo de guardado tumba la app, también al cerrar (FIA-06).

## Solución
1. **Archivo de rescate al cerrar.** Al cerrar o salir, después de esperar los guardados en curso,
   si el proyecto tiene archivo y quedan cambios sin guardar (también si el último guardado falló),
   la app escribe un archivo de rescate junto al `.redes`: `<nombre del .redes>.rescate` (de
   `la-esperanza.redes`, `la-esperanza.redes.rescate`). Nunca escribe el `.redes`. La escritura es
   atómica (temporal y renombrado) y pasa por el núcleo y el puerto `Storage`.
2. **Qué guarda.** El esquema nuevo `redes.rescate/1`: la revisión del `.redes` de la que partió la
   ventana (`revision_base`) y el proyecto completo tal como estaba en la ventana, en el formato
   vigente `redes.project/10`. Cita los archivos de terreno y ortofoto con los mismos nombres que
   usa el `.redes`; los que solo estaban en memoria (una topografía u ortofoto importada en la sesión
   sin guardar) se escriben junto al `.redes` con su nombre de siempre. Escribir el rescate no borra
   ningún archivo, y mientras un rescate exista, guardar el `.redes` (app o CLI) no borra los
   archivos que el rescate cita.
3. **Al abrir, la app ofrece el rescate.** Si junto al `.redes` hay un rescate cuya `revision_base` es
   la revisión que el `.redes` tiene en disco (nadie guardó desde que se escribió: el rescate es más
   nuevo), la app muestra antes de dejar revisar una elección con lo que trae (cuántos cambios, de qué
   revisión a cuál): **Recuperar** carga el proyecto del rescate en la ventana con «cambios sin
   guardar» y su revisión base; **Descartar** borra el rescate y abre el `.redes`. No se puede revisar
   sin elegir: así un rescate nunca se pisa ni se borra sin que el revisor lo haya decidido.
4. **Cuándo se borra el rescate.** Solo en dos casos: el revisor elige Descartar, o la ventana guarda
   bien el `.redes` después de Recuperar (el guardado que deja la ventana limpia). La CLI nunca lo
   borra ni lo lee.
5. **Atajos.** `Ctrl S` guarda (lo mismo que el botón Guardar, con sus avisos), `Ctrl Z` deshace y
   `Ctrl Y` rehace (lo mismo que los botones de la cinta). Con el foco en un campo de texto,
   `Ctrl Z` y `Ctrl Y` no tocan el proyecto.
6. **Un pánico del guardado es un error.** Si el hilo de guardado entra en pánico, el guardado
   termina con `E_INTERNO`, la ventana lo dice en la barra, sigue con «cambios sin guardar» y no se
   cae; al cerrar, ese pánico tampoco tumba la app y el rescate se escribe.

## Historias de usuario
1. Como ingeniero revisor, quiero que si cierro la ventana sin guardar mi revisión quede a salvo, para
   no perder una tarde de observaciones por un clic.
2. Como ingeniero revisor, quiero que al volver a abrir el proyecto la app me ofrezca recuperar lo que
   no guardé, para decidir yo si lo recupero o lo descarto.
3. Como ingeniero revisor, quiero guardar, deshacer y rehacer con el teclado, para revisar sin ir a la
   cinta a cada paso.

## Criterios de aceptación
- CA-01 DADO la app con un `.redes` abierto y un pozo observado sin guardar CUANDO se cierra la
  ventana ENTONCES junto al `.redes` hay `<nombre del .redes>.rescate` con `redes.rescate/1`, la
  revisión base del `.redes` y el proyecto con la observación, y el `.redes` no cambió byte a byte
  (UX-01).
- CA-02 DADO la app sin cambios sin guardar, o con un proyecto sin archivo (el de demostración)
  CUANDO se cierra ENTONCES no se escribe ningún rescate (UX-01).
- CA-03 DADO un guardado en curso al cerrar CUANDO termina bien y deja la ventana limpia ENTONCES no
  se escribe rescate; y CUANDO falla, o hubo cambios después de pedirlo, ENTONCES se escribe (UX-01).
- CA-04 DADO un `.redes` y su rescate con la misma revisión base que el `.redes` en disco CUANDO se
  abre el `.redes` en la app ENTONCES se muestra la elección Recuperar o Descartar con el número de
  cambios y las dos revisiones, y las acciones de revisión no responden hasta elegir (UX-01).
- CA-05 DADO la elección de CA-04 CUANDO se elige Recuperar ENTONCES la ventana muestra el proyecto
  del rescate (el pozo observado), con «cambios sin guardar», y el rescate sigue en disco; CUANDO
  después se guarda bien ENTONCES el `.redes` trae la observación y el rescate ya no existe (UX-01).
- CA-06 DADO la elección de CA-04 CUANDO se elige Descartar ENTONCES el rescate ya no existe y la
  ventana muestra el `.redes` sin la observación (UX-01).
- CA-07 DADO un rescate cuya revisión base no es la del `.redes` en disco (alguien guardó después)
  CUANDO se abre el `.redes` ENTONCES el rescate no se carga y la app ofrece Descartar o Conservar,
  diciendo dónde está, por qué no se recupera y que el próximo cierre con cambios lo reemplaza;
  Conservar lo deja en disco y Descartar lo borra (UX-01).
- CA-08 DADO una ortofoto importada en la sesión sin guardar CUANDO se cierra y luego se recupera el
  rescate ENTONCES la ortofoto está; y DADO un rescate que existe CUANDO la CLI guarda el `.redes` con
  otra superficie ENTONCES los archivos que el rescate cita siguen en disco (UX-01).
- CA-09 DADO un rescate dañado (JSON cortado u otro esquema) CUANDO se abre el `.redes` ENTONCES la
  app abre el `.redes`, la barra dice que el rescate no se puede leer y dónde está, y no lo borra
  (UX-01).
- CA-10 DADO la ventana con cambios sin guardar CUANDO se pulsa `Ctrl S` ENTONCES ocurre lo mismo que
  con el botón Guardar (aviso «Guardando…» y, al terminar, ventana limpia) (UX-10).
- CA-11 DADO una observación aplicada CUANDO se pulsa `Ctrl Z` y luego `Ctrl Y` ENTONCES la
  observación se deshace y se rehace como con los botones de la cinta, con sus avisos («Nada que
  deshacer» si no hay) (UX-10).
- CA-12 DADO el foco en el campo de texto de una observación CUANDO se pulsa `Ctrl Z` ENTONCES el
  proyecto no cambia (UX-10).
- CA-13 DADO un escritor de prueba que entra en pánico CUANDO se guarda ENTONCES el guardado termina
  con `E_INTERNO`, la barra lo dice, la ventana sigue con «cambios sin guardar» y la app sigue viva;
  CUANDO además se cierra la ventana ENTONCES no hay pánico y se escribe el rescate (FIA-06).
- CA-14 DADO un rescate CUANDO se lee su contenido ENTONCES no trae nada que identifique a quien
  revisa más allá de lo que ya trae el `.redes` (el usuario del sistema solo si el journal lo anotó
  con `REDES_JOURNAL_USUARIO=1`, D2): ni usuario, ni máquina, ni ruta (UX-01).

## Decisiones
- **D148 (propuesta, se registra en docs/22 con el commit del código)**, decidida por Jonnathan el
  15/12: al cerrar con cambios sin guardar la app escribe un archivo de rescate junto al `.redes` y no
  pisa el `.redes`; al abrir, si hay un rescate más nuevo, lo ofrece. Incluye `Ctrl S/Z/Y` y que un
  pánico del guardado sea error. No hay autoguardado del `.redes`: se guarda solo cuando el revisor lo
  pide (docs/04).
- Nombre: `<nombre del .redes>.rescate`. Termina en `.rescate`, no en `.redes`: no se abre por error
  como proyecto ni lo toma la CLI.
- Formato `redes.rescate/1`:

  | Campo | Qué es |
  |---|---|
  | `schema` | `"redes.rescate/1"` |
  | `revision_base` | revisión del `.redes` que la ventana abrió o guardó por última vez |
  | `proyecto` | el proyecto completo, `redes.project/10` |

- «Más nuevo» = su `revision_base` es la revisión del `.redes` en disco. No se usa la hora del
  archivo: no depende del reloj ni del sistema de archivos.
- Recuperar pone como revisión base de la ventana la del rescate, así que el guardado posterior pasa
  por la comprobación de C4 (`E_PROJ_CAMBIO_EN_DISCO` si el `.redes` cambió entretanto).
- Si escribir el rescate falla al cerrar (disco lleno, carpeta de solo lectura), Rune no deja
  cancelar el cierre ni mostrar el error. Lo que se garantiza es que no queda un rescate a medias y
  que el `.redes` no se toca. Es el límite conocido del cierre.
- D2: el rescate no añade identidad. Lleva el proyecto tal como se guardaría.

## Calidad
- ARQ: la escritura y lectura del rescate son del núcleo (`project_io` sobre `Storage`, ofrecidas por
  `api`); la app solo decide cuándo llamarlas y muestra la elección. Reglas: `fachada-unica`,
  `io-por-puertos` (sin `std::fs` nuevo en la app), `canal-unico-de-cambios` (Recuperar sustituye el
  proyecto de la ventana como lo hace abrir, sin `Comando` nuevo ni `Project::commit`; el rescate no
  es un cambio del proyecto). Sin `op` nuevo de `Comando`.
- SEG: el rescate es entrada externa al abrir: se valida como un `.redes` (esquema, finitud,
  identidad) y uno dañado no se carga (CA-09). El nombre sale de la ruta del `.redes`.
- DAT: es el cambio: cerrar no pierde la revisión. Escritura atómica; el rescate nunca toca el
  `.redes`; ningún guardado borra lo que un rescate vivo cita. Sin migración (formato nuevo, aparte).
- REN: escribir el rescate al cerrar cuesta lo que guardar el `.redes` sin archivos de terreno nuevos
  (se mide en el banco y va a docs/21); solo escribe terreno u ortofoto los que no estaban en disco.
- FIA: un pánico del guardado es `E_INTERNO` con la ventana sucia, también al cerrar (FIA-06).
- UX: la elección dice qué trae el rescate y qué hace cada botón; la barra explica por qué un rescate
  no se ofrece; los atajos hacen exactamente lo de la cinta y docs/04 los lista.
- PRU: un test por CA-NN en el `Runtime` sin ventana de la app (la función que corre al cerrar se
  llama directamente), y en el núcleo sobre `MemoryStorage` el formato y la protección de archivos
  citados; mutación de la decisión «escribir rescate» y de «más nuevo» sin sobrevivientes.
- ING: no aplica (no hay números de ingeniería).

## Pruebas
App (`crates/redes-app/src/`, `Runtime` sin ventana): cerrar con y sin cambios, con guardado en curso
y con pánico (CA-01…CA-03, CA-13), abrir con rescate vigente, viejo y dañado (CA-04…CA-07, CA-09),
atajos (CA-10…CA-12). Núcleo sobre `MemoryStorage`: ortofoto pendiente en el rescate, archivos citados
que sobreviven a un guardado de otra superficie y contenido sin identidad (CA-08, CA-14); la parte de
CA-08 con la CLI corre el binario `redes` real.

## Demo
Prueba de feature que se graba (feature `rescate`, app con el grabador `rune`): sobre una copia
temporal de un proyecto con un rescate al lado, la app abre mostrando la elección; Recuperar; el pozo
observado aparece; `Ctrl Z` lo deshace y `Ctrl Y` lo rehace; `Ctrl S` guarda y la barra dice
«Guardado» · recorre: CA-04, CA-05, CA-10, CA-11. El cierre de la ventana no sale en el video (el
grabador no cierra la ventana): lo cubre la prueba de CA-01.

## Tests existentes que cambian
- Ninguno.

## Fuera de alcance
- Autoguardar el `.redes` o escribir rescates periódicos mientras se revisa: solo al cerrar.
- Atajos para aprobar y observar (parte de UX-10): quedan para C14.
- Fusionar un rescate viejo con el `.redes` vigente.
- Rescate para la CLI (guarda al terminar cada orden).
- Dos ventanas sobre el mismo `.redes` (comparten el nombre del rescate).

## Aclarado
- Rescate viejo (CA-07): se ofrece Descartar o Conservar, avisando de que el próximo cierre con
  cambios lo reemplaza (opción b; Jonnathan, 15/12, aceptó la recomendación).
