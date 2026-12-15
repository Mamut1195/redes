# 04: Cerrar con cambios sin guardar deja el rescate junto al `.redes`

**Qué construir:** al cerrar la ventana o salir de la app, después de esperar los guardados en curso,
si el proyecto tiene archivo y quedan cambios sin guardar (también si el último guardado falló o
entró en pánico), la app escribe por la fachada el rescate junto al `.redes` con la revisión base de
la ventana. Sin cambios, o sin archivo (la demostración), no escribe nada. Nunca toca el `.redes`.

**Bloqueado por:** 01, 02 y la revisión base de la ventana de C4

**Modo:** AFK

**Cubre:** CA-01, CA-02, CA-03, CA-08, CA-13

**Dimensiones:** DAT, FIA, REN, ARQ, PRU

## Criterios de aceptación
- [ ] Con un `.redes` abierto y un pozo observado sin guardar, cerrar deja `<nombre del .redes>.rescate`
  con `redes.rescate/1`, la revisión base del `.redes` y el proyecto con la observación, y el `.redes`
  no cambió byte a byte (CA-01).
- [ ] Sin cambios sin guardar, o con la demostración sin archivo, cerrar no escribe rescate (CA-02).
- [ ] Con un guardado en curso al cerrar: si termina bien y deja la ventana limpia no hay rescate; si
  falla, o hubo cambios después de pedirlo, sí lo hay (CA-03).
- [ ] Con el escritor que entra en pánico, cerrar no entra en pánico y escribe el rescate (CA-13,
  segunda parte); con una ortofoto importada sin guardar, el rescate la cita y está junto al `.redes`
  (CA-08, parte de la app).
- [ ] DAT/FIA: cerrar y salir pueden llegar los dos y el resultado es el mismo rescate; si escribirlo
  falla no queda un rescate a medias ni se toca el `.redes`; REN: el rescate no reescribe archivos de
  terreno u ortofoto que ya están en disco.
- [ ] ARQ/PRU: la app no gana `std::fs`; la decisión «escribir rescate» tiene mutación (etiqueta
  `rescate-cierre`) sin sobrevivientes.
