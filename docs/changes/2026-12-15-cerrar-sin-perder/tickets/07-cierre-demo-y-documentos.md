# 07: Cierre: demo `rescate`, cifras y documentos

**Qué construir:** la prueba de feature `rescate` grabada con el grabador de la app sobre una copia
temporal de un proyecto con un rescate al lado (abre con la elección, Recuperar, aparece el pozo
observado, `Ctrl Z` lo deshace y `Ctrl Y` lo rehace, `Ctrl S` guarda y la barra dice «Guardado»), la
cifra de escribir el rescate en el banco, y los documentos vivos al día.

**Bloqueado por:** 03, 06

**Modo:** AFK

**Cubre:** CA-04, CA-05, CA-10, CA-11 (recorrido de la demo)

**Dimensiones:** PRU, REN, UX

## Criterios de aceptación
- [ ] La demo `rescate` se reproduce con su guion versionado, corre en `check` y queda en el inventario
  de features.
- [ ] REN: el coste de escribir el rescate al cerrar y de leer las citas en cada guardado, medido en el
  banco, está en docs/21 con su medición.
- [ ] UX: docs/04 lista los atajos y explica el rescate (cuándo se escribe, cuándo se ofrece, cuándo se
  borra, el límite del cierre sin aviso).
- [ ] D148 en docs/22, `redes.rescate/1` en los contratos de la arquitectura y «rescate» en el glosario,
  en el mismo commit; docs/02, docs/18 y docs/23 al día.
- [ ] PRU: `check -Completo` en verde y la mutación por bloque sin sobrevivientes.
