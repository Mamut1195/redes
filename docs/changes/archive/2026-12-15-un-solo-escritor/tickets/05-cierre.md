# 05: Cierre: demo, cifra del banco, decisión y documentos

**Qué construir:** lo transversal del cambio: la prueba de feature `un-escritor` que se graba (dos
`redes aplicar` en paralelo sobre el mismo `.redes`, `objeto lista --estado observado` con las dos
observaciones y la revisión subida en dos; dos `biblioteca importar` en paralelo y el manifiesto con
las dos piezas), la cifra de guardar con y sin comprobación en el banco, la decisión D147 registrada
y los documentos vivos al día.

**Bloqueado por:** 02, 03, 04

**Modo:** AFK

**Cubre:** CA-01, CA-11

**Dimensiones:** REN, PRU, ARQ

## Criterios de aceptación
- [ ] PRU: la prueba de feature `un-escritor` corre en `check` y `scripts/demo.ps1 un-escritor` deja el
      video del guion de terminal (recorre CA-01 y CA-11).
- [ ] REN: guardar con y sin comprobación medido en el banco de 50 000 tramos (release); la cifra y la
      diferencia van a docs/21 con su medición.
- [ ] ARQ: D147 en docs/22 con el mecanismo de cerrojo elegido; la tabla de desviaciones de
      ARCHITECTURE.md solo cambia si un archivo sale de la lista.
- [ ] docs/02 (features), docs/04 (guía: el cerrojo, `E_PROJ_CAMBIO_EN_DISCO`, el aviso de la app),
      docs/18, docs/21 y docs/23 al día; hallazgos DAT-01 y ARQ-03 cerrados en el registro.
- [ ] `scripts/check.ps1 -Completo` en verde y `scripts/mutar.ps1` completo del bloque sin
      sobrevivientes.
