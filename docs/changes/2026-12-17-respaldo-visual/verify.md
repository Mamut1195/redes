# Verify: Respaldo visual (VR-04, VR-05, VR-06, VR-07)

Ronda: 1 · 19/12 · Revisores: Claude de contexto limpio (spec; estándares y ARQ; ING, UX y SEG; FIA y PRU; DAT y
REN, que mide con los binarios release), adversarios cortos por ticket y de la tanda 1, y juez Sonnet a ciegas ·
Rama `cambio/respaldo-visual` en `436c6c92` (código; después solo documentos) desde `main` `5baf4f05` ·
Criterios: `REVIEW.md` de `main` y la spec con sus enmiendas ratificadas por Jonnathan (bitácora de `progress.md`).

## Veredicto ronda 1: CAMBIOS REQUERIDOS

Cuatro bloqueantes, todos estrechos: dos de texto que se muestra (un número de proporción presentado como dato y un
rótulo que pide CA-21), uno de STANDARDS (un largo por omisión callado) y uno de documento (CA-19 no dice todo lo que
cambia en las salidas). El juez a ciegas no encontró bloqueantes vigentes de los adversarios; el contrato
(`redes esquema`, sobres, `E_*`, `COMMAND_SPECS`, journal) sale idéntico a `main` con el binario.

## Compuerta

| Sonda | Resultado | Evidencia |
|---|---|---|
| `check -Completo` | verde en `a5f65032` (32,1 min, con `NEXTEST_TEST_THREADS=6`) | `evidencia/08-cierre.md` |
| Video y capturas | `.commit` = `a5f65032`; capturas aprobadas por Jonnathan el 18/12 y el 19/12 | `evidencia/08-cierre.md`, `progress.md` |
| Mutación sobre el diff | 82 del cambio, 82 detectadas con `-Solo` | `evidencia/08-cierre.md` |
| `documentos.py tests` | en orden tras `77ccb425` (CA-20 con prueba propia, vista en rojo) | `evidencia/r1-compuerta.txt` |
| `regresion.py diff` | solo el aviso de la lista «Tests existentes que cambian», ratificada el 18/12; el falso positivo de `cam.fit(` se quitó en `436c6c92` | `evidencia/r1-compuerta.txt` |
| DAT y REN con binarios | contrato idéntico; solo difieren `validar`, `.glb` y Blender en los objetos esperados; todos los topes de CA-04 cumplen | `evidencia/revisar-r1-dat-ren.md` |

## Bloqueantes

**B1 · ING · `ing/dato-sin-fuente` · La nota del radio imposible muestra el cuerpo dibujado como cifra.**
`crates/redes-core/src/piece_inputs.rs:1457`: «el declarado (0.03 m) es menor que el radio exterior dibujado del
codo (0.07 m)»; el 0.07 m es `fitting_body_radius_m`, proporción de dibujo (1,15 × tubo o 0,55 × DN). Criterio:
REVIEW.md «Número sin fuente» y la spec (Decisiones: el cuerpo del accesorio «no se muestra como número»).
Cambio mínimo: «es menor que el cuerpo dibujado del codo», sin cifra. Cierre: `git grep -n "radio exterior dibujado
del codo (" crates` vacío y la prueba de `crates/redes-core/tests/piezas_de_respaldo.rs` (~573) con el texto nuevo.

**B2 · ING · `pru/criterio-sin-test` · Sin `radio_curvatura`, la nota no dice «sin especificación de fabricante».**
`crates/redes-core/src/piece_inputs.rs:1447` dice «sin radio de curvatura declarado». Criterio: CA-21 (el 1 DN se
rotula «sin especificación de fabricante»). Cambio mínimo: usar `catalogue::NO_MANUFACTURER_SPEC` en esa nota.
Cierre: la prueba de `piezas_de_respaldo.rs` (~543) pide el rótulo.

**B3 · FIA · `fia/error-tragado` · Largo del canal de la reja por omisión callado.**
`crates/redes-core/src/piece_inputs.rs:951`: si la receta embebida no da el largo, `unwrap_or(0.0)` dibuja un canal
de 0 m y lo escribe en las notas. Criterio: STANDARDS, Fiabilidad e Ingeniería (sin valor por omisión: «—» con su
motivo). Cambio mínimo: `Option<f64>`; con `None`, la reja se dibuja con la proporción de antes y la nota dice «—» y
por qué. Cierre: prueba en `crates/redes-core/tests/reja_en_su_canal.rs` con una receta sin ese largo.

**B4 · DAT · `arq/contrato-roto` (documento) · CA-19 no dice todo lo que cambia en las salidas.**
`docs/changes/2026-12-17-respaldo-visual/spec.md:218-226` y el comentario de `BLENDER_SCENE`
(`crates/redes-core/tests/respaldo_visual.rs:1623-1631`): Blender cambia también en AX-002 y TB-203 (bocas de CA-06,
aceptado por Jonnathan el 19/12); el `.glb` cambia en RJ-001 y RJ-002 (canal de CA-15); CA-19 atribuye al `.glb`
rótulas y anillos que no lleva (medido). Cambio mínimo: CA-19 y el comentario dicen lo medido en
`evidencia/revisar-r1-dat-ren.md`. Cierre: juicio (lectura contra la tabla de objetos de esa evidencia).

