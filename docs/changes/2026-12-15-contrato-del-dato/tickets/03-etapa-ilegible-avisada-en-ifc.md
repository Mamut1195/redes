# 03: La etapa ilegible se avisa al exportar IFC

**Qué construir:** el revisor que corre `redes exportar ifc` (con o sin `--dry-run`) ve en el sobre
el aviso nuevo `W_IFC_ETAPA_ILEGIBLE` y, en el resumen, cada objeto cuya `etapa` no se puede leer
(un decimal con fracción, un booleano) con su código y el valor leído. Esos objetos se exportan igual,
fuera de todo grupo de etapa, sin redondear ni adivinar; una etapa «2» sigue en su grupo y una etapa
ausente o en blanco cuenta como «sin etapa» sin aviso. `redes esquema` publica el aviso con su
descripción. La guía (docs/04, IFC) lo documenta y se cierra el hallazgo ING-07.

**Bloqueado por:** 01 (comparte el golden de `redes esquema` y el despacho de la CLI)

**Modo:** AFK; la parte con Blender (CA-10) según la respuesta a la pregunta 1 de la puerta 2

**Cubre:** CA-09, CA-10, CA-11

**Dimensiones:** ING, UX, PRU, ARQ

## Criterios de aceptación
- [ ] Un test por CA-09, CA-10 y CA-11 que lo nombra, por la CLI; cada uno falla sin el cambio.
      CA-10 corre con Blender y, sin Blender, no sale como pasada en silencio.
- [ ] ING: el decimal sin fracción (`3.0`) sigue siendo la etapa `3` (D145); `3.5` y los booleanos
      son ilegibles; nada se redondea.
- [ ] UX: el aviso dice qué objeto, qué valor se leyó y que quedó fuera de los grupos de etapa, con
      una pista de qué pedir al proyectista; el golden de esquema cambia solo con el aviso nuevo.
- [ ] PRU: mutaciones de las ramas nuevas (fracción, booleano, blanco, ausente) sin sobrevivientes
      con `mutar -Solo`.
- [ ] ARQ: el catálogo del aviso vive en el núcleo y la CLI lo ve por la fachada, elemento a
      elemento; el texto `redes.escena_ifc/1` y el guion de Blender no cambian; `check` en verde;
      ING-07 cerrado en el registro de hallazgos.
