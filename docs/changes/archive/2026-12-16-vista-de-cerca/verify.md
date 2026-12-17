# Verify: Vista de cerca (VR-01, VR-02, VR-03, VR-08)

Ronda: 1 · 16/12 · Revisores: Claude de contexto limpio (spec; ARQ, estándares, REN y DAT; UX, ING, SEG y FIA),
adversario con los binarios release y juez Sonnet a ciegas sobre spec y diff · Rama `cambio/vista-de-cerca` en
`2cf396e8` (desde `main` `85439f8b`; incluye la retro del 16/12) · Criterios: `REVIEW.md` de `main` y la spec
aprobada con las respuestas de la puerta 2 (`plan.md`) y la enmienda de CA-16.

## Veredicto ronda 1: CAMBIOS REQUERIDOS

Cinco bloqueantes, cuatro reproducidos con los binarios. El juez, que solo leyó, dio APROBADO: la sonda manda.
Los 19 CA tienen prueba; ING (D4, D6, D149) y la lista de tests que cambian, sin problemas.

## Compuerta

| Sonda | Resultado | Evidencia |
|---|---|---|
| `check -Completo` | verde (cierre del ticket 09) | `evidencia/09-check-completo.txt` |
| Video y capturas | videos y 14 de 20 capturas en `6e8a1477`; después solo docs y la descripción del guion | `evidencia/r1-video-capturas.txt` |
| Mutación sobre el diff | 48 de 48 detectadas; `-Comprobar`: 1202 patrones aplican | `evidencia/r1-mutar.txt` |
| `documentos.py tests` | en orden | `evidencia/r1-documentos-tests.txt` |
| `regresion.py diff` y `comparar` | sin regresión escondida; desaparece 1 test, listado en la spec (se partió en CA-01 y CA-02) | `evidencia/r1-regresion-*.txt`, `r1-tests-*.txt` |

## Bloqueantes

**B1 · DAT · `dat/proyecto-danado` · `--preferencias` reemplaza un archivo ajeno.** Con `--preferencias
victima.redes` y Halo (botón o `H`), `victima.redes` pasa de 149 070 B a 56 B (`evidencia/r1-adv-3.txt`), e igual con un `.json` de 6 KiB o de
otro `schema`, aunque la barra ya dijo «Preferencias ilegibles» (`evidencia/r1-adv-3.txt`). Además todo argumento
terminado en `.redes` se abre como proyecto (`main.rs:1218`), y `--preferencias --sin-halo` toma la opción como
ruta y crea un archivo `--sin-halo` (`r1-adv-6.txt`). Criterio: REVIEW «Proyecto dañado»; spec SEG («lo que no se
entiende se ignora») y docs/04 («el archivo no se toca»). Cambio mínimo: nunca escribir sobre un archivo que no se
leyó como `redes.preferencias/1` (solo si falta o está vacío); `--preferencias` exige un valor que no sea otra
opción y ese valor no se abre como proyecto.

**B2 · UX · `ux/estado-faltante` · CA-09 no se cumple en la ventana por omisión.** 13 clics sobre el trazo de
CL-403 en `--scene iso` a 1280 × 800 eligen TF-001 o PZ-403, ninguno CL-403 (`r1-adv-1.txt`); la prueba de la app
pasa solo a 1920 × 1080 (`inspector/tests.rs:674`). Criterio: CA-09. Cambio mínimo: la marca lejana de un nodo
(símbolo de lejos, no su pieza dibujada) no gana a un tramo cuyo trazo está bajo el clic; prueba a `WINDOW_SIZE`.

**B3 · REN · `ren/sin-medicion` · La rejilla de selección se rehace en cada clic.** `pick` la arma y `rebuild` la
tira (`main.rs:1918`, `:567`): cada clic paga el armado entero (5 → 12 ms encuadrada con 20k, según
`evidencia/05-rejilla-seleccion.md`); con 30 clics el p95 por cuadro pasa de unos 3,5 ms a 7–9,5 ms (`evidencia/r1-adv-2.txt`), y el banco no midió tramos con muchos vértices. Criterio: spec Calidad REN («se arma una vez por
cámara… cada clic mira solo su celda») y D153. Cambio mínimo: invalidar la rejilla solo si cambian cámara,
revisión o capas; descartar antes de `drawn_axis` lo que no toca la vista; fase del banco con 20 vértices por tramo.

**B4 · UX · `ux/estado-faltante` · El grupo «Capas» se sale de la cinta.** El rótulo «Capas» queda en y 195–208,
fuera de `cinta-panel` (96–190), y Halo toca el borde (`r1-adv-4.txt`; `ribbon.rs:575`). Criterio: CA-17 («Halo en
la cinta como los demás») y REVIEW (zona `redes-app/src/`). Cambio mínimo: que el grupo quepa (ancho o reparto) y
rehacer la captura.

**B5 · DAT · `dat/proyecto-danado` · `hornear-cadena.ps1` deja `demo/` incompleto y sale con 0.** Sin una pieza en
la caché, el guion la hornea en `out/`, dice «demo/ no cambia» y deja `demo/` sin esa pieza aunque
`demo/biblioteca.json` la cita; `proyecto info` no avisa (`r1-adv-7.txt`). Criterio: spec D-3 (la cadena
versionada queda al día) y REVIEW «Proyecto dañado» sobre `demo/`. Cambio mínimo: el guion falla si una pieza
citada no está en lo que copia, y una prueba lo cubre.

