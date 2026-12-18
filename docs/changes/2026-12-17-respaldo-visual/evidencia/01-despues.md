# Ticket 01 · medida «después» de la primera versión (sin commit): pasa dos topes

Fecha: 17/12/2026. Código: árbol de trabajo de `cambio/respaldo-visual` sobre `3f36a817`, con la
primera versión del nivel cercano (cada celda guarda sus tres mallas: cercana con los tubos a nivel
2, la de seis caras y la de tres; lo que no es tubo va igual en las tres). Mismas órdenes que
`01-antes.md`, binarios release de la rama.

## Banco de 20 000 tramos
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida | `main` | rama | Tope |
|---|---|---|---|
| Armar la escena GPU (`malla3d`, una corrida) | 196,9 ms | 720,9 ms | < 1 000 ms: cumple |
| Escena GPU | 42,7 MB | 146,9 MB | presupuesto 512 MB, sin aviso: cumple |
| Bytes por objeto | 2 216,2 | **7 625,0** | < 4 000: **no cumple** (el banco falla) |
| Escena GPU de 5k tramos | 11,0 MB | 37,8 MB | — |

## Primer cuadro de `--snap --scene iso` con 20 000 tramos

| Corrida | first frame (ms) | proceso (ms) |
|---|---|---|
| 1 | 3 045,40 | 5 573 |
| 2 | 3 024,08 | 5 092 |
| 3 | 2 995,22 | 5 080 |
| 4 | 3 042,92 | 5 119 |
| 5 | 3 046,73 | 5 188 |
| **Mediana** | **3 042,92** | 5 119 |

Frente a la mediana de `main` (2 404,97 ms): **+26,5 %**, sobre el tope de +20 %. GPU: NVIDIA
GeForce RTX 3060 Laptop (Dx12). Sin verificar: de dónde sale la subida (armar y subir la
malla cercana o dibujar).

Conforme a la respuesta 5 (a) de la puerta 2, el ticket se detiene y pregunta; ningún umbral del
banco se tocó.

# Segunda versión: malla cercana solo con tubos — siguen sin cumplir los mismos dos topes

Fecha: 17/12/2026. Código: árbol de trabajo de `cambio/respaldo-visual` sobre `58a8aed9`. Cada celda
guarda cuatro mallas: lo que no es tubo una sola vez (`rest`, se dibuja en todos los niveles junto a
los tubos) y los tubos en sus tres niveles (cercano de 12 caras con juntas, seis caras, tres caras).
Mismas órdenes que `01-antes.md`, binarios release de la rama recompilados.

## De dónde sale el peso (red del banco, 20 099 tramos de 30 m, 20 200 objetos)
Medido leyendo los rangos de malla de la escena (prueba temporal, no versionada; bytes = vértices ×
36 + índices × 4):

| Parte de la escena | Bytes | Vértices | Triángulos | B por tramo |
|---|---|---|---|---|
| Lo que no es tubo (calles, manzanas, terreno) | 0 | 0 | 0 | 0 |
| Tubos cercanos (12 caras + juntas) | 109 129 056 | 2 602 584 | 1 286 336 | 5 429,6 |
| Tubos de seis caras | 20 671 128 | 493 802 | 241 188 | 1 028,5 |
| Tubos de tres caras | 10 435 680 | 249 682 | 120 594 | 519,2 |
| Prototipos de piezas (16) | 53 448 | 1 248 | 710 | — |
| Instancias | 13 736 040 | — | — | — |
| **Total** | **154 025 352** (146,9 MB) | | | 7 625,0 B por objeto |

- La red del banco no trae calles, manzanas ni terreno: lo que no es tubo pesa 0 B, así que dejar de
  repetirlo no baja nada aquí. Todo el exceso (109,1 de 154,0 millones de bytes) son los tubos
  cercanos.
- Por tramo, el tubo cercano son 64 triángulos y 129,5 vértices: la pared de 12 caras (24
  triángulos, 48 vértices porque cada cara lleva su normal: 2 016 B, el 37 %) y 4 juntas, una
  cada 6 m en un tramo de 30 m recortado en los pozos (cajas sin fondo de 10 triángulos y 20
  vértices, 840 B cada una: 3 360 B, el 63 %). Corregido el 17/12: antes decía «unas 3,3 juntas de
  12 triángulos»; 24 + 4 × 10 = 64 triángulos, y lo confirma `parts::tuberia_de_material`. Esas
  cuentas dan 128 vértices y 5 376 B; la media medida (129,5 vértices, 5 429,6 B) queda un 1 % por
  encima y no se buscó de dónde sale la diferencia.
