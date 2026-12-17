# 12: Cierre: demo, cifras, decisiones y documentos

**Qué construir:** lo transversal del cambio: la prueba de feature `paridad-cli-app` que se graba con
vhs (sobre una copia de la cadena: `objeto lista --red agua --codigo-prefijo vl`, `objeto ver --codigo
TB-112`, `objeto ver --codigo VL-111`, `terreno aspecto` y `terreno aspecto --curvas si`, `proyecto
historial --codigo VL-111`, `perfil --colector TB-112` y `proyecto rescate`), las capturas finales
del inspector comparadas con las de antes, el golden final, las cifras, las decisiones y los
documentos vivos al día.

**Bloqueado por:** 10, 11

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-25, CA-26

**Dimensiones:** PRU, REN, ARQ, UX

**Toca:** `demos/paridad-cli-app.tape` y su prueba de feature; `docs/fabrica/features.md`; docs.

## Criterios de aceptación
- [ ] PRU: la prueba de feature corre en `check` y `scripts/demo.ps1 paridad-cli-app` deja el video
      (recorre CA-01, CA-04, CA-05, CA-12, CA-13, CA-15, CA-16, CA-18, CA-20, CA-21) en
      `~/.fabrica/demos/redes/<cambio>/` con su `.commit`.
- [ ] CA-25 y UX: capturas `--snap` de VL-111, TB-112 y sin selección con el binario del último commit,
      iguales píxel a píxel a las de `out/paridad-cli-app/antes/`, cada una con su `.commit`.
- [ ] CA-26: el golden de `redes esquema` muestra solo las órdenes y opciones nuevas frente a `main`;
      `contrato.rs` en verde.
- [ ] ARQ: docs/22 con D154 (CLI sin deshacer, leer el `.redes` a mano no es camino, ninguna orden
      nueva es `op` nuevo, rescate visible, D-1 (a) y las respuestas de la puerta 2); docs/04 deja de
      decir «todo» sin excepciones y nombra lo decidido y lo de presentación.
- [ ] REN y docs: docs/21 con las cifras del 11 y su orden; docs/02, docs/18 (ROADMAP 15 hecho),
      docs/23 y `docs/fabrica/features.md` al día; ROADMAP al día.
- [ ] `scripts/check.ps1 -Completo` en verde y `scripts/mutar.ps1` completo del bloque sin
      sobrevivientes.