## Observaciones (máximo de REVIEW.md: 5) y su destino

1. Aviso de preferencias ilegibles: la causa sale en inglés (serde), se corta antes de la ruta y copia el valor
   ajeno (U+202E invierte el texto; `core/preferences.rs:84`) (`r1-adv-5.txt`). Destino: arreglo de la ronda 2.
2. Arquitectura del arreglo: `seleccion.rs` copia del pintor `NEAR_CUT_M`, `local`, `pipe_px` y `nodo_en_pantalla`
   (`view.rs`, `screen.rs`); dos dueños de la preferencia en la app (`selection_glow.rs` y `preferences.rs`, con
   `cfg!(test)` en producción); `PREFERENCES_ENV` en el núcleo. Destino: arreglo de la ronda 2.
3. `api` reexporta nombres sin uso (`SUPPORT_TOLERANCE`, `PREFERENCES_MAX_BYTES`, `PREFERENCES_SCHEMA`,
   `PlacedBy`; `api.rs:68`, `:256`, `:323`) — segunda vez de `arq/contrato-roto`. Destino: arreglo de la ronda 2 y
   guardia de reexportaciones sin uso en la próxima retro.
4. CA-12 y CA-14 en la app no los nombra ninguna prueba que corra en `check` (el banco lleva `#[ignore]`);
   `-0.0` como umbral pasa y sale `"umbral": -0.0`. Destino: arreglo de la ronda 2.
5. La selección mide con las anclas por omisión, no con las de la pieza horneada (`seleccion.rs`, `candidates`);
   `proyecto diff` llama «diseño» al `modelo` (CA-15 se acepta con esa lectura). Destino: VR-12 y un ticket nuevo
   de VR (anclas horneadas en la selección).

Descartado: la tecla `H` y el «encendido/apagado» en Capas (aceptados en las respuestas del 07); la guardia
`codigos-en-su-tabla` (es de la retro del 16/12, ratificada).

## Ronda 2

Implementador nuevo con B1–B5 y las observaciones 1–4; luego `check -Completo`, `mutar -Solo` del arreglo, capturas
y demo rehechas si el arreglo toca la UI, y una ronda de cierre con un revisor nuevo sobre este verify.md y el diff
del arreglo.

## Ronda 2 (cierre) · 16/12 · Veredicto: APROBADO

Arreglo de un implementador nuevo en `7e7f3620` y `9c7ac1e8`; revisor nuevo de contexto limpio sobre este verify.md y
`git diff 740c7192..HEAD`, que repitió con los binarios release B1, B2, B4 y la observación 4
(`evidencia/r2-cierre-1.txt` … `r2-cierre-6.txt`). Compuerta del arreglo: pruebas en rojo antes
(`evidencia/r2-rojo-*.txt`), `check -Completo` verde (`evidencia/r2-check-completo.txt`), 57 mutaciones detectadas
con `-Solo` y 1221 patrones que aplican (`evidencia/r2-mutar.txt`), rejilla medida (`evidencia/r2-rejilla-seleccion.md`).
Demo y video de TB-111 regrabados; capturas de CA-09, CA-17 y CA-19 rehechas con su `.commit`.

| # | Cerrado | Prueba |
|---|---|---|
| B1 | sí: no se escribe sobre un archivo no leído como `redes.preferencias/1`; `--preferencias` exige su archivo y no se abre como proyecto | `b1_*` en núcleo y app; con el binario los tres archivos quedan con los mismos bytes |
| B2 | sí: el símbolo lejano cede al tramo bajo el clic | `ca09_in_iso_…` a `WINDOW_SIZE`, `b2_a_far_node_s_symbol_yields_…` |
| B3 | sí: rejilla por cámara y proyecto, descarte antes del eje | `b3_a_click_keeps_the_selection_grid_…`, `ca12_with_20_vertices_…` |
| B4 | sí | `b4_every_button_and_caption_of_every_group_lies_inside_the_panel` |
| B5 | sí (leído) | `b5_hornear_cadena_fails_…`, `b5_…_puts_back_…` |
| Obs. 1–4 | sí | `obs1_*`, `recover_keeps_the_halo_and_its_file`, `obs4_a_negative_zero_threshold_is_refused` |

Sin bloqueantes nuevos. Tests de otras features sin cambios; solo pruebas de esta feature (CA-09, CA-18, CA-19).
Observaciones de la ronda 2, con destino:
1. El rombo lejano de un nodo intermedio (TF-001, entre CL-404 y CL-403) cede casi entero a sus tramos: se elige
   en 4 de 17 clics dentro del rombo; un nodo de extremo (PZ-403) en 12 de 17 (`evidencia/r2-cierre-4.txt`;
   `seleccion.rs:300`). Destino: ticket nuevo de VR con las anclas horneadas en la selección.
2. La clave de la rejilla usa la dirección del `Arc` sin retenerlo (`main.rs:293`): caso teórico de rejilla vieja
   tras deshacer y un comando nuevo. Destino: el mismo ticket de VR (guardar el `Arc` y comparar con `ptr_eq`).
3. A 1280 × 800 la barra de estado aún recorta la causa y el final de la ruta del aviso de preferencias; el texto
   está entero en `--tree`. Destino: VR-17.
