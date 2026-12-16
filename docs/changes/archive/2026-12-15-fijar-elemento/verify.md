# Verify: Fijar el elemento o la versión de un nodo (F25-06)

Ronda: 1 · Revisores: Claude de contexto limpio (spec; ARQ y estándares; DAT y FIA; SEG, ING y UX), adversario
con el binario real y juez Sonnet a ciegas sobre spec y diff · Rama `cambio/fijar-elemento` en `b58b4608`
(desde `main` `407d6992`; incluye la retro del 15/12, `3d1a563b`) · Criterios: `REVIEW.md` de `main` y la spec
aprobada con las respuestas de la puerta 2 (`plan.md`).

## Veredicto ronda 1: CAMBIOS REQUERIDOS (cerrada; ver «Ronda 2» al final)

Cinco bloqueantes. Tres son «proyecto dañado» reproducidos con el binario (el juez, que solo leyó, no los vio:
la sonda manda). Los 19 CA están implementados y nombrados por pruebas; seguridad e ingeniería sin bloqueantes.

## Compuerta (sondas)

| Sonda | Resultado | Evidencia |
|---|---|---|
| `check -Completo` | verde en `0513297d` (1826 pruebas, capa oficial estricta, banco release) | `evidencia/08-check-completo.txt` |
| Video de la demo | CLI y app, `.commit` = `0513297d`; después solo cambió `progress.md` | `evidencia/r1-demo-video.txt` |
| Mutación sobre el diff | 71 añadidas o reapuntadas, 71 detectadas; `-Comprobar`: 1140 patrones aplican | `evidencia/r1-mutar-*.txt` |
| `documentos.py tests` | rojo por la herramienta: no ve los `ca_16_*` de `element_picker/tests.rs` (no reconoce `tests.rs` en `src/`) | `evidencia/r1-documentos-tests.txt` |
| `regresion.py diff` | solo los dos avisos esperados por la puerta 2 | `evidencia/r1-regresion-diff.txt` |
| `regresion.py comparar` | 14 tests desaparecen; cotejados a mano, todos en la lista salvo los dos de `biblioteca.rs` (B5) | `evidencia/r1-regresion-comparar.txt`, `r1-tests-*.txt` |

## Bloqueantes

**B1 · DAT · `dat/proyecto-danado` · Copias de elementos compartidas por la carpeta.** `biblioteca/elementos/`
es de la carpeta y el cerrojo (D147) es por `.redes`; la poda de un guardado borra lo que no citan los `.redes`
y rescates en disco. Reproducido:
- app con `b.redes` fija `@1.1` y guarda; la CLI guarda `a.redes` sin `@1.0`; la app `Ctrl Z` y guarda: `b.redes`
  cita una copia que no existe, `proyecto info` da `copias_danadas` (`evidencia/r1-adv-1.txt`);
- dos CLI guardando `a` y `b` a la vez: 38 observaciones de un `.redes` citando una copia que falta, 5 tras un
  `fijar` con salida 0, y 10 `fijar` con `E_IO_*` (`r1-adv-2.txt`);
- `b.REDES` (mayúsculas) no cuenta como vecino: guardar `a` borra sus copias (`r1-adv-3.txt`;
  `unused_copies.rs:100`).
Criterio: REVIEW «Proyecto dañado»; spec DAT (todo nodo con referencia tiene su árbol y su copia) y CA-02, CA-12.
Cambio mínimo: cerrojo común de `biblioteca/elementos/` desde escribir copias hasta podar (guardar y rescate);
podar solo lo que este guardado dejó de citar y nadie cita; deshacer tras guardar puede reescribir su copia, o
guardar rechaza antes de escribir si una copia citada falta y no tiene sus bytes; nombres y extensiones sin
distinguir mayúsculas.

