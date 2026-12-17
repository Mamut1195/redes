# 09: Cierre: demo, cifras, decisiones y documentos

**Qué construir:** lo transversal del cambio: la prueba de feature `vista-de-cerca` que se graba
(guion de la app con `--video`: la cadena horneada de cerca en VL-110; VL-111 fijada con el tubo en
sus bridas y la nota de discrepancia; un clic sobre TB-112 a 2,5 m que lo elige y **Acercar**; un
clic sobre CL-403 en isométrica; el halo apagado y encendido desde la cinta), las capturas de
aprobación rehechas con el binario del commit que se revisa, las cifras medidas, las decisiones
registradas y los documentos vivos al día.

**Bloqueado por:** 02, 04, 06, 08

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-04, CA-05, CA-06, CA-11, CA-16, CA-17

**Dimensiones:** PRU, REN, ARQ, UX

**Toca:** guion de la app de la feature en `demos/` y su prueba (la recorre `versioned_scripts`);
`docs/fabrica/features.md`; docs; AGENTS.md («Trampas»: rehornear la cadena demo si cambia una receta).

## Criterios de aceptación
- [ ] PRU: la prueba de feature `vista-de-cerca` corre en `check` y `scripts/demo.ps1 vista-de-cerca`
      deja el video (recorre CA-04, CA-05, CA-06, CA-09, CA-11, CA-16, CA-17) en
      `~/.fabrica/demos/redes/<cambio>/` con su `.commit`.
- [ ] UX: las capturas de aprobación (CA-04, CA-05, CA-11, CA-16, CA-17, CA-19) rehechas en
      `out/vista-de-cerca/` con el binario del último commit, cada una con su `.commit` igual a ese
      commit.
- [ ] REN: docs/21 con el tiempo de armar la rejilla con 20 000 tramos antes y después, los examinados,
      el tiempo de abrir la cadena y de un cuadro en la GPU antes y después, y el tamaño de la cadena
      horneada en el repo, cada cifra con su orden para reproducirla.
- [ ] ARQ: docs/22 con D-1…D-4 y las precisiones de la spec (claves `btn-acercar` y `cinta-halo`,
      `asignar_piezas_horneadas` sin `commit` cuando nada cambia, umbral `elemento_apoyo_tolerancia_m`);
      docs/28 con la colocación por las bocas (D149).
- [ ] docs/02 (features), docs/04, docs/18 (VR-01, VR-02, VR-03, VR-08 hechos), docs/23 y
      `docs/fabrica/features.md` al día.
- [ ] `scripts/check.ps1 -Completo` en verde y `scripts/mutar.ps1` completo del bloque sin
      sobrevivientes.
