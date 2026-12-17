# Spec: Paridad CLI–app — ficha del objeto, historial, aspecto del terreno y guardia PARIDAD

Estado: aprobada (puerta 1, 17/12)
Épica: [ROADMAP](../../product/ROADMAP.md), fila 15 «Paridad CLI–app» (D23). Viene de la
[auditoría de paridad del 15/12](../../audits/2026-12-15-paridad-cli-app/auditoria.md): resuelve sus
huecos 1, 2, 3, 5, 6 y 7 (filas 28–35, 38, 52, 54, 58, 61, 68–75, 77–79, 83–85, 87–89, 91–93, 95,
98 y 101), ratifica el hueco 4 (deshacer) y construye la guardia que propone. Se suma lo que la app
ganó con «Vista de cerca» (17/12): notas de colocación del elemento fijado y su discrepancia de apoyo
en el inspector, botón **Halo**, preferencia de la app y **Acercar**.

## Problema
D23 promete que todo se hace con la app compilada y la CLI `redes`, y docs/04 dice «Todo lo que hace
la app lo hace la CLI, y al revés». La auditoría del 15/12 encontró que no es así: de 102 acciones o
datos de la app, 25 tienen un camino a medias y 12 ninguno. Nada de lo que **cambia** el proyecto
queda fuera de la CLI; los huecos están en **leer**:
- **No hay ficha del objeto.** `objeto lista` da 8 campos por nodo y 11 por tramo. Lo demás que
  muestra el inspector (Desde y Hasta del tramo, latitud y longitud, cotas de terreno y tapa,
  medidas, notas de dibujo, elemento fijado, modelo, catálogo por objeto, pieza horneada con sus
  fuentes, datos importados, peso, atributos con su fuente, «sin dato en el origen») no sale en
  ningún sobre. Sin Desde y Hasta un agente no sabe qué pozos une un tramo.
- **El journal no se lee.** El agente no ve qué se hizo, cuándo ni con qué comando, y la guía le
  pide copiar entradas del journal a un lote sin darle cómo leerlas.
- **El aspecto del terreno se escribe a ciegas.** Solo entra por `aplicar --comandos` con el objeto
  `vista_terreno` entero, y ninguna orden lo devuelve: para encender las curvas hay que leer el
  `.redes` a mano.
- **Búsqueda, árbol y capas sin red ni prefijo de código**; `perfil` sin colector; los nodos de
  malla del terreno y el conteo por capa no salen; un `.rescate` que dejó una ventana no se puede
  mirar desde la CLI.
- **Ninguna prueba exige la paridad.** Un botón o un dato nuevo de la app puede quedar sin camino en
  la CLI y nadie se entera.

Leer el `.redes` o un GeoJSON exportado a mano no cuenta como camino (decisión del 17/12): el
contrato es el sobre `redes.envelope/1`.

## Solución
1. **`redes objeto ver --codigo X`: la ficha del objeto.** Publica, en el sobre, lo mismo que el
   inspector de la app muestra de un nodo o de un tramo, sacado de las mismas funciones del núcleo:
   cabecera (código, tipo, familia, subtipo, estado, red), y por secciones las filas de la ficha.
   Cada fila trae su clave estable, su etiqueta, el texto tal como lo escribe el inspector (con «—»
   si falta) y, si es un número, su valor, su unidad y su fuente (`Dato`); lo que falta va como
   `null`, nunca rellenado. Lo que hoy calcula la app para su inspector y la CLI no puede importar
   (líneas de la pieza horneada, peso, función del aforador, densidad del levantamiento, historial
   del objeto) pasa al núcleo detrás de la fachada, y la app lo usa desde allí: una sola fuente para
   los dos. No incluye lo que ya tiene orden propia: el hallazgo de la última validación (`validar`)
   y las observaciones (`objeto observaciones`).
2. **`redes proyecto historial [--codigo X] [--limite N]`: el journal.** Lista las entradas, la más
   nueva primero: revisión, fecha UTC, usuario (solo si el journal lo anotó, D2) y el comando
   completo tal como lo guarda el journal, que se puede pegar en un lote `redes.comandos/1`. Con
   `--codigo` da las mismas entradas que la sección «Historial» del inspector para ese objeto.
3. **`redes terreno aspecto`: leer y cambiar el aspecto del terreno.** Sin opciones, devuelve el
   aspecto vigente completo (cada ajuste con su valor, también los que están por omisión) y lo que
   dicen las leyendas que dependen de él (umbral de densidad y triángulos que marca). Con opciones
   (`--curvas si`, `--rampa grises`, `--luz-azimut 315`…), arma el objeto completo cambiando solo lo
   pedido y lo aplica con el `op` existente `aspecto_terreno` por el canal único; si nada cambia, no
   guarda ni anota nada. No es un `op` nuevo.
