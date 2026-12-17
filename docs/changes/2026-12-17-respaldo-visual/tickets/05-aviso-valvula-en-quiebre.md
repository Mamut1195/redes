# 05: Aviso de la válvula en un quiebre sin codo y su nota

**Qué construir:** cuando dos tubos giran en una válvula (pieza recta con bocas) y la regla
`cambio_direccion` no podía juzgar el giro por falta de catálogo o de un valor suyo, `validar` ya no
dice «no evaluable»: da un **aviso** sobre la válvula y sus dos tramos con el giro medido en grados,
el umbral 0,5° y su fuente «referencia de Redes, no norma: una válvula es una pieza recta (D150)», y
un mensaje que dice que la válvula es recta, que el diseño no trae codo, que no se corrige y qué dato
faltó para saber si una junta lo absorbe (D-1 (a)). Lo que el catálogo juzga sigue igual. Una función
del núcleo (debajo de `validar` y de `view`) da esos giros con el tramo que entra de costado; la nota
de dibujo de la válvula (inspector y `redes objeto ver`, D154) lo dice.

**Bloqueado por:** 01

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-10, CA-11, CA-13

**Dimensiones:** ING, ARQ, PRU, DAT

**Zona sensible:** `validar` → adversario corto al terminar (sonda: válvula con catálogo que juzga el
giro, válvula con uno o tres tramos, giro de 0,5°, `--reglas`, `--solo`, `ok:false` ⇔ salida ≠ 0).

**Toca:** núcleo `routing` (o `piece_inputs`, ver plan) con la función de giros en piezas rectas y el
tramo de costado; `validar` (`change_of_direction`, descripción en `REGLAS`, fuente en
`threshold_source`); `validar::element::drawing_notes` (nota de la válvula); pruebas del núcleo y de
la CLI con el binario real (archivo de la feature). La CLI no cambia de código.

## Criterios de aceptación
- [ ] CA-10: con el binario real, `redes validar` sobre una copia sin hornear de la cadena y sobre la
      versionada de `demo/` da un `cambio_direccion` `aviso` sobre VL-108 y otro sobre VL-109, con
      `objetos` [válvula, tramo que llega, tramo que sale], `medido` 90 ± 0,1, `umbral` 0,5, `unidad`
      «°», su fuente, y el mensaje pedido; ningún `cambio_direccion` `no_evaluable` tiene una válvula
      como primer objeto; el `resumen` los cuenta como incumplimientos; `ok:true` y salida 0; sin
      `--guardar` el `.redes` no cambia byte a byte; `--solo cambio_direccion` da los mismos.
- [ ] CA-11: un giro en un accesorio que no es codo, en un vértice de tramo, o en una válvula cuyo
      catálogo juzga el giro da el hallazgo de hoy.
- [ ] CA-13 (parte de la nota): `redes objeto ver --codigo VL-108` trae la nota de dibujo que nombra el
      tramo que entra de costado y dice que la válvula es recta y el diseño no trae codo (D150); sale
      de la misma función que usa el inspector.
- [ ] ING: el aviso lleva `medido`, `umbral`, unidad y fuente; ninguna norma incrustada; nada se
      corrige ni se dibuja un codo.
- [ ] DAT: de las huellas solo cambia `validar` (los avisos de CA-10 y la descripción de la regla en
      el `resumen`, plan Dudas 3); `redes esquema` no cambia (su golden sigue igual: ni regla ni código
      `W_` nuevos).
- [ ] ARQ: `view` no importa `validar`; la función vive debajo de los dos; guardias en verde.

## Pruebas (TDD)
Primero la función de giros en piezas rectas sobre la cadena (VL-108, VL-109 con su tramo de
costado), luego CA-10 en memoria (falla: hoy `no_evaluable`), luego CA-11, luego la CLI con el
binario real y la nota.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La válvula vuelve a `no_evaluable`.
- El aviso se da también cuando el catálogo juzga el giro.
- El tramo de costado es el alineado con la válvula.
- La fuente del umbral vuelve a la del catálogo.
Las entradas de `mutar.ps1` de la severidad de `cambio_direccion` se reapuntan al código nuevo
(listado en la spec); cero sobrevivientes.

## Captura
No (las capturas de VL-108 son del 06).

## Documentos
docs/22 (D-1 (a) y la fuente del aviso) en el 08; docs/04 (`validar`, aviso de la válvula) en el 08.
