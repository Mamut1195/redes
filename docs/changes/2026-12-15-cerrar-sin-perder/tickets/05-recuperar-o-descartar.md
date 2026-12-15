# 05: Al abrir, la app ofrece Recuperar o Descartar un rescate vigente

**Qué construir:** al abrir un `.redes` con un rescate al lado cuya revisión base es la revisión del
`.redes` en disco, la app muestra antes de dejar revisar una elección con cuántos cambios trae y de qué
revisión a cuál. **Recuperar** pone en la ventana el proyecto del rescate con «cambios sin guardar» y
su revisión base; el rescate sigue en disco hasta que la ventana guarda bien y queda limpia, y entonces
se borra. **Descartar** borra el rescate y deja el `.redes` en la ventana. Hasta elegir, las acciones
de revisión (cinta, inspector y atajos) no responden.

**Bloqueado por:** 01, 04

**Modo:** AFK

**Cubre:** CA-04, CA-05, CA-06

**Dimensiones:** UX, DAT, SEG, ARQ, PRU

## Criterios de aceptación
- [ ] Con un `.redes` y su rescate de la misma revisión base, abrir muestra la elección con el número
  de cambios y las dos revisiones, y observar, aprobar, guardar, deshacer y rehacer no responden hasta
  elegir (CA-04).
- [ ] Recuperar muestra el pozo observado con «cambios sin guardar» y el rescate sigue en disco; tras
  un guardado bueno el `.redes` trae la observación y el rescate ya no existe (CA-05).
- [ ] Descartar borra el rescate y la ventana muestra el `.redes` sin la observación (CA-06).
- [ ] DAT: un guardado que falla tras Recuperar no borra el rescate; Recuperar no pasa por un
  `Comando` ni escribe nada; SEG: el rescate se valida como un `.redes` antes de ofrecerse.
- [ ] UX: la elección dice qué hace cada botón; captura `--snap` de la elección según la plantilla de
  docs/18; ARQ/PRU: mutación de «más nuevo» (etiqueta `rescate-abrir`) sin sobrevivientes.