**B2 · FIA · `fia/error-tragado` · Poda fallida tras escribir el `.redes`.** Con un archivo de una copia
retenido, `fijar` sale `ok:false`, salida 7, con la ruta local absoluta en el mensaje, y el `.redes` ya está
escrito (`r1-adv-4.txt`). En la app la base del guardador no avanza y cada `Ctrl S` choca con
`E_PROJ_CAMBIO_EN_DISCO` (`saving.rs`, `finish_running`); lo señalaron DAT/FIA y el juez. Criterio: REVIEW
«Proyecto dañado» (la ventana pierde el guardado) y «Contrato roto» (`ok:false` con el cambio aplicado; un
agente lo repetiría). Revisa la respuesta del orquestador a la duda 2 del ticket 03. Cambio mínimo: un fallo al
podar no convierte el guardado en error: la orden sale `ok:true` y dice qué copia quedó sin borrar, sin ruta
absoluta; la app avanza su base cuando el `.redes` se escribió.

**B3 · UX · `ux/captura-faltante` · Capturas de CA-16 de antes del ticket 06.** `out/f25-06/sin-capas.png` y
`error.png` aún muestran «Modelos de la biblioteca», retirado en `7b333689`. Criterio: CA-16 y REVIEW (zona
`redes-app/src/`). Cambio mínimo: rehacer las capturas con el binario actual.

**B4 · ARQ · `arq/logica-fuera-de-lugar` · Tipos copiados en vez de bajarlos de capa.** `PinnedRow` y
`PinnedDensity` (`pinned_element.rs:126`, `:153`) copian `biblioteca::Component` y `model::Dato` con dos
conversores (`library_pin.rs:432`, `breakdown.rs:489`). Criterio: STANDARDS, Arquitectura («un tipo que un
módulo bajo guarda o lee y vive arriba baja de capa»). Cambio mínimo: bajar `Component` y `Dato` a una capa
baja con `pub use` donde estaban; el JSON del `.redes` no cambia.

**B5 · PRU · `pru/test-no-falla-sin-cambio` · Tests borrados fuera de la lista cerrada.** `biblioteca.rs`
pierde `a_model_writes_no_datum_its_glb_does_not_carry` y `aplicar_a_un_objeto_es_lo_que_usa_el_inspector`
con `aplicar_a` (D-2 (a)); y `assigning_a_model_from_a_library_outside_the_folder_is_refused`
(`propiedades_proyecto.rs`) no reaparece con ese nombre. Criterio: «Tests existentes que cambian» (lista
cerrada). Cambio mínimo: el orquestador amplía la lista con la razón (retiro de D-2 (a)) y el arreglo confirma
el equivalente del caso de propiedades en `asignar_piezas_horneadas` o lo restituye.

## Observaciones (máximo de REVIEW.md: 5) y su destino

1. Pistas y mensajes de `fijar`: `E_ARG_INVALID` lleva siempre la pista de `--codigo`/`--familia`, también por
   familia distinta o tramo (`fijar.rs:56`, `r1-adv-5.txt`); el rechazo por huella dice «la capa trae» cuando
   compara con la copia del proyecto (`session/element.rs:57`); una huella correcta en mayúsculas se rechaza
   como «otro contenido». Destino: arreglo de la ronda 2.
2. Selector «Elemento»: «fuente:» vacía en vez de «—» (`inspector.rs`); el rechazo queda bajo otro nodo al
   cambiar la selección (`element_picker.rs`, `refusal`). Destino: arreglo de la ronda 2.
3. Fachada y puerto: reexportaciones de `api` sin uso (`pin_on_request`, `PinRequest`,
   `resolve_assembly_for_uses`, `UseError`, `ELEMENT_ALTERED_WARNING`, `*_library_root`; `api.rs:285-310`) y
   `Storage` gana `folders` y `remove_folder` sin anotarlo en D61. Destino: arreglo de la ronda 2 (quitar las
   reexportaciones, anotar D61).
4. Sin capas no se comprueban los parámetros contra el árbol ya fijado (`library_pin.rs:282-297`); el dibujo
   de `@1.1` no se ve hasta guardar (`element_picker.rs:209`); la CLI trata una capa vacía como encendida y la
   app como apagada. Destino: tickets de F25 (docs/18, F25-28 a F25-30).
5. Lógica de dominio en los bordes: la CLI repite la comprobación de `redes.despiece/1` (`loose_element.rs:267`)
   y la app decide qué capa gana (`element_picker.rs:149`); la regla `fs-en-los-bordes` y la fila de
   Desviaciones de ARCHITECTURE.md no coinciden (retro `3d1a563b`). Destino: ticket de F25 (F25-31) y épica 14
   (la fila de Desviaciones con ADR).