## Observaciones (máximo de REVIEW.md: 5) y su destino

1. FIA · `side_links` lee la dirección del tramo sin quitar vértices repetidos: con el vértice repetido en el tramo
   alineado y solo quiebre de pendiente, ese tramo saldría «de costado» y en ámbar (`routing.rs:362-367`,
   `piece_inputs.rs:296-306`). Destino: ronda 2, con una prueba que lo decida.
2. PRU · Sin prueba de válvula con uno o tres tramos (FIA «no se juzga») ni del vértice repetido en el extremo
   `from` (`routing.rs:134-138`, `:265`); NaN da «giro de NaN°» (FIA-08, `routing.rs:202`). Destino: ronda 2
   (pruebas, mutaciones de `let [a, b]` y de `first:`, `is_finite`).
3. REN · Armar la escena de 20 000 tramos se duplica, dentro del tope de CA-04 (cifras en `evidencia/revisar-r1-dat-ren.md`), por el ticket 01
   y las juntas de 48 triángulos del 09 (`scene3d.rs:1235`, `count_near_cells` arma la malla para contar). Destino:
   ronda 2 lo escribe en docs/21 §4.45; contar por fórmula va al backlog.
4. UX · Estados sin captura: válvula con quiebre solo de pendiente, reja sin atributos, codo con radio imposible, y la
   nota de CL-307 cortada en el inspector de `07-reja-*.png`. Destino: ronda 2 saca la de la nota de CL-307 (CA-17)
   con `--tree`; el resto, backlog.
5. ARQ y estándares · `routing` guarda presentación (`SIDE_PIPE_AMBER` copia el color de la app sin prueba que los
   ate, `MarkedStretches`, `on_axis`) y depende de `piece_inputs::valve_axis_in_plan`; `gltf` aloja corridas de
   tubo solo de la GPU; identificadores nuevos en español en `parts_cadena.rs:391-447` (D13); el mensaje de
   `validar` afirma «entra de costado» sobre una convención de dibujo (D45). Destino: backlog (VR), salvo la prueba
   que ata el ámbar al color de la app, que va en la ronda 2.

Descartados: «(D150)» en la nota (la redacción de CA-13 lo incluye); capturas sin visto (aprobadas el 19/12);
CA-20 sin prueba (cerrado en `77ccb425`).

## Ronda 2 · 19/12 · arreglo `a20b9ba4`, `902ccae2`, `36a9e419`: CAMBIOS REQUERIDOS

Por comando (`evidencia/cierre-r2.txt`): B1, B2 y B3 cerrados; `check -Completo` verde en el arreglo y 20 de 20 mutaciones detectadas (`evidencia/arreglo-r1.md`). Revisor de cierre (B4 es de juicio): B1, B2 y B3 cerrados leyendo el diff; B4 sigue abierto en dos frases: CA-19 atribuía AX-003 a las bocas de CA-06 (es un codo curvo de CA-21, y sus tubos se recortan también por CA-21) y el comentario de `BLENDER_SCENE` decía que el ticket 07 no movía «nothing else» que RJ-002, CL-307 y CL-308. Observaciones 1 a 4 de la ronda 1 cerradas por el arreglo; la 5 (ARQ y D13), al backlog VR, con los identificadores nuevos en español de `parts_cadena.rs:396-401`. Observaciones nuevas del revisor de cierre: la rama `unwrap_or_else(chamber_edge)` de `pipe_layout.rs:503` sin prueba propia, y la prueba de librería `parts_cadena.rs:803` solo cubierta por `check -Completo`; al backlog VR.

Arreglo de B4 (solo texto, commit `c023606d`): CA-19 dice «AX-001 y AX-003 (los codos curvos de CA-21) y AX-002 (las bocas de CA-06)» y «los recortes de CA-06, CA-16 y CA-21»; el comentario nombra RJ-001 y las cámaras de obra en el ticket 07 y los dos codos curvos.

## Ronda 3 · 19/12 · arreglo `c023606`: APROBADO

Revisor de cierre: B4 cerrado; cada objeto de CA-19 y de los comentarios de las huellas lleva la causa medida en `evidencia/revisar-r1-dat-ren.md`, sin contradicciones; ningún hallazgo nuevo de la lista «Bloquea». Sin bloqueantes abiertos. Observaciones abiertas y su destino: backlog VR-21 (docs/18), que recoge la 5 de la ronda 1, las de la ronda 2 y los abiertos UX-01, FIA-06 y UX-04 de la ronda 0. Pendiente antes de entregar: la pasada completa del catálogo de mutaciones (1415 patrones), que el ticket 08 dejó para revisar o entregar.
