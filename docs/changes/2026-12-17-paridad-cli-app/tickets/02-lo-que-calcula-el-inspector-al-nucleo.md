# 02: Peso, función, historial, red, colector, densidad y conteo del terreno salen del núcleo

**Qué construir:** lo que hoy solo calcula la app para su inspector, su tira de perfil y su barra
lateral lo da el núcleo por la fachada, con el mismo resultado: el texto del peso de un nodo con su
densidad y fuente (o «—» y por qué), la función del aforador (o «—»), las entradas del historial de
un objeto (mismo predicado, misma etiqueta, más nueva primero, tope del inspector), la red de un
objeto con su nombre de CLI (`agua|saneamiento|comun`, D-1 (a)), el colector que pasa por un tramo
o por el primer tramo de un nodo, la densidad del levantamiento en un punto sin armar la máscara
entera, y el conteo del terreno con sus nodos de malla. La app los usa desde allí y se ve igual.

**Bloqueado por:** 01

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-25

**Dimensiones:** ARQ, ING, REN, PRU

**Toca:** núcleo: funciones nuevas junto a la ficha, `cantidades`, `perfil`, la capa de red de la
vista (dos métodos nuevos, sin variantes nuevas), la calidad del terreno (densidad en un punto y el
lado de la rejilla), todo reexportado en `api`. App: inspector, tira de perfil, barra lateral y
árbol usan `api`. Antes de cambiar una función pública del núcleo, `codegraph impact`.

## Criterios de aceptación
- [ ] La densidad en un punto es igual a la de la máscara de la app (`points_per_ha`) en cada nodo de
      la cadena con levantamiento y `None` fuera de la superficie (prueba del núcleo).
- [ ] El colector por un nodo es el de su primer tramo, como la tira de perfil; por un tramo, el de
      `colector_de`; un código inexistente da `E_STATE_NOT_FOUND`.
- [ ] La red de cada objeto de la cadena coincide con la capa en que lo pone el árbol de la app.
- [ ] El historial de un objeto (aprobar, observar, cerrar, reabrir, fijar elemento) da las mismas
      entradas, orden y etiquetas que hoy el inspector; uno ya borrado del proyecto pero citado en el
      journal también.
- [ ] CA-25: capturas del 01 iguales píxel a píxel con el binario de este ticket.
- [ ] ING: el peso sale de la densidad declarada con su fuente o «—» con la causa (D26, D4); la
      función del aforador nunca se infiere (sin `funcion`, «—»).
- [ ] REN: la densidad en un punto no recorre la superficie entera (prueba de cuántos triángulos
      examina, o cifra en un terreno grande).
- [ ] ARQ: guardias en verde; `claves-de-familia-en-tabla` (aforador por `Family`, red por categoría).

## Pruebas (TDD)
Una prueba del núcleo por función, en rojo antes de moverla; después la app pasa a `api`.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El historial deja de invertir el orden.
- `asignar_elemento` deja de contar para el objeto.
- Un nodo toma su último tramo en vez del primero para el colector.
- Un común cae en la red de agua.
- El peso con densidad sin fuente se muestra como dato.
Cero sobrevivientes.

## Captura
Sí: las del 01, rehechas, con su `.commit`.

## Documentos
Ninguno (refactor sin cambio visible).
