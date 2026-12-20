# Ticket 03 · adversario corto sobre `448ecb97` (18/12)

Cifras del informe del adversario: sonda en release (crate aparte en el scratchpad, borrado al
terminar) que usa `redes-core` por ruta. Red sintética de uniones DN 110 en cuadrícula, tramos de 6 m.
No las volvió a medir el orquestador.

## Costo del recorte en accesorios (H3)

| Accesorios / tramos | Ejes (`drawn_axis` de todos) | `Scene::build` | `RejillaSeleccion::nueva` |
|---|---|---|---|
| 1 000 / 990 | 3,3 ms | 23,9 ms | 3,8 ms |
| 2 000 / 1 980 | 17,8 ms | 89,0 ms | 16,5 ms |
| 4 000 / 3 960 | 77,5 ms | 353,3 ms | 83,9 ms |
| 8 000 / 7 920, antes (`cfe50a6e`) | 1,4 ms | 392,7 ms | 4,3 ms |
| 8 000 / 7 920, después | 287,8 ms | 1 276,2 ms | 294,1 ms |

Tope de armar la escena: 1 000 ms (CA-04).

## Huecos entre tubo y cuerpo (H1, H2)

Distancia del extremo del eje dibujado a los triángulos de `view::pieza_con_detalle(…, 2)`; radio
exterior del tubo DN 110: 0,055 m.

- H1, codo con `angulo` 45° y tubos a 90°: extremo de C45-b a 0,0987 m del cuerpo (recorte 0,242 m).
- Tee con ramal a 60°: 0,049 m. Cruz con patas a 80°: 0,0037 m.
- H2, tubo (500,0,100) → (500,0,101) → (505,0,101) en un codo: empieza en z = +0,45, a 0,3776 m del cuerpo.
- Sin hueco: tee a 90°, run desviado 20°, unión desviada 10° (0 a 0,01 m), reducción 160→110, unión DN 63 con tubos DN 400.

# Adversario corto de la segunda pasada, sobre `ee2908be` (18/12)

Misma sonda (crate aparte, borrado al terminar). Codo DN 110, `angulo` 90°, tubo L1 con camino
(0,0,100) → (0,dxy,101) → (0,5,101); radio exterior del tubo 0,063 m.

| dxy (m) | Recorte (m) | Inicio del tubo | Hueco hasta el cuerpo (niveles 1 y 2) |
|---|---|---|---|
| 0 y 1e-7 | 0 | en el centro | 0 |
| 1e-5, 1e-4, 1e-3 y 1e-2 | 0,242 | z = +0,450 m | 0,3776 m |

Tubo en pendiente que va por una pata (unión), hueco medido como `every_pipe_touches_its_fitting`:

| DN | Pendiente | Hueco (m) | Radio del tubo (m) |
|---|---|---|---|
| 110 | 30 % | 0,0002 | 0,063 |
| 110 | 50 % | 0,0486 | 0,063 |
| 110 | 100 % | 0,1696 | 0,063 |
| 20 | 30 % | 0,0147 | 0,018 |
| 20 | 60 % | 0,0507 | 0,018 |

Escala en release con 8 000 accesorios: escena 126,6 ms, rejilla 15,2 ms, crecimiento ×4,5 de 2 000 a
8 000. Tolerancia de 4° en DN 20, 63, 110 y 400 (3,9° a 15°): hueco 0.
