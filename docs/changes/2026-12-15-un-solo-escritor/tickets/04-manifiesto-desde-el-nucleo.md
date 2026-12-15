# 04: El manifiesto de la biblioteca del proyecto, desde el núcleo y bajo cerrojo

**Qué construir:** importar una pieza a la biblioteca del proyecto, registrar las piezas horneadas y
podar las piezas viejas de una receta son funciones del núcleo que releen, cambian y escriben el
manifiesto bajo su cerrojo y de forma atómica; el `.glb` importado también se escribe atómico. La
CLI solo despacha: `biblioteca importar` llama a la importación, y `biblioteca hornear` registra las
piezas antes de guardar y pide la poda, que ocurre solo después de que el `.redes` se guardó y nunca
quita una pieza que el `.redes` guardado cita. El registro de piezas en la biblioteca compartida usa
la misma función. Una prueba guardia impide que la CLI vuelva a escribir un manifiesto.

**Bloqueado por:** 02

**Modo:** AFK

**Cubre:** CA-11, CA-12, CA-13

**Dimensiones:** ARQ, DAT, FIA, PRU

## Criterios de aceptación
- [ ] CA-11: dos `redes biblioteca importar` de piezas distintas lanzados a la vez sobre el mismo
      proyecto: el manifiesto trae las dos piezas y sus `.glb` existen y se leen.
- [ ] CA-12: un `biblioteca hornear` desde la caché (sin Blender) cuyo guardado del `.redes` falla:
      el manifiesto conserva todas las piezas que el `.redes` en disco cita; con el guardado bueno, la
      poda quita las viejas de la receta que nadie cita.
- [ ] CA-13: la prueba guardia recorre las fuentes de la CLI y falla si alguna escribe un manifiesto;
      una violación sembrada la hace fallar y se retira (anotado en el mapa de determinismo).
- [ ] ARQ: lo nuevo se reexporta elemento a elemento en la biblioteca de la fachada; las funciones
      leen y escriben por el puerto de almacenamiento y se prueban sobre el almacenamiento en memoria.
- [ ] DAT/FIA: un fallo de la poda tras un guardado bueno no deja el `.redes` mal y el sobre lo dice
      (según la respuesta a la pregunta 4 de la puerta 2).
- [ ] PRU: `scripts/mutar.ps1 -Solo` sobre «poda solo tras guardar» y «no quita lo citado» sin
      sobrevivientes.
