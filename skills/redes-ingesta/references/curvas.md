# Curvas de nivel → `redes.topografia/1` (F21-08)

Cuando el único terreno que hay son **curvas de nivel** (un DXF de Civil 3D o de AutoCAD con
maestras e intermedias, un plano restituido), tú las conviertes en puntos y líneas de quiebre del
contrato `redes.topografia/1` (`topografia.md` §1) y la CLI las triangula. No hay adaptador de
curvas en la app ni en un script del producto (D5, D18): lees el DXF, aplicas estas reglas,
**preguntas lo dudoso** y escribes el archivo.

Una curva de nivel **no es un punto medido**: es una línea que alguien trazó a una cota exacta
sobre un modelo (otro TIN, una restitución). Lo que se pierde entre curvas no se recupera; lo que
falta no se inventa.

## 1. Reconocer las curvas en el DXF

| Qué | Cómo se ve | Cota |
|---|---|---|
| **LWPOLYLINE con elevación** (lo que exporta Civil 3D por omisión) | `0 LWPOLYLINE`, capa `C-TOPO-MAJR`/`C-TOPO-MINR`, `CURVAS`, `CN_MAESTRA`, `CN_INTERMEDIA`, `TOPO-CURVAS`… | el código **38** (elevación de la entidad); los vértices (10/20) no traen Z |
| **POLYLINE 3D** (`70` con el bit 8) | `0 POLYLINE` … `0 VERTEX` (10/20/**30**) … `0 SEQEND` | la Z de los vértices, **la misma en todos** |
| **POLYLINE 2D con elevación** | `0 POLYLINE` sin el bit 8 | el **30** de la cabecera (la «elevación» de la polilínea) |
| **Rótulo de cota** | TEXT/MTEXT en `C-TOPO-MAJR-LABL`, `COTAS_CN`… sobre una maestra | el texto (`2505`, `2505.00`); sirve para **comprobar**, no para dar la cota |
| **Cota puntual** | POINT con Z, bloque de cota, TEXT junto a una cruz | la Z o el atributo (`topografia.md` §3.2) |

- **Maestras** (índice) e **intermedias**: las distingue la capa y el intervalo (maestra cada 5 o 10
  intermedias). Las dos entran igual, como quiebres; la descripción dice cuál es.
- Una polilínea con **vértices de distinta Z** no es una curva de nivel (es un quiebre 3D: borde,
  talud): trátala con `topografia.md` §3.2, o pregunta si dudas.
- **Sin cota**: elevación 0 (código 38 ausente o `0.0`, todas las Z a 0) en un sitio a 2500 m. Es
  una curva *explotada* o mal exportada: **no la uses ni le deduzcas la cota** por las vecinas
  sin que el usuario lo diga (§5).

## 2. De curva a puntos y quiebres

1. **Un punto por vértice**, clase `quiebre`, con la cota de la curva (`z`) y la planta del
   vértice redondeada al milímetro. `numero`: `<cota><pieza>-<vértice>` (`2505a-001`, `2505b-001`
   para la segunda polilínea de la misma cota); `descripcion`: `CURVA 2505 MAESTRA (C-TOPO-MAJR)`.
2. **Densifica**: parte cada tramo más largo que el paso elegido (por omisión **5 m**; menos si las
   curvas están a menos de 5 m unas de otras) en partes iguales, a la misma cota. No es inventar:
   la curva está a esa cota en toda su longitud. Sirve para que la línea de quiebre siga la curva y
   el TIN no corte un codo con un tramo largo.
3. **Una línea de quiebre por polilínea** (`quiebres`), con sus puntos en orden y la descripción
   `curva 2505 maestra (C-TOPO-MAJR)`. Una curva **cerrada** (una cima, una hoyada) repite el
   primer número al final.
4. **Contorno**: si el dibujo trae el límite de la superficie (`C-TOPO-BNDY`, `LIMITE`), úsalo
   como en `topografia.md` §4.3; si no, **pregunta**. Sin contorno el TIN cubre el casco convexo
   de las curvas.
5. **Cotas puntuales** del origen (cimas, fondos de quebrada, cruces de vía): entran como
   `terreno`. Son las únicas que pueden cerrar una cima o un fondo (§4); **nunca** las pongas tú.
6. Comprueba antes de escribir: cada curva con **una sola cota**; las cotas **múltiplos del
   intervalo** (las que no lo son, pregunta); cada rótulo igual a la cota de la maestra más
   cercana; ninguna curva **cruza** a otra de distinta cota (si se cruzan, la CLI da
   `E_TOPO_GEOMETRIA` con los tramos: es un error del dibujo, pregunta; no muevas vértices).

## 3. Validar

```
redes -p out\prueba.redes --dry-run importar topografia --archivo curvas.topografia.json
```

Mira `topografia.puntos`, `quiebres`, los avisos y el bloque `calidad` (`topografia.md` §8.1).
Con curvas lo normal es:

- `W_TOPO_TERRAZAS`: triángulos planos (§4);
- `W_TOPO_TRIANGULOS_LARGOS` en las esquinas sin curvas y donde las curvas se separan (zona llana);
- ningún `W_TOPO_ESPIGAS` (si sale, una curva tiene la cota equivocada: compárala con su rótulo).

## 4. Terrazas falsas y `--sin-terrazas`

En un **codo** de una curva (el fondo de una quebrada, la cresta de una loma) Delaunay une a
menudo tres puntos **de la misma curva**: un triángulo plano, una **terraza** que no existe. Las
líneas de quiebre no lo evitan (la cuerda del codo no cruza ninguna curva). La CLI los cuenta en
`calidad.terrazas` y avisa con `W_TOPO_TERRAZAS` (las 10 de más área, con E, N, cota y área).

`importar topografia --sin-terrazas` **voltea** la arista de cada triángulo plano hacia el
triángulo vecino cuando ese vecino tiene un vértice de **otra cota** y el cuadrilátero es convexo:
la cuerda del codo se cambia por una arista hacia la curva siguiente. No añade ni mueve puntos, no
toca ninguna curva ni el contorno, y la cota de cada punto sigue igual; cambia **cómo se
interpola entre curvas**. Por eso es una opción del usuario, no la regla: el sobre trae
`topografia.sin_terrazas` (planos antes y después, aristas volteadas) y un aviso, y `fuentes`
guarda `triangulacion` con lo hecho.

Lo que queda plano después no tiene otra cota a la que apoyarse:

- **dentro de la curva más alta** (una cima cerrada) o **la más baja** (un fondo): sin una cota
  puntual del origen sigue plano. Si el DXF trae la cota de la cima, añádela como `terreno` (§2.5);
  si no, díselo al usuario: no la inventes;
- en el **borde** del casco convexo (la primera y la última curva del dibujo).

Ofrece `--sin-terrazas` al usuario cuando `W_TOPO_TERRAZAS` cuente muchos triángulos en codos;
**no lo pongas por tu cuenta**. Con `--agregar` la unión se triangula de nuevo y vale lo que diga
ese comando.

Si las curvas llegan como `terreno` de un `redes.plan/1`, `importar plan` e `importar reimportar`
aceptan el mismo `--sin-terrazas` (F21-08c): el sobre lo dice en `sin_terrazas` (en `reimportar`,
`importacion.sin_terrazas`) y `fuentes` lo guarda igual. Ese `terreno` no lleva líneas de quiebre:
si las curvas importan como restricción, mejor una `redes.topografia/1` aparte.

## 5. Preguntar (en un solo mensaje, con tu propuesta)

- **Intervalo** de las curvas (1 m, 2 m, 5 m) y cada cuánto va la maestra; las cotas que no caen
  en el intervalo.
- **Curvas sin cota** (elevación 0): ¿se dejan fuera o el usuario da su cota? Propón la que
  dirían las vecinas, pero solo entra si él la confirma, y entonces lo dice la `fuente`.
- **Maestras e intermedias** en capas distintas a las habituales, o capas que no sabes si son
  curvas (`TOPO`, `0`).
- **Curvas que se cruzan** o que repiten cota en el mismo sitio.
- **Cotas puntuales** sueltas (TEXT sin entidad): ¿son fiables?
- El **paso de densificación** si las curvas están muy juntas o muy separadas.
- **Contorno**: ¿hay límite de la superficie?
- **CRS y datum vertical** (`topografia.md` §5): un DXF no los dice.
- Después de importar: ¿quiere `--sin-terrazas`? (§4).

## 6. Ejemplo trabajado

`crates/redes-cli/tests/fixtures/curvas_civil3d/curvas_civil3d.dxf`: un sitio inventado para la
prueba en EPSG:32717 (400 × 300 m), con una quebrada (vaguada en E = 761 100) y una loma (cresta
en E = 761 300) sobre una ladera que sube al norte. 13 maestras cada 5 m (LWPOLYLINE con 38, capa
`C-TOPO-MAJR`) con su rótulo (TEXT, `C-TOPO-MAJR-LABL`) y 49 intermedias cada 1 m (POLYLINE 3D,
`C-TOPO-MINR`), de 2485 a 2522 m; 684 vértices.

| Del DXF | Lectura |
|---|---|
| `LWPOLYLINE`, `8 C-TOPO-MAJR`, `38 2505.000`, vértices 10/20 | curva maestra 2505: cada vértice un punto `quiebre` a z = 2505 |
| `POLYLINE` `70 8`, `VERTEX` … `30 2506.000` | intermedia 2506: la Z de los vértices, igual en todos |
| `TEXT` `1 2505` sobre la maestra | comprobación: coincide con su 38 |
| dos `POLYLINE` de `C-TOPO-MINR` con todas las Z = 0, entre la 2510 y la 2512 | **sin cota**: se preguntó; el usuario dijo dejarlas fuera (no se deduce 2511) |
| tramos de 0,5 m en los codos a más de 250 m en las laderas rectas (mediana 5,3 m) | densificados a ≤ 5 m: 3217 puntos |
| sin capa de límite | se preguntó: sin contorno |

Resultado: `curvas_civil3d.topografia.json` (60 quiebres, 3217 puntos). CRS confirmado
`EPSG:32717`; datum no declarado. `importar topografia` da `W_TOPO_TERRAZAS` con **246**
triángulos planos en los codos de la quebrada y de la loma; con `--sin-terrazas`, 237 aristas
volteadas y quedan **9**: en la curva más baja (2485) y la más alta (2522), sin nada debajo ni
encima, y astillas de puntos alineados en el borde del casco. El guion
`generar_curvas.py` de la misma carpeta escribe los dos archivos (es solo el generador de la
prueba, no una herramienta: D5); lo comprueban `crates/redes-core/tests/curvas_entrada.rs` y,
con el binario, `crates/redes-cli/tests/curvas_entrada.rs`.

## 7. Informe al usuario

Además de `topografia.md` §8: cuántas curvas (maestras e intermedias) y de qué capas, el
intervalo, el paso de densificación, las curvas que no entraron y por qué, las cotas puntuales
usadas, las terrazas (`W_TOPO_TERRAZAS`, con sus ubicaciones) y si se pidió `--sin-terrazas`.
Recuérdale que el terreno sale de curvas, no de puntos medidos: entre curvas la cota es una
interpolación.