Descartadas: CA-06 por familia sin códigos en el historial del nodo (lo pide la spec); `numero_pozos_ventilacion`
en `cadena-completa.redes` (viene del generador de `main`).

Para la `retro`: `documentos.py tests` no ve los tests en `src/**/tests.rs` y `regresion.py comparar` no
traduce rutas de la spec a ids de cargo (dejaron pasar B5); van con las clases que repita el registro.

## Ronda 2 (cierre) · 16/12 · Veredicto: APROBADO

Arreglo de un implementador nuevo en `5331e49c` y `4fd16c09`; revisor nuevo de contexto limpio sobre este
verify.md y `git diff 77a2f81d..1796c418`. Compuerta del arreglo: pruebas en rojo antes
(`evidencia/r2-rojo-b1-b2-nucleo.txt`, `r2-rojo-b1-b2-cli.txt`), `check -Completo` verde con 1842 pruebas
(`evidencia/r2-check-completo.txt`), `mutar -Solo` 30 de 30 detectadas y 1155 patrones que aplican. Demo de la
CLI y video de la app regrabados y sellados en `1796c418` (`~/.fabrica/demos/redes/2026-12-15-fijar-elemento/`);
capturas de CA-16 rehechas el 16/12 con el binario de `4fd16c09` (`out/f25-06/`, anotadas en su LEEME).

| # | Cerrado | Prueba |
|---|---|---|
| B1 | sí: cerrojo común de `biblioteca/elementos/` en guardar y rescate (`project_io.rs:84`, `rescue.rs:92`); poda solo de lo que el guardado dejó de citar (`unused_copies.rs:57-115`); copia citada que falta → `E_PROJ_COPIA_DANADA` antes de escribir (`project_io.rs:112`); minúsculas | `b1_*` en `undo_and_save.rs` (incluidos dos hilos × 20 vueltas en disco) y `b1_a_project_named_in_capitals…` con el binario |
| B2 | sí: `ok:true` con `data.copias_sin_borrar`, sin ruta absoluta; la app avanza su base | `b2_a_copy_held_open_stays_and_fijar_is_ok…`, `fia_b2_…`, `b2_…` de la app |
| B3 | sí | capturas del 16/12 sin «Modelos de la biblioteca», con «fuente: —» |
| B4 | sí: `base/breakdown_row.rs` con `pub use`; salen `PinnedRow`, `PinnedDensity` y sus conversores | `check -Completo` |
| B5 | sí: lista ampliada; el caso SEG-02 sigue como `baking_into_a_library_outside_the_folder_is_refused` | — |
| Obs. 1–3 | sí | `obs1_*`, `obs2_*`; D61 (f) anota `folders`, `remove_folder` y el orden de cerrojos |

Sin bloqueantes nuevos (sin interbloqueo: el cerrojo del `.redes` siempre antes que el de la carpeta; ningún código
`E_*` nuevo). Observaciones de la ronda 2, con destino (tickets nuevos de F25 en docs/18 al entregar):
1. Copias huérfanas que ningún guardado posterior poda (la conservada por el historial de la app, la de un
   rescate o la de un guardado fallido); docs/04 dice más de lo que pasa (`unused_copies.rs:89`). Destino:
   ticket F25 de poda explícita y nota en docs/04.
2. Con B4 las filas de `despiece` del `.redes` escriben `null` donde `PinnedRow` omitía el campo
   (`base/breakdown_row.rs:19-41`); no rompe nada frente a `main` (`/11` nace aquí). Destino: decisión anotada en
   D136 (se acepta) o `skip_serializing_if` en el mismo ticket.
3. El rescate al cerrar espera el cerrojo de la carpeta hasta 10 s; si otro proceso lo retiene más, el rescate
   falla (`rescue.rs:92`). Destino: ticket de fiabilidad de F25.
4. Todos los guardados de una carpeta con copias se serializan, también los de proyectos sin elementos
   (`unused_copies.rs:41`). Destino: nota en docs/04.
5. `with_copies_not_removed` envuelve un `data` que no es objeto en `resultado` (`redes-cli/src/main.rs:977`).
   Destino: el ticket de la observación 1.
