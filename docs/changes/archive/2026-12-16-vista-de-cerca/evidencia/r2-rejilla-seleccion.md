# Rejilla de selección: antes y después del arreglo de la ronda 2 (B3)

Portátil de desarrollo (Windows 11, RTX 3060 Laptop), una compilación a la vez. «Antes» es el código
de `740c7192` (la rejilla se tira en cada `rebuild`, es decir, en cada clic, y se mide el eje dibujado
de todos los tramos); «después», el arreglo (la rejilla guarda la cámara y el proyecto para los que se
armó y descarta con la caja de cada tramo, antes de `drawn_axis`, lo que no puede alcanzar la vista).

## 1. Armar la rejilla con 20 000 tramos (banco del núcleo)

Orden: `cargo test --release -p redes-core --test escena -- --ignored --nocapture banco_rejilla`
(viewport 900 × 600, exageración 2; mínimo de 15 armados por fila; tres corridas). La fase nueva de 20
vértices por tramo (B3) es la misma red con cada tramo en zigzag de medio metro (`with_vertices`): 20
segmentos por tramo, cada uno un candidato. El «antes» se midió con la fase nueva ya en el banco y el
código de producción de `740c7192`.

| Cámara | Antes, ms (3 corridas) | Después, ms (3 corridas) | Candidatos antes → después | Peor celda |
|---|---|---|---:|---:|
| 20k encuadrada | 13,05 / 12,98 / 13,37 | 13,46 / 13,50 / 13,56 | 40 299 → 40 299 | 3 063 |
| 20k de cerca (60 m) | 6,35 / 6,13 / 6,36 | 0,83 / 0,77 / 0,74 | 18 → 12 | 3 |
| 20k encuadrada, 20 vértices | 35,76 / 35,94 / 35,83 | 39,40 / 39,17 / 39,15 | 402 081 → 402 081 | 28 009 |
| 20k de cerca, 20 vértices | 8,23 / 8,63 / 8,61 | 2,75 / 2,75 / 2,57 | 131 → 66 | 6 |

Lectura: de cerca el descarte por caja quita casi todo el trabajo (de 6,1–6,4 a 0,74–0,83 ms; con 20
vértices, de 8,2–8,6 a 2,6–2,8 ms): los tramos que no alcanzan la vista ya no se miden. Encuadrada todo
se ve y la caja es trabajo de más: +3 % con dos vértices y +9 % con veinte. Los candidatos que
desaparecen de cerca son segmentos fuera de la vista que ninguna celda guardaba; la prueba
`ca12_with_20_vertices_…` (en `check`) compara cada clic de la malla con el recorrido lineal sin
descarte, encuadrada, de cerca y de cerca en medio de la red mirando abajo.

El armado encuadrado con 20 vértices (unos 39 ms) se paga **una vez por cámara**, no en cada clic: es
el número que importa para B3.

## 2. Coste del clic en la app (lo que vio el adversario, r1-adv-2)

Orden: `redes-app --script <g> --tree tt.json --scene iso cadena-completa.redes`, release, copia de
`demo/cadena-completa.redes`. `g1.json`: un clic en t = 1,0 s; `g30.json`: 30 clics entre 1,0 y 1,87
s repartidos por la vista; los dos acaban en t = 2,2 s (193 cuadros). Línea `rune:` del binario.

| Guion | Antes: media / p95 por cuadro (ms) | Después: media / p95 por cuadro (ms) |
|---|---|---|
| 1 clic | 2,27 / 3,76 · 2,61 / 4,22 · 2,06 / 3,57 | 1,83 / 3,29 · 1,48 / 2,70 · 1,38 / 2,54 |
| 30 clics | 4,19 / 10,29 · 3,42 / 8,89 · 3,91 / 10,03 | 2,36 / 6,20 · 2,13 / 5,97 · 2,22 / 6,02 |

Lectura: con 30 clics el p95 baja de 8,9–10,3 ms a 6,0–6,2 ms y la media de 3,4–4,2 a 2,1–2,4 ms. Lo
que queda sobre un clic es lo que el clic cambia (tarjeta, etiquetas, árbol), no la rejilla. La pasada
de un clic también sale más baja; parte es la dispersión entre sesiones (las mismas tres corridas de
antes iban de 2,06 a 2,61 ms de media), así que solo se lee la diferencia con 30 clics.

## 3. La rejilla dura mientras la cámara no cambie

Prueba de la app `b3_a_click_keeps_the_selection_grid_and_a_moved_camera_builds_it_again` (en
`check`): tras el clic de CA-06 la rejilla sigue ahí; cambiada por una vacía, el segundo clic no elige
nada (usó la guardada); movida la cámara, el clic la arma otra vez y vuelve a elegir TB-112.
Mutaciones `rejilla-en-cada-clic` y `rejilla-sobrevive-a-la-camara` detectadas (`r2-mutar.txt`).