4. **Lo menor que falta.** `objeto lista` gana el campo `red` en cada ítem y los filtros `--red` y
   `--codigo-prefijo`, sin cambiar sus campos ni su orden; `proyecto info` gana el conteo por capa
   (`capas`) y los nodos de malla del terreno (`terreno.nodos_malla`); `perfil --colector <código>`
   dibuja el colector que contiene ese tramo (o el primero de ese nodo), como la tira de perfil de la
   app.
5. **`redes proyecto rescate`: mirar el rescate sin tocarlo.** Dice si hay un `.rescate` junto al
   `.redes`, de qué revisión partió, si la app lo ofrecería para Recuperar (parte de la revisión en
   disco) y qué cambia por objeto frente al `.redes`, con la forma de `proyecto diff`. Nunca lo carga
   en el proyecto, ni lo borra, ni lo cambia (enmienda de D148, D-2).
6. **Guardia PARIDAD.** Una tabla de paridad en la app que da a cada acción pulsable y a cada dato
   del inspector su camino en la CLI: un `op`, una orden de `redes esquema` con el puntero JSON del
   dato, «presentación» con su motivo, o «decidido» con la decisión que lo deja fuera. Cuatro
   pruebas la hacen cumplir: toda acción y todo dato tienen fila; todo camino existe; todo dato
   coincide, texto a texto, con lo que da su orden sobre el mismo proyecto; todo `op` tiene orden
   propia. Al cerrar el cambio no queda ninguna fila «pendiente»: solo presentación y lo decidido
   (deshacer y rehacer, docs/25 §2.2). Para que la guardia pueda leerlos, los valores del inspector
   que hoy no tienen clave la ganan (sin cambiar lo que se ve ni las claves existentes).
7. **Sin deshacer en la CLI (ratificado el 17/12).** Deshacer y rehacer siguen siendo de la ventana
   (docs/25 §2.2); en la CLI la salida es `--dry-run` antes de aplicar. docs/04 deja de decir «todo»
   sin excepciones y nombra lo decidido y lo de presentación.

## Historias de usuario
1. Como agente, quiero la ficha completa de un objeto en JSON, con cada número y su fuente, para
   contestarle al ingeniero lo mismo que vería en el inspector sin abrir la app.
2. Como agente, quiero saber qué pozos une un tramo, para armar la topología de la red.
3. Como agente, quiero leer el journal y copiar un comando a un lote, para saber qué se hizo y
   repetirlo con su huella.
4. Como agente, quiero encender las curvas sin reconstruir el aspecto del terreno a mano, para
   preparar una captura o una exportación sin riesgo de apagar otro ajuste.
5. Como agente, quiero decirle al ingeniero qué cambios quedaron en el rescate de una ventana
   cerrada, sin tocarlo, para que decida si los recupera.
6. Como mantenedor, quiero que un botón o un dato nuevo de la app sin camino en la CLI rompa `check`,
   para que la paridad de D23 no se pierda.

## Criterios de aceptación
Salvo que se diga otra cosa, todo se comprueba con el binario real `redes` sobre una copia de la
cadena demo versionada (horneada) con `VL-111` fijada a `oficial/valvulas/valvula-bridada@1.0`
(como en Vista de cerca), y se lee el sobre `redes.envelope/1`. «Igual que el inspector» quiere decir
el texto del elemento con esa clave en `redes-app --snap --seleccion X --tree` sobre el mismo
`.redes`. «Fila con `Dato`» quiere decir `{clave, etiqueta, texto, valor, unidad, fuente}` (D-0).

**Ficha del objeto: `objeto ver`**
- CA-01 DADO la cadena CUANDO se corre `redes objeto ver --codigo TB-112` ENTONCES sale `ok:true`,
  código 0, `command` = `objeto.ver`, `data.tipo` = `tramo`, con familia, subtipo, estado y red; y
  `data.desde` y `data.hasta` son los códigos de sus nodos extremos, iguales a «Desde» y «Hasta» del
  inspector de TB-112.
- CA-02 DADO la cadena CUANDO se pide la ficha de TB-112 ENTONCES trae, como filas con `Dato`, el DN,
  las cotas inicial y final, las longitudes 3D, en planta y declarada con su fuente, la referencia de
  Z con su fuente y los campos del tramo (vértices, soleras de cada extremo), cada `texto` igual que
  el inspector; y un tramo sin DN declarado da `valor:null` y `texto` «—».
- CA-03 DADO la cadena CUANDO se pide la ficha de un pozo de inspección ENTONCES trae Este y Norte,
  latitud y longitud en el datum del proyecto (con el datum nombrado), cotas de terreno, tapa y
  solera, las medidas con su fuente («cotas del diseño», «medida en su .glb») y el diámetro
  interior, cada `texto` igual que el inspector; y DADO un proyecto cuyo CRS no da latitud y
  longitud ENTONCES esas dos filas no salen (no se supone ninguna).
