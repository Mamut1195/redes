# 07: Botón «Halo» en la cinta y `--sin-halo`

**Qué construir:** en la cinta, pestaña Vista, un botón **Halo** (`cinta-halo`) enciende y apaga el
halo de la selección. Apagado, la selección sigue marcada con su anillo, su color de selección y su
rótulo, y la luz cálida que cuelga del halo se apaga con él (D-4 (a)). El botón dice su estado y se
alcanza con teclado como los demás. `--sin-halo` lo apaga desde el primer cuadro con `--snap`,
`--video` y `--script`. Nada de esto toca el `.redes` ni pasa por el canal de `Comando`. (Recordarlo
entre sesiones es del 08.)

**Bloqueado por:** Ninguno

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-17, CA-18

**Dimensiones:** UX, ARQ, PRU

**Toca:** app: estado del halo, brillo de la selección (`selection_glow`) y luz de la selección,
cinta (pestaña Vista y su lista de claves), opciones de arranque; pruebas de la app sin ventana;
capturas.

## Criterios de aceptación
- [ ] CA-17: con TB-112 seleccionado, un guion pulsa la pestaña Vista y **Halo**: `--tree` ya no
      tiene el halo (`luz-seleccion`) y sigue teniendo el anillo, el color de selección y el rótulo;
      la luz cálida se apaga; volver a pulsarlo lo devuelve. Capturas `--snap` con y sin halo de cerca
      (VL-111 a 2,5 m).
- [ ] CA-18: arrancar con `--sin-halo` (con `--snap`, `--video` o `--script`) da la selección sin
      halo desde el primer cuadro.
- [ ] UX: el botón muestra si está encendido o apagado; se llega a él con teclado; capturas con su
      `.commit`.
- [ ] ARQ: apagar el halo no cambia el `.redes`, su revisión ni su journal (prueba que compara el
      proyecto antes y después); ninguna llamada nueva al canal.

## Pruebas (TDD)
Primero la de `--tree` de CA-17 (falla: no hay botón), luego `--sin-halo` (falla: opción
desconocida).

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Apagar el halo deja la luz cálida encendida.
- Apagar el halo quita también el anillo.
- `--sin-halo` se ignora.
Cero sobrevivientes.

## Captura
Sí: con y sin halo, VL-111 a 2,5 m, en `out/vista-de-cerca/` con su `.commit`.

## Documentos
docs/04 (guía): botón **Halo**, `--sin-halo` y la clave `cinta-halo`.
