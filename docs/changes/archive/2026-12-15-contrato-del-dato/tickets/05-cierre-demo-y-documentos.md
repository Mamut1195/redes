# 05: Cierre: demo `contrato-dato`, decisiones y documentos al día

**Qué construir:** la prueba de feature `contrato-dato` que corre en `check` para siempre y su demo
grabada (guion de terminal): importar un plan con un `caudal` sin fuente y ver `E_FMT_CAMPO` con el
objeto y la clave; ver que el proyecto no cambió; corregir el plan e importarlo; exportar GeoJSON y
mostrar `diametro` con su unidad; `exportar ifc --dry-run` y mostrar el aviso de etapa ilegible.
Con ella, los documentos del producto al día y la pasada completa de comprobaciones antes de revisar.

**Bloqueado por:** 01, 02, 03, 04

**Modo:** AFK

**Cubre:** CA-01, CA-06, CA-07, CA-09

**Dimensiones:** PRU, ING, ARQ

## Criterios de aceptación
- [ ] PRU: la prueba de feature `contrato-dato` recorre CA-01, CA-06, CA-07 y CA-09 de punta a punta
      por la CLI sobre un proyecto demo y corre en `check`; `scripts/demo.ps1 contrato-dato` deja el
      video con su `.commit`.
- [ ] PRU: `regresion.py` no muestra tests ajenos cambiados fuera de los dos golden listados en la
      spec; pasada completa de mutación del bloque sin sobrevivientes.
- [ ] ING: D146 queda en el registro de decisiones con las tres partes (plan, GeoJSON, etapa) y la
      fecha de Jonnathan; ING-03, ING-04 e ING-07 cerrados en el registro de hallazgos.
- [ ] Documentos al día: features (docs/02), backlog (docs/18), cifras (docs/21, con la medición del
      ticket 01) y estado y traspaso (docs/23).
- [ ] ARQ: `scripts/check.ps1 -Completo` en verde antes de `revisar`.