- CA-04 DADO la cadena CUANDO se pide la ficha de VL-111 ENTONCES sus notas de dibujo dicen que las
  bocas van en el eje de TB-111 y TB-112 y dan la discrepancia del apoyo con su valor en m, igual que
  el inspector; la de VL-110 (sin elemento fijado) da las notas de su pieza de respaldo; y ninguna
  nota de VL-111 dice «centrado en el eje dibujado de los tramos conectados».
- CA-05 DADO la cadena CUANDO se pide la ficha de VL-111 ENTONCES la sección del elemento trae
  referencia, nombre, licencia y fuente; DADO un nodo cuyo elemento pedido no está en el proyecto
  ENTONCES trae `encontrado:false` con lo que se pidió (el «elemento no encontrado» del inspector); y
  DADO un nodo sin elemento ENTONCES la sección es `null`.
- CA-06 DADO la cadena horneada CUANDO se pide la ficha de un nodo con pieza ENTONCES trae su modelo,
  de qué biblioteca viene (compartida o propia) y su clave, cada valor de la pieza horneada con su
  fuente (o «sin especificación de fabricante» donde la receta no leyó catálogo) y el despiece con
  su peso, iguales al inspector y al despiece de `cantidades --grupo despiece` de ese objeto.
- CA-07 DADO la cadena con un catálogo del fabricante importado para agua CUANDO se pide la ficha de
  un accesorio cubierto y de otro sin catálogo ENTONCES la del primero trae el catálogo y el nivel al
  que se asignó, y la del segundo «sin catálogo» con su motivo, iguales al inspector; y en un
  proyecto sin catálogos la sección no sale (como en la app).
- CA-08 DADO un nodo con datos importados, peso por densidad declarada y atributos de su familia
  CUANDO se pide su ficha ENTONCES trae los datos importados con valor, unidad y fuente; el peso con
  la densidad y su fuente (o `null` y por qué); los atributos con «N de M declarados», cada uno con
  su fuente, y los no declarados con `valor:null` y `texto` «—»; la lista «sin dato en el origen»
  del objeto; y, para un aforador sin `funcion`, la función con `texto` «—». Todo igual que el
  inspector.
- CA-09 DADO la cadena CUANDO se pide la ficha de un objeto ENTONCES trae la ficha de su familia y
  las fichas de tema de sus atributos (ruta y estado, buscadas como `ficha`, con `--fichas`), la
  procedencia del proyecto y el historial del objeto (CA-13), iguales al inspector.
- CA-10 DADO una copia de la cadena con su levantamiento CUANDO se pide la ficha de un nodo sobre el
  terreno ENTONCES trae la densidad del levantamiento en pts/ha con el lado máximo del aspecto
  vigente, igual a la fila «densidad levantamiento» del inspector con la capa Densidad encendida; y
  fuera de la superficie, `valor:null` y «—».
- CA-11 DADO la cadena CUANDO se corre `objeto ver --codigo NO-EXISTE` ENTONCES sale `ok:false`,
  `E_STATE_NOT_FOUND`, código 4 y una pista que nombra `objeto lista`; sin `--codigo`, salida 2
  con el error de uso de la CLI, como toda opción obligatoria (enmienda del orquestador en construir,
  17/12: llevar los errores de uso al sobre es UX-06 de la auditoría, épica 14); y en los dos casos el `.redes` queda idéntico byte a byte.

**Historial: `proyecto historial`**
- CA-12 DADO una copia de la cadena sobre la que se aprobó, observó y cerró una observación y se fijó
  un elemento CUANDO se corre `redes proyecto historial` ENTONCES cada entrada trae `revision`,
  `cuando`, `usuario` (`null` si el journal no lo anotó, D2), `op` y el `comando` completo como lo
  guarda el journal, la más nueva primero, con `total`; con `--limite 2` salen dos y
  `truncado:true`; `--limite 0` o negativo da `E_ARG_INVALID` con código 2.
- CA-13 DADO esa copia CUANDO se corre `proyecto historial --codigo VL-111` ENTONCES salen las mismas
  entradas, en el mismo orden, que la sección «Historial» del inspector de VL-111; un objeto sin
  cambios de revisión da la lista vacía con `ok:true`; y un código que ya no está en el proyecto
  pero sí en el journal lista sus entradas.
- CA-14 DADO la entrada `asignar_elemento` del historial de CA-12 CUANDO se pega su `comando` en un
  lote y se corre `redes aplicar --comandos` sobre otra copia de la cadena sin fijar ENTONCES el
  lote se acepta y VL-111 queda fijada con la misma referencia y huella que con `biblioteca fijar`.

**Aspecto del terreno: `terreno aspecto`**
- CA-15 DADO la cadena con terreno CUANDO se corre `redes terreno aspecto` sin opciones ENTONCES
  `data.aspecto` trae todos los ajustes (sombreado, luz, rampa, cotas mínima y máxima o `auto`,
  opacidad, ortofoto, curvas, densidad, suavizado) con los nombres del `.redes` y su valor vigente,
  también los que están por omisión, iguales a lo que encienden los chips de la pestaña Terreno de
  la app; trae el umbral de la capa Densidad y cuántos triángulos lo superan, iguales a su leyenda;
  y el `.redes` queda idéntico byte a byte.