- El tope deja 4 000 − 2 216 = 1 784 B por objeto para el nivel nuevo. Solo la pared de 12 caras
  (2 016 B por tramo) ya lo pasa, sin ninguna junta.

## Banco de 20 000 tramos
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida | `main` | primera versión | segunda versión | Tope |
|---|---|---|---|---|
| Armar la escena GPU (`malla3d`, una corrida) | 196,9 ms | 720,9 ms | 727,3 ms | < 1 000 ms: cumple |
| Escena GPU | 42,7 MB | 146,9 MB | 146,9 MB | presupuesto 512 MB, sin aviso: cumple |
| Bytes por objeto | 2 216,2 | 7 625,0 | **7 625,0** | < 4 000: **no cumple** (el banco falla) |
| Escena GPU de 5k tramos | 11,0 MB | 37,8 MB | 37,8 MB | — |
| Primer cuadro `--snap --scene iso` (mediana de 5) | 2 404,97 ms | 3 042,92 ms (+26,5 %) | **3 117,30 ms (+29,6 %)** | ≤ +20 % (2 885,96 ms): **no cumple** |

## Primer cuadro de `--snap --scene iso` con 20 000 tramos

| Corrida | first frame (ms) | gpu init (ms) | proceso (ms) |
|---|---|---|---|
| 1 | 3 207,25 | 269,6 | 5 458 |
| 2 | 3 091,90 | 262,0 | 5 281 |
| 3 | 3 116,63 | 272,8 | 5 340 |
| 4 | 3 136,85 | 275,8 | 5 344 |
| 5 | 3 117,30 | 326,2 | 5 371 |
| **Mediana** | **3 117,30** | 272,8 | 5 344 |

22 730 instancias, como en `main`. La mediana de `main` no se volvió a medir en esta sesión: la
diferencia entre la primera y la segunda versión (+2,4 %) cabe en el ruido de la máquina; el código
que arma y sube los tubos cercanos es el mismo en las dos.

## Qué falta y qué lo bajaría
Sobran 3 625 B por objeto (73,2 millones de bytes de 109,1 del nivel cercano) y unos 231 ms del
primer cuadro. La subida del primer cuadro (~640–710 ms) coincide con lo que sube armar la escena
(+530 ms) más subir 104 MB más a la GPU; no se separó cuánto es cada cosa. Opciones, ninguna
implementada (decisión de Jonnathan):
1. Armar la malla cercana solo en las celdas cerca de la cámara (al acercarse): en `--scene iso`
   ninguna celda pide el nivel cercano, así que la escena y el primer cuadro quedarían como en
   `main`, y de cerca solo pesan las pocas celdas a la vista. Es la que más baja; cambia cuándo se
   arma y se sube geometría (ya no todo al cargar).
2. Abaratar el tubo cercano sin dejar de armarlo entero: la junta como una pieza instanciada (40 B
   por junta en vez de 1 008) y la pared con vértices compartidos (normales lisas del ticket 02:
   24 vértices, ~1 152 B por tramo). Estimado, sin medir: ~1 285 B por tramo, unos 3 500 B por
   objeto; cumpliría el tope de bytes con poco margen y no se sabe si el del primer cuadro.

## Distancia a la que cambia de nivel la celda de TB-110 y TB-111
Una sola celda (la 15) tiene los dos tubos junto a VL-110; radio exterior del tubo más grueso de la
cadena, 0,195 m. Cámara de `--scene validar --objeto VL-110` (lienzo 742 × 714), detalle de
referencia, umbrales vigentes de F21-12:

| Cambio | Plan sin memoria | Alejándose (histéresis) | Acercándose (histéresis) |
|---|---|---|---|
| cercano ↔ seis caras | 27,1 m | 30,1 m | 24,9 m |
| seis caras ↔ tres caras | 71,1 m | 85,1 m | 61,6 m |

A 2,5 m dibuja el nivel cercano, a 40 m el de seis caras y a 200 m ya el de tres: el «a 200 m seis
caras» de CA-01 no se da con los umbrales vigentes (la prueba usa 40 m).

