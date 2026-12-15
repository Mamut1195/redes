# 03: La app rechaza guardar sobre un `.redes` que cambió en disco

**Qué construir:** el guardado en segundo plano de la ventana recuerda la revisión base (la que abrió
o la que guardó por última vez) y guarda con ella por la fachada, que retiene el `.redes` solo
mientras escribe. Si otro proceso guardó entre medias, el guardado se rechaza sin escribir nada; la
barra dice que el `.redes` cambió en disco, las dos revisiones, que no se guardó nada y que los
cambios siguen en la ventana, y la ventana sigue con «cambios sin guardar». Un guardado bueno sube la
base a la revisión guardada; un guardado en cola usa la base que dejó el anterior.

**Bloqueado por:** 01

**Modo:** AFK

**Cubre:** CA-03, CA-04, CA-05, CA-06

**Dimensiones:** DAT, FIA, UX, PRU

## Criterios de aceptación
- [ ] CA-03: con la ventana en la revisión N y la CLI (o la fachada) guardando N+1, observar un pozo y
      Guardar da `E_PROJ_CAMBIO_EN_DISCO`; el `.redes` en disco sigue siendo el de la CLI byte a byte;
      la barra nombra las dos revisiones y dice que no se guardó nada; la ventana sigue sucia y con la
      observación en memoria.
- [ ] CA-04: con un cambio de superficie en los dos lados, el rechazo no escribe ni borra ningún
      archivo de terreno, ortofoto ni copia de elemento junto al `.redes` (lista de la carpeta igual
      antes y después), y el `.redes` de la CLI abre con su terreno.
- [ ] CA-05: tras un guardado bueno en N+2, otro cambio y Guardar entran; también dos pedidos
      encadenados mientras uno corre (el segundo usa la base que dejó el primero).
- [ ] CA-06: con el `.redes` borrado del disco, Guardar lo escribe; con un `.redes` que no se lee como
      proyecto, Guardar se rechaza con el error de lectura y no escribe nada.
- [ ] FIA/UX: la app reconoce el rechazo por su código, nunca por el texto del mensaje; un cerrojo que
      vence en la app se dice en la barra con `E_IO_BLOQUEADO` y la ventana sigue sucia.
- [ ] PRU: las pruebas corren en el `Runtime` sin ventana y en el módulo de pruebas del guardado; el
      escritor de prueba recibe la revisión base (cambio listado en la spec); `scripts/mutar.ps1
      -Solo` sobre la subida de la base tras un guardado bueno sin sobrevivientes.