- CA-16 DADO la cadena con las curvas apagadas CUANDO se corre `terreno aspecto --curvas si`
  ENTONCES se aplica un solo `aspecto_terreno` por el canal, cuyo objeto solo difiere del vigente en
  `curvas.visibles`; la revisión sube en 1, el journal gana esa entrada, y el proyecto es el mismo
  que deja pulsar el chip de las curvas en la app sobre la misma copia y guardar (salvo la fecha
  de la entrada del journal).
- CA-17 DADO la cadena CUANDO se corre `terreno aspecto` con valores iguales a los vigentes ENTONCES
  sale `ok:true` con `cambiado:false` y ni la revisión ni el journal cambian; con `--dry-run`
  devuelve el aspecto resultante sin guardar; y con un valor no admitido (NaN, opacidad 1,5,
  intervalo de curvas 0, rampa desconocida) sale `E_ARG_INVALID`, código 2, y el `.redes` queda
  idéntico byte a byte.

**Lo menor: `objeto lista`, `proyecto info`, `perfil`**
- CA-18 DADO la cadena CUANDO se corre `objeto lista` ENTONCES cada ítem trae `red` (D-1) y conserva
  sus campos y su orden de hoy; `--red agua` y `--codigo-prefijo vl` (sin distinguir mayúsculas,
  como la búsqueda) filtran y se combinan con `--familia` y `--estado`; el conjunto de códigos por
  red es el de esa red en el árbol de la app y `total` cuenta lo filtrado; y `--red otra` da
  `E_ARG_INVALID` con código 2.
- CA-19 DADO la cadena CUANDO se corre `proyecto info` ENTONCES `capas` trae cuántos objetos tiene
  cada capa, igual a la barra lateral de la app, y `terreno.nodos_malla` los nodos de malla usados
  (`null` sin malla), igual a «de ellos, nodos de malla»; y los campos que ya tenía conservan nombre
  y tipo.
- CA-20 DADO la cadena CUANDO se corre `redes perfil --colector X` con X un tramo del colector, y con
  X un pozo ENTONCES el sobre es el de `perfil --tramos` con los tramos que muestra la tira de perfil
  de la app al elegir X; un código inexistente da `E_STATE_NOT_FOUND` con código 4; y combinado con
  `--tramos` o `--desde`, `ok:false` con código 2.

**Rescate: `proyecto rescate`**
- CA-21 DADO un `.redes` con un rescate junto a él escrito por la fachada de la app (partido de su
  revisión en disco, con una observación y una aprobación sin guardar) CUANDO se corre
  `redes proyecto rescate` ENTONCES sale `ok:true` con `existe:true`, la revisión de la que partió,
  la del `.redes`, `recuperable:true` y los cambios por objeto con la forma de `proyecto diff`; y
  el rescate y el `.redes` quedan idénticos byte a byte. DADO uno que partió de otra revisión
  ENTONCES `recuperable:false`. Sin rescate, `existe:false` con `ok:true`. DADO uno ilegible ENTONCES
  `ok:false` con el código que da leerlo, código de salida distinto de 0, y el archivo sigue ahí.

**Guardia PARIDAD**
- CA-22 DADO la tabla de paridad CUANDO corre su prueba ENTONCES cada clave pulsable de la cinta
  (`ribbon::actions()`, cada desplegable abierto) y del `--tree` de los estados de referencia (sin
  selección; VL-111; TB-112; un accesorio con catálogo; un aforador; cada pestaña abierta; la capa
  Densidad encendida) tiene fila, incluidas `cinta-halo` y `btn-acercar`; y una prueba de la propia
  guardia demuestra que un botón con clave nueva sin fila la hace fallar.
- CA-23 DADO la tabla CUANDO corre su prueba ENTONCES cada `op` citado está en `COMMAND_SPECS`, cada
  orden citada está en los `comandos` de `redes esquema` (binario real), cada «decidido» cita una
  decisión que existe en docs/22 o un apartado que existe en docs/25, cada «presentación» trae su
  motivo, y cada `op` de `COMMAND_SPECS` tiene su orden propia (ninguno queda «solo lote»).
- CA-24 DADO los estados de referencia de CA-22 CUANDO corre la prueba de datos ENTONCES cada valor
  del inspector con clave tiene fila con su orden y su puntero JSON, y el texto que da esa orden
  sobre el mismo proyecto es igual, carácter a carácter, al que muestra el inspector; al cerrar el
  cambio ninguna fila está marcada pendiente.