# Tercera versión: malla cercana bajo demanda

Fecha: 17/12/2026. Código: árbol de trabajo de `cambio/respaldo-visual` sobre `90cf1cae` (decisión de
Jonnathan: la malla cercana se arma solo en las celdas cerca de la cámara). Al armar la escena cada
celda guarda lo que no es tubo, los tubos de seis caras y los de tres, como en `main`; del nivel
cercano solo guarda cuántos triángulos tendría y qué tramos rectos lo forman (en CPU, fuera de los
bytes de GPU). La malla de 12 caras con juntas de una celda se arma cuando un plan de dibujo la pide,
se sube en búferes propios de la celda y se suelta cuando un plan deja de dibujarla.

## Banco de 20 000 tramos
```
cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1
```

| Medida | `main` | 1.ª versión | 2.ª versión | 3.ª versión | Tope |
|---|---|---|---|---|---|
| Armar la escena GPU (`malla3d`, una corrida) | 196,9 ms | 720,9 ms | 727,3 ms | **351,2 ms** | < 1 000 ms: cumple |
| Escena GPU | 42,7 MB | 146,9 MB | 146,9 MB | **42,7 MB** | presupuesto 512 MB, sin aviso: cumple |
| Bytes por objeto | 2 216,2 | 7 625,0 | 7 625,0 | **2 216,2** | < 4 000: cumple |
| Escena GPU de 5k tramos | 11,0 MB | 37,8 MB | 37,8 MB | 11,0 MB | — |
| Primer cuadro `--snap --scene iso`, mediana de 5 | 2 404,97 ms (medida de `01-antes.md`); 2 754,76 ms (vuelto a medir en esta sesión) | 3 042,92 ms | 3 117,30 ms | **2 831,21 ms** | ≤ +20 %: cumple (ver abajo) |

El banco pasa (`2 passed; 0 failed; 5 ignored`). Lo que sube armar la escena frente a `main`
(+154 ms) es contar los triángulos del nivel cercano de cada celda: se genera la malla de 12 caras
de cada tramo recto una vez, sin guardarla, para que el presupuesto de triángulos y el reparto por
celda sepan cuánto pesa el nivel antes de armarlo.

## Primer cuadro de `--snap --scene iso` con 20 000 tramos
Mismas órdenes que `01-antes.md`. La máquina estaba más lenta que cuando se midió `01-antes.md`
(la cadena sin hornear, con 120 objetos, da hoy un primer cuadro de ~2 460 ms en `main`), así que
`main` se volvió a medir en la misma sesión, alternando una corrida de cada binario. El binario de
`main` es el que la sesión anterior copió aparte antes de compilar la rama (fechado entre el commit
de la spec y la primera versión); no se recompiló `main` para comprobarlo.

| Corrida | `main` (ms) | 3.ª versión (ms) |
|---|---|---|
| 1 | 2 792,59 | 2 777,67 |
| 2 | 2 672,89 | 2 884,54 |
| 3 | 2 754,76 | 2 820,55 |
| 4 | 2 777,32 | 2 873,23 |
| 5 | 2 722,11 | 2 831,21 |
| **Mediana** | **2 754,76** | **2 831,21** (+2,8 %) |

Otras dos series de cinco de la 3.ª versión en la misma sesión, sin `main` al lado: mediana
3 026,25 ms (la primera, con la máquina recién salida de compilar: 3 117,35 · 3 026,25 · 3 025,87 ·
2 992,74 · 3 048,82) y 2 852,20 ms (2 863,51 · 2 840,00 · 2 852,20 · 2 830,59 · 2 885,05).
Contra el tope absoluto que sale de la mediana de `01-antes.md` (2 404,97 × 1,2 = 2 885,96 ms) la
primera serie lo pasa y las otras dos no; contra `main` medido al lado la subida es +2,8 %. El
ruido de la máquina entre series (~200 ms) es mayor que la diferencia entre `main` y la rama.
Compilar con o sin `CARGO_INCREMENTAL` no cambia la medida (medianas 2 873,01 y 2 852,20 ms).
22 730 instancias, como en `main`: en `iso` ninguna celda pide el nivel cercano.

## Costo de armar y subir la malla cercana al acercarse
Plan de dibujo en release (prueba temporal, no versionada; lienzo 742 × 714, detalle de referencia):

