# 01: El plan con un `dato` sin unidad o sin fuente se rechaza entero

**Qué construir:** el agente que importa o reimporta un plan con algún `dato` sin unidad o sin
fuente (ausente, vacía o solo espacios) recibe `E_FMT_CAMPO`, salida 7, con la lista de todos los
objetos y claves incompletos y qué falta en cada uno; el proyecto no cambia (todo o nada), también con
`--dry-run` y desde la app. Un plan completo entra como hoy, con su unidad y su fuente intactas. La
pista de la CLI remite a la referencia del plan de la skill y `redes esquema` describe la regla en
`E_FMT_CAMPO`. Se registra D146 en el registro de decisiones y se cierra el hallazgo ING-03.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Cubre:** CA-01, CA-02, CA-03, CA-04, CA-05, CA-06

**Dimensiones:** ING, SEG, DAT, REN, UX, PRU, ARQ

## Criterios de aceptación
- [ ] Un test por CA-01…CA-06 que lo nombra, por la CLI; cada uno falla sin el cambio.
- [ ] ING: un `dato` sin unidad o sin fuente no entra; uno completo conserva exactamente su unidad y
      su fuente (CA-06); nada se rellena con la fuente del plan ni con una unidad supuesta.
- [ ] SEG: la comprobación ocurre al leer el plan, antes de tocar el proyecto, da error y nunca
      pánico; el mensaje nombra objeto y clave sin volcar el plan. Un campo fuera del contrato
      (`unidades` por `unidad`) se sigue rechazando antes, con su sugerencia.
- [ ] DAT: tras el rechazo, el `.redes` en disco es igual byte a byte y conserva revisión y journal,
      al importar y al reimportar (CA-01, CA-04); con varios objetos incompletos no entra ninguno
      (CA-03).
- [ ] REN: tiempo de ingesta del plan de 50 000 tramos del banco antes y después en docs/21, sin
      empeora medible.
- [ ] UX: el mensaje dice objeto, clave y qué falta (`nodo PZ-001: datos.caudal: falta «fuente»`) y
      la pista de `E_FMT_CAMPO` remite a la referencia del plan y al `"unidad": "-"` del adimensional;
      la descripción de `E_FMT_CAMPO` que publica `redes esquema` incluye el `dato` incompleto (golden
      de esquema actualizado solo en esa descripción).
- [ ] PRU/ARQ: mutaciones de las ramas nuevas (falta unidad, falta fuente, solo espacios, acumular
      todas) sin sobrevivientes con `mutar -Solo`; `check` en verde con las guardias de arquitectura;
      D146 en el registro de decisiones y ING-03 cerrado en el registro de hallazgos.