- CA-25 DADO la app antes y después del cambio CUANDO se captura `--snap` del inspector de VL-111,
  TB-112 y sin selección ENTONCES las capturas son iguales píxel a píxel (las claves nuevas no
  cambian lo que se ve); las claves que ya existían siguen iguales; y los guiones versionados de
  `demos/` se reproducen como antes.

**Contrato, lectura sin efectos, hostilidad y rendimiento**
- CA-26 DADO el binario CUANDO se corre `redes esquema` ENTONCES su golden muestra las órdenes y
  opciones nuevas, en español y con su ayuda, y nada más cambia; `contrato.rs` comprueba que
  `objeto lista` y `proyecto info` conservan sus campos y tipos; y en cada orden nueva `ok:false` ⇔
  código de salida distinto de 0.
- CA-27 DADO la cadena CUANDO se corren `objeto ver`, `objeto lista`, `proyecto historial`,
  `terreno aspecto` sin cambios, `perfil --colector` sin `--salida` y `proyecto rescate` ENTONCES el
  `.redes` queda idéntico byte a byte, con la misma revisión y el mismo journal; y en una carpeta de
  solo lectura responden `ok:true` (con `W_SIN_CERROJO`, D147).
- CA-28 DADO un proyecto con un atributo de texto con caracteres de control y escapes de terminal,
  una nota de 100 000 caracteres y una entrada del journal que cita una ruta absoluta de otra
  máquina CUANDO se corren `objeto ver` y `proyecto historial` ENTONCES la salida es JSON válido con
  esos textos escapados y completos, ningún archivo citado se abre, y no hay pánico; y un
  `--codigo` de 10 000 caracteres da `E_STATE_NOT_FOUND` sin pánico.
- CA-29 DADO la red de 20 000 tramos del banco (docs/21 §4.3), en release, CUANDO se corren
  `objeto ver` de un nodo y de un tramo, y `proyecto historial --codigo` con un journal de 20 000
  entradas ENTONCES cada orden cabe en 1 000 ms de punta a punta y su trabajo después de abrir el
  proyecto en 100 ms; antes y después van a docs/21 con la orden que los reproduce.

## Decisiones
Tomadas por el orquestador con Jonnathan antes de esta spec (17/12): la CLI sigue sin deshacer
(docs/25 §2.2); leer el `.redes` o un GeoJSON a mano no cuenta como camino; `objeto ver`,
`proyecto historial` y `terreno aspecto` solo leen o arman un `op` existente (ningún `op` nuevo);
mostrar un `.rescate` entra si es pequeño (lo es: reutiliza leer el rescate y `proyecto diff`).
Se anotan en docs/22 como una decisión nueva (D154) al construir.

- **D-0 · Forma de la ficha (contrato nuevo, aditivo).** El sobre de `objeto ver` lleva:
  ```
  data: { codigo, tipo: "nodo"|"tramo", familia, subtipo, estado, red,
          desde?, hasta?,                       // solo tramo: códigos, o null
          secciones: [ { clave, titulo,
                         filas: [ { clave, etiqueta, texto,       // texto = el del inspector, «—» si falta
                                    valor, unidad, fuente } ] } ] } // valor null si falta; unidad y fuente null si no aplica
  ```
  `clave` de cada fila es la misma que usa el inspector (y la tabla PARIDAD); `valor` es número si la
  fila es una cantidad y texto si no. Ningún valor se calcula aquí que el inspector no muestre.
- **Nombres.** Órdenes y opciones en español, en el estilo de las existentes: `objeto ver
  --codigo`, `proyecto historial --codigo --limite`, `terreno aspecto` con `--sombreado si|no`,
  `--luz-azimut`, `--luz-altura`, `--rampa`, `--rampa-min`, `--rampa-max` (número o `auto`),
  `--rampa-opacidad`, `--curvas si|no`, `--curvas-intervalo`, `--curvas-maestra-cada`,
  `--curvas-rotulos si|no`, `--densidad si|no`, `--densidad-lado-max`, `--ortofoto si|no`,
  `--ortofoto-opacidad`, `--ortofoto-sombreado si|no`, `--suavizado si|no`; `objeto lista --red
  --codigo-prefijo`; `perfil --colector`; `proyecto rescate`. Campos del sobre con los nombres del
  `.redes` (`vista_terreno`) donde existen. Los rangos admitidos son los mismos con que el núcleo
  sanea un `vista_terreno` leído del `.redes`.
- **`proyecto historial`**: `--limite` por omisión 100; el orden es el del inspector (la más nueva
  primero); el filtro por objeto es el mismo predicado que usa el inspector, que pasa al núcleo.
- **Sin romper los sobres existentes**: `objeto lista` y `proyecto info` solo ganan campos; ningún
  campo cambia de nombre, tipo ni orden; ningún código `E_*` cambia.

