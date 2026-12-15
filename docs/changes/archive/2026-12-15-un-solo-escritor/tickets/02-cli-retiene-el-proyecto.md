# 02: La CLI retiene el `.redes` de abrir a guardar

**Qué construir:** toda orden de `redes` que abre un proyecto, salvo con `--dry-run`, retiene su
`.redes` antes de abrirlo y lo suelta después de guardar o de decidir que no guarda; otra orden
sobre el mismo `.redes` espera y luego abre la revisión vigente. El único guardado de la CLI guarda
con la revisión abierta (y la comprobación del núcleo); las órdenes que crean un proyecto también
guardan bajo el cerrojo. Si el cerrojo no llega a tiempo, el sobre es `E_IO_BLOQUEADO`, salida 7,
nombrando el archivo, y el proyecto no se toca. La guardia del canal único cuenta la nueva forma de
guardar.

**Bloqueado por:** 01

**Modo:** AFK

**Cubre:** CA-01, CA-02, CA-07, CA-08, CA-09

**Dimensiones:** ARQ, DAT, FIA, UX, PRU

## Criterios de aceptación
- [ ] CA-01: dos `redes aplicar --comandos` lanzados a la vez, cada uno con una observación sobre un
      objeto distinto: los dos sobres `ok:true`, el `.redes` trae las dos observaciones y su revisión
      subió en dos.
- [ ] CA-02: dos importaciones de topografía distintas a la vez sobre un `.redes` con superficie: el
      `.redes` abre, cita un archivo de terreno que existe y es el de la orden que guardó última.
- [ ] CA-07: con un proceso que retiene el `.redes` y lo suelta, la segunda orden espera y corre; con
      el mismo dueño más de 10 s, la segunda termina con `E_IO_BLOQUEADO`, salida 7, nombrando el
      archivo, y el `.redes` queda igual byte a byte.
- [ ] CA-08: un proceso que tomó el cerrojo y murió sin soltarlo no bloquea a la orden siguiente.
- [ ] CA-09: una orden con `--dry-run` corre sin esperar mientras otra retiene el `.redes`.
- [ ] ARQ: la guardia del canal único exige exactamente una llamada a la nueva forma de guardar y
      ninguna a la vieja en la CLI (cambio listado en la spec); la CLI solo llama a la fachada.
- [ ] UX: una orden que esperó el cerrojo no imprime nada distinto del sobre final; la pista de
      `E_PROJ_CAMBIO_EN_DISCO` en la CLI dice que se vuelva a correr la orden.
- [ ] PRU: las pruebas lanzan el binario real en procesos paralelos; `scripts/mutar.ps1 -Solo` sobre
      la retención en `run` (quitarla rompe CA-01) sin sobrevivientes.
