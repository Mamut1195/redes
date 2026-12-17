# 05: `objeto ver`: elemento, pieza, catálogo, fichas, densidad e historial

**Qué construir:** la ficha de `objeto ver` se completa con lo que el inspector muestra después de la
geometría: las notas de dibujo (en VL-111 fijada, las bocas en el eje de TB-111 y TB-112 y la
discrepancia del apoyo en m, D149; en VL-110, las de su pieza de respaldo), el elemento fijado
(referencia, nombre, licencia, fuente; `encontrado:false` con lo pedido; `null` sin elemento), el
modelo con su biblioteca (compartida o propia) y clave, la pieza horneada con la fuente de cada
valor, el despiece con su peso, el catálogo del fabricante y su nivel o «sin catálogo» y por qué
(solo si el proyecto tiene catálogos), la ficha de la familia y las de tema de sus atributos, la
procedencia, la densidad del levantamiento con el lado máximo del aspecto vigente, y el historial
del objeto.

**Bloqueado por:** 04

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-04, CA-05, CA-06, CA-07, CA-09, CA-10, CA-26

**Dimensiones:** ING, ARQ, SEG, REN, PRU

**Toca:** el módulo de la ficha del núcleo (secciones nuevas, con la carpeta de fichas y el aspecto
vigente en su contexto); la orden `objeto ver` (opción `--fichas`, ver Dudas 1 del plan); el golden;
pruebas del binario real y de la app.

## Criterios de aceptación
- [ ] CA-04: notas de dibujo de VL-111 (bocas en el eje de TB-111 y TB-112, discrepancia con valor en
      m) iguales al inspector; VL-110 con las de su pieza de respaldo; ninguna nota de VL-111 dice
      «centrado en el eje dibujado de los tramos conectados».
- [ ] CA-05: sección del elemento de VL-111 con referencia, nombre, licencia y fuente; elemento no
      encontrado → `encontrado:false` con lo pedido; nodo sin elemento → `null`.
- [ ] CA-06: en la cadena horneada, modelo, biblioteca y clave, cada valor de la pieza con su fuente o
      «sin especificación de fabricante», y el despiece con su peso, iguales al inspector y al
      despiece de `cantidades --grupo despiece` de ese objeto.
- [ ] CA-07: con un catálogo de `demo/catalogos` importado para agua, un accesorio cubierto trae el
      catálogo y su nivel y otro «sin catálogo» con su motivo, iguales al inspector; sin catálogos, la
      sección no sale.
- [ ] CA-09: ficha de la familia y de tema (ruta y estado, como `ficha` con `--fichas`), procedencia e
      historial del objeto, iguales al inspector.
- [ ] CA-10: con el levantamiento importado, la densidad en pts/ha con el lado máximo del aspecto
      vigente es igual a «densidad levantamiento» del inspector con la capa Densidad encendida; fuera
      de la superficie, `valor:null` y «—». Si la cadena no admite el levantamiento, se dice y se usa
      un proyecto de prueba con terreno levantado.
- [ ] CA-26 (parte): el golden solo gana lo de este ticket.
- [ ] ING: la discrepancia se publica, no se corrige (D149); ningún archivo de ficha citado se ejecuta.
- [ ] REN: tiempo de `objeto ver` de un nodo y de un tramo de la cadena, en release, anotado para el 11.

## Pruebas (TDD)
Primero las del binario real por CA en rojo; luego cada sección; al final la comparación de textos
con el inspector en la app (VL-111, VL-110, accesorio con catálogo, aforador, capa Densidad).

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La discrepancia del apoyo se omite o cambia de signo.
- `encontrado:false` sale como `true`.
- La sección de catálogo sale sin catálogos en el proyecto.
- La densidad usa el lado por omisión en vez del vigente.
Cero sobrevivientes.

## Captura
No.

## Documentos
docs/04 (secciones de la ficha).