## Decisiones tomadas en la puerta 1
Decididas por el usuario el 17/12 (acepta las recomendaciones): D-1 (a), D-2 (a) —la enmienda de D148 va a docs/22 en el ticket que añade `proyecto rescate`—; el grupo se llama `terreno aspecto`. Opciones como se escribieron:
Cada una con su recomendación; los CA están escritos para la recomendación.
- **D-1 · Nombres de la red en `objeto lista` (`red` y `--red`).** La app clasifica por el prefijo
  de la familia en tres capas («Agua potable», «Alcantarillado», «Estructuras comunes»); la CLI ya
  nombra las redes `agua|saneamiento` en `exportar --red` (D67, que reparte los comunes por sus
  tubos). Opciones: (a) la clasificación de las capas de la app, con los nombres de la CLI:
  `agua|saneamiento|comun`; (b) la misma clasificación con los nombres de las capas:
  `agua|alcantarillado|comunes`; (c) la regla de D67 de `exportar` (un común va en la red de sus
  tubos; puede estar en dos). **Recomendación: (a)**: es lo que ve el revisor en el árbol (paridad),
  y los nombres son los de las claves de familia y de `exportar --red`.
- **D-2 · Enmienda de D148: la CLI lee el rescate.** D148 dice «la CLI nunca lo lee ni lo borra».
  Opciones: (a) enmendarla: la CLI lo lee solo para mostrarlo con `proyecto rescate`, nunca lo carga
  en el proyecto, nunca lo borra ni lo cambia, y Recuperar, Descartar y Conservar siguen siendo de
  la ventana; (b) dejar D148 como está y sacar `proyecto rescate` del cambio (el agente no puede
  decir qué quedó en el rescate). **Recomendación: (a)**. CA-21 está escrito para (a).

## Calidad
- ARQ: toca la CLI (órdenes nuevas y campos nuevos en dos sobres), la fachada `api` (reexporta lo
  que hoy calcula solo la app para su inspector: líneas de la pieza horneada, peso del nodo, función
  del aforador, densidad del levantamiento, historial del objeto, red de un objeto; y la ficha
  estructurada con `valor` y `unidad` junto a las filas `SheetRow` de hoy), el núcleo de la ficha
  (`object_sheet` y lo que pasa a él desde la app) y la app (el inspector lee esas funciones del
  núcleo; claves nuevas en sus valores; la tabla y las pruebas PARIDAD, solo en pruebas). Reglas:
  `fachada-unica` (la CLI y la app solo usan lo nuevo por `api`; nada se copia de la app a la CLI),
  `canal-unico-de-cambios` (`terreno aspecto` aplica `aspecto_terreno` por `api::aplicar` y guarda en
  el `save` único; las demás órdenes nuevas no guardan), `io-por-puertos` (leer el rescate y las
  fichas va por los puertos que ya usan `leer_rescate` y `ficha`; el núcleo no lee el entorno),
  `capas-sin-ciclos` (lo que baja al núcleo no depende de la vista ni de la app), y
  `claves-de-familia-en-tabla` (la red de un objeto sale de la tabla de familias, sin comparar
  claves sueltas). Cambiar una función pública del núcleo exige `codegraph impact` antes. Ninguna
  regla se rompe; no pide ADR. La guardia PARIDAD entra al mapa de determinismo como regla nueva.
- SEG: entradas nuevas: `--codigo`, `--codigo-prefijo`, `--red`, `--limite`, `--colector`, las
  opciones de `terreno aspecto` y el `.rescate` (no se da su ruta: se deriva del `.redes`). Se
  validan en el borde (rangos, NaN, valores cerrados) y lo inválido no cambia nada (CA-17, CA-11).
  Los textos ajenos del proyecto (atributos, notas, rutas del journal y de las fuentes, usuario) se
  emiten como texto JSON escapado y nunca se abren ni se ejecutan (CA-28). El rescate se lee con la
  validación y el límite de tamaño de un `.redes` y nunca se escribe ni se borra (CA-21). El usuario
  del journal solo sale si el journal lo anotó (D2, D43); no se añade identidad.
- DAT: no cambia el esquema `.redes` ni el journal ni `redes.rescate/1`. Las órdenes de lectura no
  tocan el `.redes` (CA-27). `terreno aspecto` escribe solo con un cambio real, por el canal, una
  entrada del journal por orden (CA-16, CA-17). Invariante: la ficha y el historial se leen del
  proyecto abierto, sin caché.
- REN: presupuesto con la red de 20 000 tramos (CA-29): cada orden ≤ 1 000 ms de punta a punta en
  release y ≤ 100 ms después de abrir (abrir hoy: 115 ms, docs/21 §4.3). La ficha no recorre la red
  entera más de una vez por sección; la densidad arma la máscara solo para la ficha que la pide. Sin
  verificar hoy: se mide antes y después y va a docs/21.
- FIA: un objeto con datos a medias da `null` y «—» donde falta, sin fallar; un rescate ilegible
  falla con su código sin borrarlo; una orden de lectura sin cerrojo responde (D147).
