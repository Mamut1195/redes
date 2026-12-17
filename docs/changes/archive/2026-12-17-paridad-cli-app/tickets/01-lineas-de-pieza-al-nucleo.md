# 01: Las líneas de la pieza horneada y del despiece salen del núcleo

**Qué construir:** las líneas que el inspector escribe de la pieza horneada (cada valor con su fuente
o «sin especificación de fabricante», las medidas adaptables al sitio) y del despiece (cada
componente con cantidad, material, DN y fuente; su peso; «sin despiece» y por qué) las arma el
núcleo y se ofrecen por la fachada, para que la CLI pueda publicarlas igual. La app las pide al
núcleo y el inspector se ve exactamente como antes. Antes de tocar nada se toman, con el binario de
`main`, las capturas de referencia del inspector que el cambio entero debe conservar (CA-25).

**Bloqueado por:** Ninguno

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-06, CA-25

**Dimensiones:** ARQ, PRU, UX

**Toca:** el módulo de líneas de pieza de la app pasa entero a un módulo del núcleo junto a la ficha
del objeto, reexportado en `api`; la app (pieza horneada, despiece) lo llama por `api`. Sus pruebas
viajan con él sin cambiar lo que afirman (listado en la spec). `mutar.ps1` reapunta las mutaciones
de ese código (conserva el BOM).

## Criterios de aceptación
- [ ] CA-25 (antes): con el binario de `main` y su `.commit`, capturas `--snap` del inspector de
      VL-111, TB-112 y sin selección sobre una copia de la cadena demo con VL-111 fijada a
      `oficial/valvulas/valvula-bridada@1.0`, en `out/paridad-cli-app/antes/`; también un accesorio con
      catálogo y un aforador (estados de referencia de la guardia). Con la orden exacta que las rehace.
- [ ] CA-25 (después): las mismas capturas con el binario del ticket son iguales píxel a píxel.
- [ ] CA-06 (base): el núcleo da, para una pieza horneada de la cadena, las mismas líneas de valores,
      de medidas adaptables y de despiece que hoy escribe el inspector (prueba del núcleo con la pieza
      de un nodo de la cadena y una sin catálogo).
- [ ] PRU: las pruebas de las líneas de pieza pasan en su nuevo sitio con los mismos nombres y
      afirmaciones; `regresion.py diff` las ve movidas, no borradas.
- [ ] ARQ: `fachada-unica`, `capas-sin-ciclos` (el módulo nuevo solo depende de biblioteca y base) y
      `fs-en-los-bordes` en verde; la app ya no tiene lógica de esas líneas.

## Pruebas (TDD)
Primero las capturas «antes». Luego se mueven las pruebas al núcleo (fallan: no hay módulo), se mueve
el código, y la app pasa a `api`.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Un valor sin catálogo deja de decir «sin especificación de fabricante».
- Un valor en mm se muestra sin pasar a metros.
- El peso del componente se pierde de la línea del despiece.
Cero sobrevivientes.

## Captura
Sí: antes y después en `out/paridad-cli-app/`, cada una con su `.commit`.

## Documentos
Ninguno (refactor sin cambio visible).
