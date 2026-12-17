# Verify: Paridad CLI–app (ROADMAP 15)

Ronda: 1 · 17/12 · Revisores: Claude de contexto limpio (spec y contrato; ARQ, SEG, ING, DAT/FIA y REN),
adversario con los binarios release y juez Sonnet a ciegas · Rama `cambio/paridad-cli-app` en `d305ad85` (desde
`main` `8c2d4fbc`) · Criterios: `REVIEW.md` de `main`, la spec aprobada con sus enmiendas (CA-11 y la lista de
«Tests existentes que cambian», ratificada) y las respuestas de la puerta 2.

## Veredicto ronda 1: CAMBIOS REQUERIDOS

Dos bloqueantes: uno reproducido con el binario y uno de la guardia. Los 29 CA tienen prueba; los sobres
existentes solo ganan campos (comparado con el binario de `main`); ninguna lectura escribe; el juez dio APROBADO.

## Compuerta

| Sonda | Resultado | Evidencia |
|---|---|---|
| `check -Completo` | verde en `1133d9f6`; CA-29 de punta a punta en su paso | `evidencia/12-check-completo.txt` |
| Video y capturas | `.commit` = `1133d9f6`; después solo docs | `evidencia/r1-video-capturas.txt` |
| Mutación sobre el diff | 120: 119 detectadas por una prueba, 1 solo por no compilar (`rescate-ilegible-como-ausente`), 0 sobrevivientes | `evidencia/r1-mutacion.txt` |
| `regresion.py comparar` | sin regresión escondida; 14 tests movidos al núcleo, todos en la lista ratificada | `evidencia/r1-regresion.txt` |
| `documentos.py tests` | en orden | `evidencia/r1-documentos-tests.txt` |

`regresion.py diff --base main` da los avisos esperados de la enmienda ratificada de la lista (compara con la
primera spec aprobada), no regresiones.

## Bloqueantes

**B1 · FIA · `fia/error-tragado` · `terreno aspecto` falla al leer un azimut casi cero.** Con
`vista_terreno.luz_azimut_grados = -1e-14` en el `.redes`, `terreno aspecto` sin opciones y con `--curvas si`
devuelve `E_ARG_INVALID` «--luz-azimut 360: fuera de rango» (`evidencia/r1-adv-1.txt`): el saneo lleva el valor a
[0, 360) con `rem_euclid`, el redondeo da exactamente 360 y la validación lo rechaza (`crates/redes-cli/src/terreno.rs`).
Criterio: CA-15 y CA-27 (leer sin cambios responde). Cambio mínimo: el saneo deja el azimut en [0, 360) también
tras el redondeo, y sin opciones no se valida lo leído; prueba con `-1e-14` y `-1e-300`.

**B2 · PRU · `pru/test-no-falla-sin-cambio` · La guardia PARIDAD corre contra el `redes.exe` que haya.** Si solo
cambia `redes-app`, `check` prueba la app sin recompilar `redes-cli`; con el `target\debug\redes.exe` de otra rama
falla en falso (5 de 8, `evidencia/r1-adv-4.txt`) y con uno más nuevo pasaría en falso; si solo cambia
`redes-cli`, quedan fuera `card_parity_tests`, `cli_reads_as_app` y `cli_equals_app` (`scripts/check.ps1:215-244`).
Criterio: CA-22, CA-23 y la fila `paridad` del mapa de determinismo. Cambio mínimo: compilar `redes-cli` antes de
las pruebas siempre que entren `redes-app` o `redes-cli`, y ampliar el filtro a esas pruebas; siembra que lo pruebe.

## Observaciones (máximo de REVIEW.md: 5) y su destino

1. Pistas que faltan o engañan: el error de `api::aplicar` en `terreno aspecto` sale sin pista
   (`terreno.rs:137`); `WITHOUT_LOCK_HINT` no nombra `objeto ver` (`main.rs:796`); `perfil --colector ZZ-1` dice
   «el tramo» aunque admite un pozo; `proyecto historial --codigo` con un código que nunca existió da la lista vacía
   sin pista (`evidencia/r1-adv-6.txt`). Destino: arreglo de la ronda 2.