- PRU: un test por CA-NN que lo nombra. CLI con el binario real para CA-01…CA-21 y CA-26…CA-29; la
  guardia y las comparaciones con el inspector en las pruebas de la app (CA-16, CA-22…CA-25);
  núcleo para lo que baja de la app (sus pruebas viajan con ello). Mutaciones `-Solo` del código
  tocado con 0 sobrevivientes (entre ellas: perder Desde/Hasta, rellenar un «—», cambiar más de un
  ajuste del aspecto, guardar sin cambio, saltar una clave en la guardia).
- ING: ningún número sin fuente: cada fila numérica de la ficha lleva `unidad` y `fuente`, o
  `valor:null` y «—» (límite duro D4); la discrepancia del apoyo se informa, no se corrige (D149);
  latitud y longitud solo si el CRS las da, nunca supuestas (D25). Ninguna orden calcula hidráulica,
  cantidades nuevas ni verifica norma: solo publica lo que el inspector ya muestra.
- UX: cada error de una orden nueva trae su pista de qué hacer (`objeto lista`, rangos admitidos,
  `--tramos` o `--colector`). En la app nada visible cambia (CA-25); las claves nuevas sirven a
  guiones y a la guardia.

## Pruebas
Punto de entrada principal: el binario `redes` sobre copias de la cadena demo versionada (con VL-111
fijada, un catálogo importado y su levantamiento), leyendo el sobre JSON. La comparación con el
inspector corre en las pruebas de la app: abre el mismo `.redes` en el `Runtime`, elige el objeto y
compara cada texto con clave con lo que da la orden, como ya hace `cli_equals_app`. La guardia PARIDAD
vive en la app (solo pruebas) y corre `redes esquema` una vez. El rendimiento usa la red en peine del
banco de 20 000 tramos. Todo corre en `check`; CA-29 en `check -Completo` (release).

## Demo
Prueba de feature que se graba (feature `paridad-cli-app`, CLI con vhs): sobre una copia de la
cadena, `objeto lista --red agua --codigo-prefijo vl`, `objeto ver --codigo TB-112` (Desde y Hasta),
`objeto ver --codigo VL-111` (elemento, notas de dibujo con su discrepancia), `terreno aspecto` y
`terreno aspecto --curvas si`, `proyecto historial --codigo VL-111`, `perfil --colector TB-112` y
`proyecto rescate` · recorre: CA-01, CA-04, CA-05, CA-12, CA-13, CA-15, CA-16, CA-18, CA-20, CA-21.

## Tests existentes que cambian
- `crates/redes-cli/tests/snapshots/golden_esquema__esquema.snap` — gana las órdenes y opciones
  nuevas (CA-26); nada más cambia.
- `crates/redes-app/src/piece_labels.rs` — sus funciones bajan al núcleo para que la CLI las use, y
  sus pruebas viajan con ellas sin cambiar lo que afirman (CA-06, CA-24).
- `scripts/mutar.ps1` — las mutaciones que apuntan al código que baja de la app al núcleo se
  reapuntan, y se añaden las del código nuevo (CA-01, CA-06, CA-16, CA-22); conserva su BOM UTF-8.

Enmienda del cierre (ticket 12, 17/12): lo que construir aceptó al paso, ticket a ticket (notas del
orquestador en progress.md); ninguna de estas pruebas cambia lo que afirma de otra feature.
- `crates/redes-app/src/cli_equals_app.rs` — ticket 01: solo la línea del import de `piece_labels`,
  que ahora llega por `api::inspector` porque el módulo bajó al núcleo; lo que afirma no cambia.
- `crates/redes-app/src/main.rs` — ticket 02: tres pruebas pasan de la app al núcleo con el mismo
  nombre y lo mismo que afirman, porque la función que prueban bajó al núcleo para que la CLI la use:
  `the_inspector_weighs_only_with_a_declared_density` (a `crates/redes-core/src/cantidades.rs`; gana
  una afirmación: densidad sin fuente), `the_inspector_counts_the_grid_nodes_of_the_terrain` y
  `a_flume_shows_the_function_the_design_declares_or_a_dash` (a
  `crates/redes-core/src/inspector_values.rs`; llaman a `terrain_counts(t).rows()` y
  `flume_function`).
- `crates/redes-cli/tests/objeto_ver.rs`, `crates/redes-core/src/object_card/tests.rs` y
  `crates/redes-app/src/inspector/card_parity_tests.rs` — pruebas de esta misma feature (ticket 04)
  que cambiaron con el 05: la regla «valor null ⇒ el texto empieza por —» pasa a «contiene —»
  (`assert_every_figure_sourced` y `every_figure_of_the_chain…`), porque la línea del despiece sin
  cantidad dice «descripción: — u (motivo)»; y las llamadas a `object_card` ganan el contexto
  `ctx` (carpeta de fichas y lado de la densidad).
