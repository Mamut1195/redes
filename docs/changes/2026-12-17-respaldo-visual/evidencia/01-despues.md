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
  triángulos, 48 vértices porque cada cara lleva su normal: 2 016 B, el 37 %) y unas 3,3 juntas
  (cajas de 12 triángulos y 24 vértices, 1 008 B cada una: ~3 414 B, el 63 %).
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
