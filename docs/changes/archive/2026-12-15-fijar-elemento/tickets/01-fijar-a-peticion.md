# 01: Fijar un elemento a petición en el núcleo, con error de la tabla

**Qué construir:** refactor previo. El núcleo sabe fijar **una** referencia de elemento para un
conjunto de nodos y, si no puede, dice por qué con un código de la tabla de errores (referencia mal
formada, versión `@MAYOR` sin menor, no está en ninguna capa encendida, no pasa `biblioteca
validar`, parámetros de un nodo fuera de lo que declara el elemento, familia del elemento distinta de
la del nodo), con el elemento y el nodo en el mensaje, sin cambiar el proyecto. El árbol se arma una
vez por referencia y los parámetros se comprueban nodo por nodo. Sin capas encendidas solo encuentra
una referencia con capa que el proyecto ya fijó. La importación del plan (F25-05) pasa a usarlo y se
comporta exactamente igual: el error se vuelve el aviso `W_ELEMENTO_NO_ENCONTRADO` con el mismo texto
y el nodo dibuja su pieza de respaldo.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Tamaño:** S

**Cubre:** CA-07, CA-09

**Dimensiones:** ARQ, SEG, FIA, PRU

**Toca:** `library_pin` (y su módulo de pruebas), reexportes en `api::biblioteca`.

## Criterios de aceptación
- [ ] CA-07 (núcleo): cada rechazo de la lista da su código (propuesta de la Duda 2 del plan) y un
      mensaje con la referencia y, si aplica, el nodo; el proyecto queda igual (serialización
      idéntica) porque la función no lo cambia.
- [ ] CA-09 (núcleo): la misma referencia sin capa en usuario y oficial resuelve a la de usuario y
      devuelve el aviso `W_ELEMENTO_SOMBREADO`.
- [ ] Por familia, tres nodos con parámetros distintos: el árbol se arma una vez (cada manifiesto se
      lee una sola vez, contado en las fuentes de prueba) y un nodo con un parámetro fuera de rango
      rechaza el conjunto nombrando ese nodo.
- [ ] Las pruebas de `library_pin` de F25-05 siguen en verde sin tocarlas (mismos avisos, mismo
      texto, mismos árboles).
- [ ] ARQ: lo nuevo se reexporta elemento a elemento en `api`; guardias en verde.
- [ ] SEG: la referencia solo se interpreta con su gramática; cada elemento del árbol pasa
      `check_element` antes de considerarse fijable; los mensajes no llevan la raíz de la capa.
- [ ] FIA: ningún error se convierte en aviso sin su mensaje (regla `error-tragado`, línea base sin
      subir).

## Pruebas (TDD)
Primero las pruebas del rechazo con su código y la de «un armado por familia», en el módulo de
pruebas de `library_pin` con `FuentesMemoria`; después el cambio.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Quitar la comprobación de familia del nodo.
- Quitar la comprobación de parámetros por nodo (dejar solo la del primero).
- Aceptar sin capas una referencia que el proyecto no fijó.
Cero sobrevivientes.

## Documentos
Ninguno (refactor). La decisión menor «un elemento no encontrado rechaza el `Comando`» se anota en
el 08.
