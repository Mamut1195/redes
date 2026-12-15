# 02: Un pánico del guardado es un error y la ventana sigue viva

**Qué construir:** si el hilo que guarda en segundo plano entra en pánico, el guardado termina con
`E_INTERNO`: la barra lo dice, la ventana sigue con «cambios sin guardar» y la app no se cae, tampoco
cuando la ventana se cierra con ese guardado en curso ni cuando el estado se suelta.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Cubre:** CA-13

**Dimensiones:** FIA, UX, ARQ, PRU

## Criterios de aceptación
- [ ] Con un escritor de prueba que entra en pánico, pulsar Guardar termina con `E_INTERNO`, la barra
  dice que no se pudo guardar con ese código y la ventana sigue con «cambios sin guardar» (CA-13,
  primera parte).
- [ ] FIA: esperar los guardados al cerrar con ese escritor no entra en pánico, y soltar el estado con
  un guardado así en vuelo tampoco; un guardado bueno posterior deja la ventana limpia.
- [ ] UX: el mensaje sigue la forma de los demás fallos de guardado y dice qué hacer (volver a
  guardar; los cambios siguen en la ventana).
- [ ] ARQ/PRU: sin `unwrap`, `expect` ni `panic!` nuevos; las pruebas del guardado existentes siguen
  iguales; mutación de la etiqueta `guardado-panico` sin sobrevivientes.
