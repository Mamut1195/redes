# 11: Entradas hostiles, lectura sin efectos y presupuesto con 20 000 tramos

**Qué construir:** las órdenes nuevas aguantan un proyecto hostil y una red grande. Con textos de
control y escapes de terminal en un atributo, una nota de 100 000 caracteres y una entrada del
journal que cita una ruta absoluta de otra máquina, `objeto ver` y `proyecto historial` dan JSON
válido con esos textos escapados y completos, sin abrir ningún archivo citado ni entrar en pánico; un
`--codigo` de 10 000 caracteres da `E_STATE_NOT_FOUND`. Todas las órdenes de lectura dejan el `.redes`
idéntico. Con la red de 20 000 tramos del banco, `objeto ver` (nodo y tramo) y `proyecto historial
--codigo` con 20 000 entradas en el journal caben en el presupuesto, medido en release.

**Bloqueado por:** 05, 06

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-27, CA-28, CA-29

**Dimensiones:** SEG, FIA, REN, DAT, PRU

**Toca:** una prueba transversal de la CLI con el binario real (proyecto hostil, solo lectura); el
banco (fases nuevas para la ficha y el historial sobre la red en peine de 20 000 tramos y un journal
de 20 000 entradas); lo que la medición pida optimizar, sin cambiar lo que se ve.

## Criterios de aceptación
- [ ] CA-27: `objeto ver`, `objeto lista`, `proyecto historial`, `terreno aspecto` sin cambios,
      `perfil --colector` sin `--salida` y `proyecto rescate` dejan el `.redes` idéntico byte a byte
      (revisión y journal) y en una carpeta de solo lectura responden `ok:true` con `W_SIN_CERROJO`.
- [ ] CA-28: JSON válido con los textos hostiles escapados y completos; ningún archivo citado se abre
      (prueba con una ruta que no existe y otra que existe pero no debe leerse); sin pánico; `--codigo`
      de 10 000 caracteres → `E_STATE_NOT_FOUND`.
- [ ] CA-29: en release, cada orden ≤ 1 000 ms de punta a punta y ≤ 100 ms después de abrir; cifras
      antes (abrir hoy, 115 ms, docs/21 §4.3) y después anotadas con la orden que las reproduce, para
      el cierre.
- [ ] REN: si algo no cabe, se mide dónde se va el tiempo y se optimiza lo medido; no se cambia el
      presupuesto sin Jonnathan.
- [ ] SEG: `ok:false` ⇔ salida ≠ 0 con cada entrada hostil.

## Pruebas (TDD)
Primero CA-27 y CA-28 en rojo; luego las fases del banco (CA-29) en release.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La nota se corta a un largo fijo.
- Un carácter de control se elimina en vez de escaparse.
Cero sobrevivientes.

## Captura
No.

## Documentos
docs/21 (lo escribe el cierre con estas cifras).
