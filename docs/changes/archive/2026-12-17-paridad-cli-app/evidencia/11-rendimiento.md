# Ticket 11: rendimiento con 20 000 tramos (CA-29)

Release, Windows 11 de 16 hilos, 17/12/2026, árbol de trabajo de `cambio/paridad-cli-app` sobre
7970f3af con los cambios del ticket 11. Red en peine del banco (docs/21 §4.3, 20 000 tramos
pedidos: 101 filas de 200 pozos, 20 099 tramos) y un journal de 20 000 observaciones repartidas
entre los pozos, una de cada 100 de PZ-50-100 (200 entradas). Se midió antes de optimizar; nada
pidió optimización, así que «antes» y «después» son la misma medida.

## Presupuesto de CA-29

Cada orden ≤ 1 000 ms de punta a punta y ≤ 100 ms de trabajo después de abrir.

## Después de abrir (núcleo)

`cargo test --release -p redes-core --test banco banco_ficha_e_historial_20k -- --nocapture`
(el `.redes` se guarda y se abre del disco, como lo abre la CLI; mediana de 9 por corrida).

| Corrida | Ficha de PZ-50-100 | Ficha de CL-50-100 | Historial de `pz-50-100` |
|---|---:|---:|---:|
| 1 | 0,19 ms | 0,47 ms | 0,06 ms |
| 2 | 0,31 ms | 0,56 ms | 0,06 ms |
| 3 | 0,31 ms | 0,46 ms | 0,06 ms |

## De punta a punta (binario `redes`)

`cargo test --release -p redes-cli --test banco_lectura -- --ignored --nocapture` (el binario
importa el plan con `importar plan`, la prueba alarga el journal; mediana de 7 por corrida).
`proyecto historial --limite 1` lista una entrada: es lo que cuesta arrancar y abrir.

| Corrida | Abrir (`historial --limite 1`) | `objeto ver` nodo | `objeto ver` tramo | `historial --codigo pz-50-100` |
|---|---:|---:|---:|---:|
| 1 | 113,7 ms | 114,1 ms | 114,6 ms | 110,9 ms |
| 2 | 112,0 ms | 112,2 ms | 114,7 ms | 112,2 ms |
| 3 | 110,1 ms | 112,6 ms | 113,5 ms | 110,3 ms |

Abrir sigue en lo que docs/21 §4.3 da para el banco (115 ms); cada orden nueva queda dentro del
ruido del abrir. Las tres órdenes caben en el presupuesto con un margen de ×8 de punta a punta y de
más de ×150 después de abrir.

## Densidad en un punto con un terreno grande (encargo del ticket 02)

`cargo test --release -p redes-core --test banco banco_densidad_en_un_punto -- --ignored --nocapture`
(la red del banco sobre el terreno sintético de `bench_survey` con 5 M de puntos pedidos; mediana
de 9).

| Medida | Cifra |
|---|---:|
| Terreno | 4 995 911 puntos, 9 991 006 triángulos (TIN en 7 535 ms, fuera de la orden) |
| `survey_density_at` en PZ-50-100 (1 663 pts/ha, lado 50 m) | 26,19 ms |
| Ficha de PZ-50-100 con la densidad | 26,78 ms |

La densidad recorre los puntos una vez: con 5 M de puntos ocupa la cuarta parte de los 100 ms.
Abrir un `.redes` con ese terreno no se midió aquí (es el abrir de siempre, no de este cambio).

Salidas completas: `out/paridad-cli-app/ren-11-corrida1.log` y
`out/paridad-cli-app/ren-11-densidad-y-corridas2-3.log` (no versionadas).
