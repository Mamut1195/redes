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