- `crates/redes-cli/tests/objeto_ver.rs` — ticket 11: un `assert_eq!(… .is_string(), true)` pasa a
  `assert!` sin cambiar lo que afirma, para devolver `clippy::all` a su línea base de 18
  (`bool_assert_comparison`).
- `crates/redes-cli/tests/rescate.rs` — ticket 09: el comentario del módulo decía «The CLI never
  reads nor removes the rescue», que D148 enmendada (D-2 (a)) deja de ser cierto; ahora dice que
  `proyecto rescate` lo lee solo para mostrarlo. Su prueba CA-08 no cambia; las de CA-21 se añaden.
- `crates/redes-core/tests/banco.rs` — ticket 11: gana la fase `banco_densidad_en_un_punto` con
  `#[ignore]`: es nueva, a mano (arma un terreno de 5 M de puntos), como las otras fases ignoradas
  del banco; ninguna fase existente se apaga.

Enmienda de la ronda 2 de revisar (17/12, verify.md observación 3): lo que la construcción hizo y la
spec no decía, sin cambiar ningún CA.
- CA-24: `inspector-atributos` se compara sin distinguir mayúsculas (la app pinta el encabezado en
  versalitas); el resto, carácter a carácter.
- D-0: `valor` de una fila numérica es el número que muestra el `texto`, redondeado como él (no el
  del modelo con todos sus decimales); el del modelo se lee con las órdenes que lo publican.
- D-0: `elemento` (`encontrado` y lo pedido) va solo en la cabecera de un nodo; un tramo no lleva el
  campo.
- UX: la pista de `perfil` nombra ahora sus tres formas (`--colector`, `--tramos`, `--desde/--hasta`):
  su texto cambió, como pedía la sección UX; un código de `--colector` que no es tramo ni nodo se
  dice así, no «el tramo».
- UX (ronda 2): `proyecto historial --codigo` con un código que no es de ningún objeto vivo ni
  aparece en el journal sigue dando la lista vacía con `ok:true` (CA-13), con el aviso
  `W_HISTORIAL_CODIGO_DESCONOCIDO` cuya pista nombra `objeto lista`; `redes esquema` lo publica.

Tests existentes que cambian en la ronda 2 (todos de esta feature; ninguno de otra):
- `crates/redes-cli/tests/snapshots/golden_esquema__esquema.snap` — gana el aviso
  `W_HISTORIAL_CODIGO_DESCONOCIDO` (5 líneas); nada más cambia.
- `crates/redes-cli/src/terreno.rs` (prueba unitaria) — `every_number_of_the_table_has_its_option`
  pasa a `every_number_of_the_look_has_its_option`: lee los números del aspecto en vez de
  `api::terreno::rangos::LOOK_RANGES`, que deja la fachada (observación 2); afirma lo mismo.
- `crates/redes-cli/tests/objeto_ver.rs` y `crates/redes-core/tests/banco.rs` — `support_discrepancy`,
  `SUPPORT_DISCREPANCY_SOURCE` y `survey_density_at` se leen por su módulo del núcleo
  (`redes_core::validar`, `redes_core::terrain_quality`) y no por `api`, que deja de reexportarlos;
  lo que afirman no cambia. `objeto_ver.rs` gana además que la pista de `W_SIN_CERROJO` nombra
  `objeto ver`.
- `scripts/mutar.ps1` — `rescate-ilegible-como-ausente` muta solo la lectura del rescate (antes, por
  `RegexOptions` en el lugar del conteo, mutaba también la comparación y no compilaba);
  `inspector-tema-callado` y `ficha-fichas-de-tema-perdidas` se reapuntan a las variantes `_in` de las
  fichas, sin cambiar qué rompen; y 12 nuevas del arreglo.

## Fuera de alcance
- Deshacer y rehacer desde la CLI (docs/25 §2.2, ratificado el 17/12), y volver a una revisión
  anterior del journal.
- Recuperar, descartar o conservar un rescate desde la CLI: sigue siendo de la ventana.
- Lo que es presentación o estado de la ventana: cámara, Foco, **Acercar**, modos de inspección,
  capas de vista, tema, **Halo** y la preferencia de la app (D152), superficie visible u oculta,
  obras visibles, leyenda de la rampa, plegar el perfil. Van en la tabla como «presentación».
- Orden natural y tope de 60 de la búsqueda en `objeto lista` (es presentación de la lista).
- Cambiar qué entradas cuenta el «Historial» del inspector (solo pasa al núcleo tal como está).
- Latitud y longitud en el datum del proyecto dentro de `exportar geojson` (sigue en WGS 84).
- El hallazgo de la última validación y las observaciones dentro de la ficha (tienen `validar` y
  `objeto observaciones`).
- Un servidor MCP (D23) y cualquier `op` nuevo.
- A47 (salir de un rechazo `E_PROJ_CAMBIO_EN_DISCO` sin cerrar la ventana).