| Escena y cámara | Plan que arma (ms) | Planes siguientes (ms) | Celdas cercanas | Triángulos cercanos | Bytes subidos |
|---|---|---|---|---|---|
| Cadena, VL-110 a 2,5 m | 0,17 – 0,26 | 0,004 – 0,009 | 1 | 396 | 34 128 |
| Cadena, VL-110 a 40 m | 0,28 | 0,005 | 1 | 528 | 46 584 |
| Banco 20k, CL-50-100 a 2,5 m | 4,4 – 5,2 | 0,24 – 0,30 | 2 | 10 400 | 916 296 |
| Banco 20k, CL-50-100 a 15 m | 4,8 | 0,25 – 0,27 | 2 | 10 400 | 916 296 |
| Banco 20k, CL-50-100 a 40 m | 10,2 | 0,38 – 0,40 | 3 | 15 750 | 1 381 392 |

El plan lejano del banco (ninguna celda cercana) tarda 1,9 – 2,9 ms. En toda la red del banco el
nivel cercano serían 1 286 566 triángulos; de cerca se arman 10 400 – 15 750.

Primer cuadro de la captura de cerca (`--snap --scene validar --objeto <código> --sin-terreno
--distancia 2.5`, GPU, cinco corridas alternadas, mediana): cadena en VL-110, `main` 2 461,84 ms y
rama 2 479,29 ms (+0,7 %); banco 20k en CL-50-100, `main` 2 738,79 ms y rama 2 805,65 ms (+2,4 %).
Las cinco capturas de la rama son idénticas byte a byte (la captura espera a que no quede ninguna
celda cercana por armar) y distintas de la de `main` (624 triángulos de malla frente a 336).

## Límites
- Por plan: `NEAR_BUILD_TRIANGLES_PER_PLAN` = 20 000 triángulos armados (la primera celda se arma
  siempre). Las celdas que esperan se dibujan con seis caras y llegan en los cuadros siguientes; la
  ventana replanifica una vez por cuadro mientras quede alguna.
- De memoria: `NEAR_RESIDENT_TRIANGLES` = 600 000 triángulos cercanos guardados a la vez (~50 MB a
  ~84 B por triángulo); pasado el tope, las celdas de menor prioridad (tamaño en pantalla por peso
  del pivote) se quedan en seis caras. Además siguen valiendo el presupuesto de triángulos del
  detalle y la histéresis de F21-12.
- Sin verificar: el tiempo de un cuadro en la ventana interactiva al orbitar (solo se midió el plan
  en el núcleo y el primer cuadro de `--snap`).

## Adversario corto (17/12)
Medido por el adversario, no por el implementador, sobre `688d7b94`, con `main` recompilado desde
`3f36a817`. La máquina medía más lento que en `01-antes.md`: del primer cuadro solo vale la
comparación lado a lado, no la cifra absoluta.

Banco en release (`cargo test --release -p redes-core --test banco -- --nocapture --test-threads=1`):

| Medida | Valor | Tope |
|---|---|---|
| Armar la escena de 20k tramos | 417,9 ms | < 1 000 ms |
| Bytes de GPU por objeto | 2 216,2 B | < 4 000 B |
| Memoria de GPU | 42,7 MB | sin aviso de presupuesto |

Primer cuadro de `--snap --scene iso` con la red de 20k, dos series de 7 corridas alternadas:

| Serie | `main` (ms) | Rama (ms) | Diferencia | Tope |
|---|---|---|---|---|
| A | 3 721,62 | 3 883,88 | +4,4 % | +20 % |
| B | 4 404,87 | 4 542,28 | +3,1 % | +20 % |

- Juntas: 4 por tramo de 30 m, de 10 triángulos cada una (64 triángulos por tramo con la pared).
- Después de estas medidas el ticket cambió dos cosas del plan de dibujo, sin volver a medir el
  primer cuadro: la memoria distingue una escena de otra por una identidad propia de cada escena
  (antes, por la dirección de sus vértices) y la celda de mayor prioridad se arma de cerca aunque
  ella sola pase `NEAR_RESIDENT_TRIANGLES`.
  El banco en release sí se volvió a correr con esos dos cambios (medido por el implementador):
  422,2 ms de armar, 2 216,2 B por objeto, 42,7 MB, sin aviso.
