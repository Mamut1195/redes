# 08: Cierre: demo, cifras, salidas sin cambios, cadena horneada y documentos

**Qué construir:** lo transversal del cambio: la prueba de feature `respaldo-visual` que se graba
(guion de la app con `--video` sobre la cadena sin hornear: VL-110 de cerca con el tubo redondo y sus
juntas; AX-002 y AX-001 con los tubos en sus bocas; el quiebre de TB-003 con su rótula; VL-108 con el
tubo de costado en ámbar y la nota del inspector; RJ-002 en planta con los colectores en su canal;
más `redes validar --solo cambio_direccion` con el aviso de VL-108), las capturas de aprobación
rehechas con el binario del commit que se revisa, las cifras «después» del banco, la comprobación de
que las salidas de datos y la cadena horneada no cambiaron, y los documentos vivos al día.

**Bloqueado por:** 02, 04, 06, 07, 09

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-03, CA-04, CA-05, CA-19, CA-20

**Dimensiones:** PRU, REN, DAT, UX, ARQ

**Toca:** guion de la app de la feature en `demos/` y su prueba (la recorre `versioned_scripts`);
`docs/fabrica/features.md`; docs.

## Criterios de aceptación
- [ ] PRU: la prueba de feature `respaldo-visual` corre en `check` y `scripts/demo.ps1 respaldo-visual`
      deja el video (recorre CA-03, CA-08, CA-10, CA-13, CA-18) con su `.commit`.
- [ ] CA-05 y CA-19 (DAT): las huellas de la cadena sin hornear, contra las sembradas en el 01 sobre
      `main`: `cantidades`, despiece, DXF, GeoJSON, `perfil`, `proyecto info` y journal idénticos;
      `validar` difiere solo en lo del 05; el `.glb` solo por los recortes de CA-06 y CA-16 y las
      rótulas de CA-07; la revisión no cambia. Evidencia con el binario de `main` y el de la rama.
- [ ] CA-20: sobre la cadena horneada de `demo/`, la prueba de escena de VR-03 (mismas mallas
      horneadas) y la guardia sin Blender de la cadena horneada en verde sin rehornear; captura
      `--snap --scene validar --objeto VL-110 --sin-terreno --distancia 2.5` con su `.commit`.
- [ ] CA-04 (REN): docs/21 con el tiempo de armar la escena, sus MB, los bytes por objeto y el primer
      cuadro de `--snap --scene iso` con 20 000 tramos antes (01) y después (con todo el cambio), en
      release, con la orden para reproducirlos; primer cuadro ≤ +20 %.
- [ ] UX: capturas de aprobación (CA-03, CA-08, CA-13, CA-18, CA-20) rehechas en `out/respaldo-visual/`
      con el binario del último commit, cada `.commit` igual a ese commit.
- [ ] Documentos: docs/22 (D-1 (a), D-2 (a) y las precisiones: nivel cercano de celda, rótula, recorte
      en la boca, largo del canal en compilación, descripción de `cambio_direccion`), docs/02, docs/04,
      docs/18 (VR-04…VR-07 hechos), docs/23 y `docs/fabrica/features.md` al día; `scripts/check.ps1
      -Completo` en verde y `scripts/mutar.ps1` completo del bloque sin sobrevivientes.
