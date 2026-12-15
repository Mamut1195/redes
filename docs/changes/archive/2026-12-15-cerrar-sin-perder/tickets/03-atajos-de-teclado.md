# 03: Guardar, deshacer y rehacer con Ctrl S, Ctrl Z y Ctrl Y

**Qué construir:** en la ventana, `Ctrl S` hace lo mismo que el botón Guardar (con sus avisos),
`Ctrl Z` lo mismo que Deshacer y `Ctrl Y` lo mismo que Rehacer de la cinta. Con el foco en un campo de
texto (la observación), esas teclas se quedan en el campo y no tocan el proyecto.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Cubre:** CA-10, CA-11, CA-12

**Dimensiones:** UX, ARQ, PRU

## Criterios de aceptación
- [ ] Con cambios sin guardar, `Ctrl S` muestra «Guardando…» y, al terminar, la ventana queda limpia,
  igual que el botón Guardar; sin archivo, el mismo aviso que el botón (CA-10).
- [ ] Tras una observación, `Ctrl Z` la deshace y `Ctrl Y` la rehace con los avisos de la cinta, y sin
  nada que deshacer dice «Nada que deshacer» (CA-11).
- [ ] Con el foco en el campo de texto de la observación, `Ctrl Z` no cambia el proyecto (CA-12).
- [ ] UX: el aviso de teclas de la ventana nombra solo lo que las teclas hacen; `Ctrl K` y las teclas
  existentes siguen igual.
- [ ] ARQ/PRU: los atajos llaman a lo mismo que la cinta (ningún camino de cambio nuevo); mutación de
  la etiqueta `atajos` sin sobrevivientes.
