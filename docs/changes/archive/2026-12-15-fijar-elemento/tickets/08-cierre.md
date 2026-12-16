# 08: Cierre: demo, cifra, decisiones y documentos

**Qué construir:** lo transversal del cambio: la prueba de feature `fijar-elemento` que se graba
(proyecto con VL-111 en `@1.0`; publicar `@1.1` y ver que `cantidades` no cambia; `biblioteca fijar`
a `@1.1`, el sobre y la entrada del journal; alterar `@1.0` en la capa y ver `W_ELEMENTO_ALTERADO`;
el lote con la entrada copiada; y las capturas de la app con el selector y tras `Ctrl Z`), las cifras
medidas, las decisiones registradas y los documentos vivos al día.

**Bloqueado por:** 07

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-01, CA-02, CA-03, CA-04, CA-10, CA-16

**Dimensiones:** PRU, REN, ARQ

**Toca:** guion `demos/fijar-elemento.tape` y su prueba de feature, docs.

## Criterios de aceptación
- [ ] PRU: la prueba de feature `fijar-elemento` corre en `check` y `scripts/demo.ps1 fijar-elemento`
      deja el video del guion (recorre CA-01, CA-03, CA-04, CA-10) junto a las capturas de CA-02 y
      CA-16.
- [ ] REN: la carga de capas al abrir (CLI) y al abrir el selector (app), medidas en release con la
      capa oficial y con un proyecto de muchos árboles, van a docs/21 con su medición.
- [ ] ARQ: docs/22 con D136 cerrada (D-1, D-2, D-3 y las decisiones menores de la spec, incluida la de
      códigos de la Duda 2); docs/28 con «Lo que fija F25-06».
- [ ] docs/02 (features: «Aplicar un modelo» sale, entra «Cambiar el elemento o la versión de un
      nodo»), docs/04, docs/18 (F25-06 hecho; pendiente aparte: reimportar no traslada el
      `elemento`), docs/21 y docs/23 al día.
- [ ] `scripts/check.ps1 -Completo` en verde y `scripts/mutar.ps1` completo del bloque sin
      sobrevivientes.
