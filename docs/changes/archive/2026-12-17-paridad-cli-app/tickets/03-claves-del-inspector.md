# 03: Cada valor del inspector tiene clave, sin cambiar lo que se ve

**Qué construir:** cada valor que muestra el inspector de un nodo, de un tramo y del proyecto lleva
una clave estable con la que un guion `--script`, el `--tree` y la guardia PARIDAD lo encuentran:
Este, Norte, cotas de terreno, tapa y solera, medidas, diámetro interior, Desde, Hasta, DN, cotas
inicial y final, «dibujo» del tramo, líneas de la pieza horneada, resumen «N de M declarados»,
cada entrada del historial, y las filas del proyecto y del terreno (nombre, CRS, datums, estado,
objetos, puntos, nodos de malla). Las claves que ya existen no cambian y nada visible cambia. Queda
fijado cómo una prueba lee «el texto tal como lo escribe el inspector» de una fila cuyo número y
unidad se pintan por separado.

**Bloqueado por:** 02

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-24, CA-25

**Dimensiones:** UX, PRU

**Toca:** inspector de la app (filas de geometría, proyecto, historial, pieza horneada) y sus
pruebas; documento de claves de `--tree` en docs/04.

## Criterios de aceptación
- [ ] Primer paso: se mira qué emite `--tree` de una fila con clave ya existente
      (`inspector-latitud`) y se elige cómo la prueba recupera la cadena entera («3029.890 m»), sin
      tocar Rune (vendor intocable); si no se puede sin tocarlo, para y lo dice.
- [ ] CA-24 (base): prueba de la app que lista las claves de valor del `--tree` de VL-111, TB-112 y
      sin selección, y comprueba que cada valor mostrado tiene clave y que su texto es el que
      escribe el inspector.
- [ ] CA-25: las claves que ya existían siguen iguales (lista antes y después); capturas del 01
      iguales píxel a píxel; los guiones versionados de `demos/` se reproducen como antes
      (`versioned_scripts`).
- [ ] UX: ningún cambio de orden, texto ni color en el inspector.
- [ ] PRU: si una prueba ajena cuenta claves del `--tree` y cambia, se para y se añade a la spec
      antes de tocarla.

## Pruebas (TDD)
Primero la prueba de claves (falla: Este, Norte, Desde… no tienen clave), luego las claves.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Una fila pierde su clave (Desde).
- Dos entradas del historial comparten clave.
Cero sobrevivientes.

## Captura
Sí: las del 01, rehechas, con su `.commit`.

## Documentos
docs/04 (claves de `--tree` del inspector).
