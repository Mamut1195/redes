# 06: Retirar `asignar_modelo` y subir a `redes.project/11` (contraer)

**Qué construir:** con la CLI y la app ya en `asignar_elemento`, sale `asignar_modelo` de la lista
cerrada de `Comando`, de su tabla y del canal (rama de presentación y la asignación de modelo con
volumen y área de fuente `modelo:<id>`); la lista vuelve a 17 `op` (D136). `redes biblioteca aplicar`
sigue reconocida solo para fallar con `ok:false`, salida ≠ 0 y la pista de `redes biblioteca fijar`
(D-2 (a)). Una pieza propia entra como elemento de la capa usuario (`biblioteca importar --glb …
--capa usuario`) y, fijada en un nodo, cuenta las filas de su despiece con su fuente. El esquema del
proyecto sube a `redes.project/11` (D-3 (a)): un `.redes` anterior, con o sin `asignar_modelo` en su
journal, da `E_PROJ_SCHEMA` (salida 4) con la versión que trae, la que abre Redes y que se regenera
reimportando la entrega; los `.redes` versionados del repo se regeneran. `asignar_piezas_horneadas` y
`biblioteca hornear` no cambian.

**Bloqueado por:** 04, 05

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-15, CA-18, CA-19

**Dimensiones:** ARQ, DAT, ING, UX, PRU

**Toca:** `base` (`Comando`, `COMMAND_SPECS`, `SCHEMA_VERSION`), `session` (rama de presentación),
`biblioteca` (la asignación de modelo que queda sin uso), `error` (texto de `E_PROJ_SCHEMA`), la CLI
(`biblioteca aplicar` con la pista; los ayudantes de ruta que usa `hornear` pasan a `hornear`; el
archivo de la orden vieja sale), `demo/*.redes` regenerados, `scripts/mutar.ps1` (mutaciones de la
orden y de la rama viejas reapuntadas o retiradas, con BOM). Pruebas que cambian, todas listadas en la
spec: golden de `esquema`, `command.rs`, `presentation.rs`, `session/tests.rs`,
`tests/propiedades_proyecto.rs`, `tests/reimportar.rs` del núcleo y de la CLI, `contrato.rs`,
`pieza_propia.rs`; más las de la Duda 1 del plan si Jonnathan las acepta.

## Criterios de aceptación
- [ ] CA-15 (parte): `redes esquema` publica `asignar_elemento` con sus campos y su descripción, no
      publica `asignar_modelo`, la lista de `op` tiene 17 entradas, publica `biblioteca fijar` y ya no
      `biblioteca aplicar` como orden que escribe.
- [ ] CA-18: `redes biblioteca aplicar` da `ok:false`, salida ≠ 0 y la pista nombra `redes biblioteca
      fijar`; un `.glb` propio con despiece importado con `--capa usuario` y fijado en un nodo da en
      `cantidades` las filas de su despiece con su fuente.
- [ ] CA-19: un `.redes` `/10` (con y sin `asignar_modelo` en el journal) da `E_PROJ_SCHEMA`, salida
      4, con `/10`, `/11` y la pista; `demo/*.redes` abren en `/11`.
- [ ] El diff del golden contra `main` es exactamente el de CA-15 y CA-19 (más la Duda 2 si se
      aprueba).
- [ ] ARQ: ningún llamador de lo retirado queda; `reimportar` conserva el modelo horneado (D64) con
      `asignar_piezas_horneadas`; guardias en verde.
- [ ] ING: ningún dato con fuente `modelo:<id>` se escribe ya; lo horneado sigue igual.
- [ ] `scripts/mutar.ps1 -Solo` sin entradas que apunten a código retirado y sin sobrevivientes.

## Pruebas (TDD)
Primero CA-18 y CA-19 con el binario real (fallan: la orden aún aplica y el esquema es `/10`), luego
el retiro.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- `biblioteca aplicar` que devuelve `ok:true`.
- `SCHEMA_VERSION` aceptando la anterior.
Cero sobrevivientes.

## Documentos
docs/04 (guía): sale `biblioteca aplicar`, entra la pieza propia por `importar --glb --capa usuario` +
`fijar`. `skills/redes-modelado` (referencias que nombran `biblioteca aplicar`). ARCHITECTURE.md,
sección Contratos: `redes.project/11` (sección no normativa).