2. Fachada con reexportaciones sin uso de producción (`history_label`, `TerrainCounts`, `WeightLine`, `LookRange`,
   `LOOK_RANGES`, `support_discrepancy`, `SUPPORT_DISCREPANCY_SOURCE`, `survey_density_at`; `api.rs`) — tercera vez
   de `arq/contrato-roto`; y `family_sheet` lee el disco con `DiskStorage` fijo desde `object_card`
   (`family_sheet.rs:204`, `:226`). Destino: arreglo de la ronda 2 (quitar reexportaciones; usar las variantes
   `_in(&dyn Storage)`), y en la próxima retro la guardia de reexportaciones sin uso.
3. Lo que la spec debe decir: `inspector-atributos` se compara sin mayúsculas (la app lo pinta en versalitas;
   CA-24 dice «carácter a carácter»); `valor` es el número mostrado (redondeado como el texto); el texto de la pista
   de `perfil` cambió (lo pide la sección UX); `elemento` solo en la cabecera de un nodo. Destino: anotarlo en D154
   y en la spec en la ronda 2.
4. La mutación `rescate-ilegible-como-ausente` solo se detecta porque no compila. Destino: arreglo de la ronda 2
   (reemplazo que compile).
5. Para después, con ticket: la app y el núcleo arman la ficha por separado (la app debería pintar las `CardRow`);
   la red de un objeto vive en `view`; filas «presentación» con un camino citado y sin comprobar
   (`leyenda-ortofoto`, `perfil-tabla-`); el peso cita solo la fuente de la densidad; `--densidad-lado-max` admite
   lo que la app no deja (5–200 m); con el cerrojo retenido sale `E_IO_FALLO` y no `E_IO_BLOQUEADO`. Destino:
   docs/18 §PC (PC-08…PC-12).

Descartado: un rescate de otro proyecto sale «recuperable» (regla anterior de C5, ya registrada).

## Ronda 2

Implementador nuevo con B1, B2 y las observaciones 1–4; luego `check -Completo`, `mutar -Solo` del arreglo y una
ronda de cierre con un revisor nuevo sobre este verify.md y el diff del arreglo.

## Ronda 2 (cierre) · 17/12 · Veredicto: APROBADO

Arreglo de un implementador nuevo en `01b7badb` (`d327aef3` añade evidencia); revisor nuevo de contexto limpio sobre
este verify.md y `git diff 4eb8aa4a..HEAD`, que repitió B1 con el binario release (`evidencia/r2-cierre-1.txt` …
`r2-cierre-3.txt`). Compuerta del arreglo: pruebas en rojo antes (`evidencia/r2-rojo-*.txt`), siembra de B2
(`evidencia/r2-siembra-b2.txt`), `check -Completo` verde (`evidencia/r2-check-completo.txt`), mutaciones del código
tocado detectadas por una prueba (`evidencia/r2-mutar-solo.txt`, `r2-mutacion-detalle.txt`). Demo regrabada con
`.commit` = `01b7badb` en `~/.fabrica/demos/redes/2026-12-17-paridad-cli-app/`.

| # | Cerrado | Prueba |
|---|---|---|
| B1 | sí: azimut saneado en [0, 360) y lectura sin opciones sin validar | `an_azimuth_a_hair_under_zero_or_at_360_is_read_as_zero`, `a_read_azimuth_a_hair_under_zero_reads_and_takes_a_change`; con el binario `-1e-14`, `-1e-300` y 360 leen 0 |
| B2 | sí: `check` compila `redes-cli` antes y el filtro incluye `card_parity`, `cli_reads_as_app`, `cli_equals_app` | siembra con el `redes.exe` de `main` |
| Obs. 1–4 | sí | pistas con prueba; `W_HISTORIAL_CODIGO_DESCONOCIDO` aceptado (lo pidió la observación 1; aditivo, publicado, en D154) |

La enmienda de la spec de la ronda 2 (aviso nuevo, golden +5 y la lista de tests de esta feature que cambian) la
ratifica el orquestador con la regla de Jonnathan (acepta las recomendaciones). Observaciones nuevas, con destino:
1. `api.rs:107` reexporta `object_card_in`, que solo usan pruebas del núcleo (cuarta vez de `arq/contrato-roto`).
   Destino: guardia de reexportaciones sin uso en la próxima retro.
2. La mutación `inspector-peso-despiece-oculto` (`scripts/mutar.ps1:1454`) ya no compila tras quitar `WeightLine`
   de la fachada. Destino: la próxima retro, junto con el defecto de `[regex]::Replace` de `mutar.ps1` (reemplaza
   todas las apariciones) que encontró el arreglo.
