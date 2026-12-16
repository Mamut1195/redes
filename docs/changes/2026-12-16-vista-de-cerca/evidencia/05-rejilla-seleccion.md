# Ticket 05 · Rejilla de selección con 20 000 tramos: tiempo de armarla antes y después

Máquina de Jonnathan (Windows 11), release, una compilación a la vez. Banco nuevo
`banco_rejilla_seleccion` (ignorado) en `crates/redes-core/tests/escena.rs`: red sintética de
20 000 tramos (`comun::proyecto`), viewport 900 × 600, exageración 2; cada línea es el mínimo de 15
armados de `RejillaSeleccion::nueva`, más cuántos candidatos guarda y la peor celda que mira un clic
de la malla de prueba (paso 53 × 41 pt).

Orden: `cargo test --release -p redes-core --test escena -- --ignored --nocapture banco_rejilla`

## Antes (código de selección del commit 3c71183f: la cuerda entre extremos, ambos delante)
El banco se añadió antes de tocar `seleccion.rs`; cuatro corridas seguidas.

| Cámara | Corridas (ms) | Candidatos | Peor celda |
|---|---|---:|---:|
| Encuadrada | 5,07 / 5,11 / 5,35 / 5,00 | 40 299 | 3 099 |
| De cerca (60 m del primer nodo) | 0,20 / 0,30 / 0,19 / 0,18 | 12 | 3 |

## Después (segmentos del recorrido dibujado, recortados al plano cercano y con la exageración)
Cuatro corridas seguidas con el mismo banco.

| Cámara | Corridas (ms) | Candidatos | Peor celda |
|---|---|---:|---:|
| Encuadrada | 11,92 / 11,57 / 12,59 / 11,99 | 40 299 | 3 062 |
| De cerca (60 m del primer nodo) | 6,31 / 4,95 / 6,56 / 4,97 | 18 | 3 |

Lectura: armar la rejilla con 20 000 tramos pasa de unos 5 ms a unos 12 ms encuadrada, y de
0,2 ms a unos 5–6,5 ms de cerca. El aumento es el eje dibujado de cada tramo
(`pipe_layout::drawn_axis`: la cota llevada al eje según su referencia y el recorte en la pared de
cada nodo), que ahora se calcula para todo tramo vivo aunque caiga fuera de la vista; antes bastaban
sus dos extremos. Los tramos de la red sintética tienen dos vértices, así que el número de
candidatos no sube. Se arma una vez por cámara al primer clic (`State::pick`); cada clic sigue
mirando solo su celda: encuadrada la peor celda mira 3 062 de 40 299 candidatos (< 10 %), de cerca 3
(< 50), como exige CA-12 (`la_rejilla_elige_como_el_recorrido_lineal_mirando_poco`). Estas cifras
van al ticket 09 para docs/21.
