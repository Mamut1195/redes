# Spec: Vista de cerca — bocas al eje, clic que elige lo que se ve, cadena horneada y halo que se apaga

Estado: aprobada (puerta 1, 16/12)
Épica: [ROADMAP](../../product/ROADMAP.md), fila 16 «VR — Vista y revisión (pedidos del 16/12)»,
tickets VR-01, VR-02, VR-03 y VR-08 de docs/18 §VR (D149, D151). Diagnóstico de partida:
`out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2 y 6; ninguno lo causó F25-06, todos pasan igual
en `main`).

## Problema
Jonnathan revisó la cadena demo de cerca en la app el 16/12 y la vista no sirve para revisar:
- **VL-111 fijada a la válvula bridada oficial se dibuja 0,50 m bajo el tubo**: el tubo pasa por
  encima de la válvula sin entrar por sus bridas. La colocación del elemento manda el `apoyo` a la
  cota solera del nodo (el fondo de la caja, tapa − 1,80 m) antes que al eje de los tubos que llegan
  a sus bocas. Además el inspector dice «dibujo: centrado en el eje dibujado de los tramos
  conectados», que es la nota de la pieza de respaldo y ya no es verdad.
- **Un clic sobre un tubo gordo y bien visible no lo selecciona**: a 2 m de VL-111 el clic sobre
  TB-112 da «Nada seleccionado». La selección mira la cuerda entre el primer y el último vértice de
  cada tramo y solo si los dos extremos quedan delante de la cámara; de cerca casi todo tramo largo
  tiene un extremo detrás. Lejos, un tramo corto queda dentro del alcance de sus pozos y el clic
  elige el pozo (CL-403 → PZ-403). Tras elegir no hay un «acercarse» a mano en la tarjeta.
- **La vitrina se ve con tubos de seis caras sin campana, espiga ni junta**: la cadena demo
  versionada no está horneada (ningún nodo ni tramo tiene pieza), así que se ven las piezas de
  respaldo. El paquete sí la hornea al empaquetar, el repo no.
- **El halo de la selección tapa lo que se mira de cerca** y no se puede apagar.

## Solución
1. **Elemento en línea: bocas al eje del tubo (D149).** Un elemento fijado cuyas conexiones se
   emparejan con tubos pone su origen a la altura que deja esas bocas en el eje dibujado de sus
   tubos (el promedio si son varias, como hoy sin apoyo). El `apoyo` solo decide la altura cuando
   ninguna conexión se empareja con un tubo. Si el elemento trae `apoyo` y la altura que pediría no
   es la que ponen las bocas en el eje, es una **discrepancia**: no se corrige ni el demo, ni el
   `apoyo` del elemento oficial, ni la cota del nodo; `validar` la informa con su valor (regla nueva
   de elementos, D-1) y el inspector la muestra. El inspector de un nodo con elemento fijado deja de
   mostrar las notas de la pieza de respaldo y dice cómo está colocado el elemento (en el eje de qué
   tramos, o sobre su apoyo) y, si la hay, la discrepancia con su valor. La misma colocación la usan
   la vista, el encuadre de revisión y las exportaciones que colocan el elemento.
2. **Clic que elige lo que se ve.** La selección por clic mide cada tramo por su recorrido
   dibujado (cada segmento de su polilínea), recortado al plano cercano como ya hace el dibujo, y
   con la misma exageración vertical que el dibujo: un tramo cuenta aunque un extremo quede detrás
   de la cámara. La tolerancia sigue en puntos de pantalla sobre el trazo. Un nodo gana a un tramo
   solo cuando el clic cae sobre lo que se dibuja del nodo; si cae sobre el trazo fuera de él, gana
   el tramo. La rejilla por celdas se conserva: el clic sigue mirando solo su celda y sigue siendo
   igual al recorrido lineal de referencia. Un clic que no elige nada deselecciona y lo que oculta el
   filtro no se elige, como hoy.
3. **«Acercar» en la tarjeta.** Con algo seleccionado, la tarjeta del inspector ofrece **Acercar**,
   que hace lo mismo que elegir el objeto en la búsqueda y que **Foco**: la vista de revisión del
   objeto. Un guion `--script` lo pulsa por su clave.
4. **Cadena de la vitrina horneada (D151, VR-03).** La cadena demo versionada se entrega horneada
   con todas las recetas (tubos con espiga, campana y junta; codos, tees, válvulas y demás piezas),
   con sus piezas junto a ella, como la del paquete. Se regenera con un paso reproducible (la cadena
   de `redes proyecto cadena` más `redes biblioteca hornear` de cada receta, sin `.blend`). Hornear
   es presentación: ningún vértice, cota ni estado de revisión cambia; el journal solo gana las
   entradas del horneado. Lo que una receta no puede hornear por falta de un dato sigue con su
   respaldo y su aviso (D16), sin rellenar nada. Versionado y guardia sin Blender: D-3.
5. **Botón para apagar el halo (VR-08).** En la cinta, pestaña Vista, un botón **Halo** enciende y
   apaga el halo de la selección. Apagado, la selección sigue marcada con su anillo, su color de
   selección y su rótulo; la luz cálida que cuelga del halo se apaga con él (D-4). La app lo
   recuerda entre sesiones (D-2) y `--sin-halo` lo apaga al arrancar para `--snap`, `--video` y
   `--script`. No se guarda en el `.redes` ni pasa por el canal de `Comando`.

## Historias de usuario
1. Como ingeniero revisor, quiero ver la válvula fijada con el tubo entrando por sus bridas, y que
   me digan si su apoyo no cuadra con el eje, para revisar la pieza real sin que la app corrija nada.
2. Como revisor, quiero que un clic sobre el tubo que veo lo seleccione, de cerca o de lejos, y
   acercarme a él con un botón, para no tener que buscarlo por código.
3. Como quien enseña Redes, quiero que la cadena demo se vea con las piezas horneadas, para que la
   vitrina muestre lo que Redes promete (campana, espiga, junta).
4. Como revisor, quiero apagar el halo cuando miro de cerca y que la app lo recuerde, para ver la
   pieza sin el resplandor encima.
5. Como agente, quiero pedir el halo apagado y el «Acercar» en una captura sin ventana, para dejar
   evidencia de la vista de cerca con el binario.

## Criterios de aceptación
Salvo que se diga otra cosa, «VL-111 fijada» es una copia de la cadena demo con
`redes biblioteca fijar --elemento oficial/valvulas/valvula-bridada@1.0 --codigo VL-111` sobre la
capa oficial del repo (en el diagnóstico: cota solera 3 020,15 m, bocas a z = 0,10 m del origen,
`apoyo` [0, 0, 0], eje de TB-111/TB-112 en el nodo 3 020,75 m).

**VR-01 · bocas al eje (D149)**
- CA-01 DADO un nodo con elemento fijado cuyas dos conexiones se emparejan con sus tubos, con
  `apoyo` y con la solera del nodo 0,6 m bajo el eje dibujado de los tubos CUANDO se coloca el
  elemento ENTONCES la altura de su origen más la z de cada boca queda en el eje de su tubo ± 1 mm,
  las anclas de cada boca y la del apoyo conservan sus nombres, y ningún vértice ni cota del
  proyecto cambia.
- CA-02 DADO un elemento con `apoyo` y ninguna conexión emparejada con un tubo CUANDO se coloca
  ENTONCES su origen va a la solera del nodo menos la z del apoyo (como hoy); y DADO uno sin `apoyo`
  ni tubos emparejados ENTONCES va a la solera del nodo.
- CA-03 DADO VL-111 fijada CUANDO se corre `redes validar` ENTONCES el informe trae un hallazgo de
  la regla de apoyo del elemento (D-1) de severidad aviso sobre VL-111 con `medido` 0,50 m (± 1 mm),
  el `umbral` con su fuente, la unidad «m» y un mensaje que dice que no se corrige; un nodo cuyo
  apoyo coincide con el eje cuenta como «cumple»; `validar` sin `--guardar` no cambia el `.redes`;
  `ok:true` aunque haya hallazgos (D6).
- CA-04 DADO VL-111 fijada abierta en la app con `--seleccion VL-111 --tree` ENTONCES ninguna nota
  de dibujo del inspector dice «centrado en el eje dibujado de los tramos conectados»; una nota dice
  que las bocas van en el eje de TB-111 y TB-112 y otra da la discrepancia del apoyo con su valor en
  m; y con VL-110 (sin elemento fijado) las notas de la pieza de respaldo siguen como hoy. Captura
  `--snap` de cada caso.
- CA-05 DADO VL-111 fijada CUANDO se captura `--snap --scene validar --objeto VL-111 --sin-terreno
  --distancia 2.5` ENTONCES TB-111 y TB-112 entran por las bridas de la válvula (captura aprobada
  por Jonnathan) y una prueba de la escena comprueba que el extremo dibujado de cada tubo coincide
  con su boca ± 1 mm en altura; la colocación de piezas que comparten las exportaciones con la
  vista da para VL-111 la misma altura ± 1 mm.

**VR-02 · clic que elige lo que se ve, con «Acercar»**
- CA-06 DADO la cadena demo con `--scene validar --objeto VL-111 --distancia 2.5 --azimut 200
  --elevacion 30` CUANDO un guion `--script` hace clic sobre el trazo dibujado de TB-112 (el punto
  lo da la prueba proyectando un punto de TB-112 a 1 m de VL-111; en el diagnóstico, cerca de
  (476, 529)) ENTONCES `--tree` da `inspector-codigo` = `TB-112` (hoy: «Nada seleccionado»).
- CA-07 DADO un tramo en L cuya esquina se aparta de su cuerda más que la tolerancia CUANDO se hace
  clic sobre la esquina dibujada ENTONCES se elige ese tramo; y en la cadena, un clic sobre un
  vértice de TB-101 alejado de su cuerda lo elige.
- CA-08 DADO un proyecto de prueba con un tramo DN 110 visto a 200 m CUANDO se hace clic a ≤ 10 pt
  de su trazo dibujado ENTONCES se elige; y a 20 pt, no.
- CA-09 DADO la cadena demo en `--scene iso` CUANDO se hace clic sobre el medio del trazo de CL-403
  ENTONCES se elige CL-403, no PZ-403; y un clic sobre la marca dibujada de PZ-403 sigue eligiendo
  PZ-403. Un clic que no toca nada deselecciona, y un objeto que oculta el filtro no se elige.
- CA-10 DADO la cadena demo con `--exageracion 5` CUANDO se hace clic sobre el trazo dibujado de un
  tramo con desnivel ENTONCES se elige ese tramo (la selección usa la misma exageración que el
  dibujo).
- CA-11 DADO TB-112 elegido con el clic de CA-06 CUANDO el guion pulsa **Acercar** en la tarjeta
  ENTONCES la cámara (azimut, elevación, distancia y objetivo de la barra de estado) es la misma que
  con `--seleccion TB-112` y que eligiendo TB-112 en la búsqueda; sin selección la tarjeta no
  muestra **Acercar**; y un objeto sin nada que encuadrar da el aviso de hoy («no hay nada que
  encuadrar»). Captura `--snap` de la tarjeta con el botón.
- CA-12 DADO la red sintética de 20 000 tramos del banco de la escena CUANDO se arma la rejilla
  encuadrada y de cerca ENTONCES cada clic de la malla de prueba elige lo mismo que el recorrido
  lineal nuevo, un clic encuadrado mira menos del 10 % de los candidatos y uno de cerca menos de
  50; el tiempo de armar la rejilla con 20 000 tramos se mide antes y después en release y queda en
  docs/21.

**VR-03 · cadena de la vitrina horneada (D151)**
- CA-13 DADO la cadena demo versionada y una carpeta temporal sin Blender en el `PATH` CUANDO se
  copia la cadena con sus piezas y se corre `redes biblioteca hornear` con cada receta ENTONCES cada
  orden da `ok:true` sirviendo todo de la caché, y el `.redes` y sus piezas quedan idénticos byte a
  byte (la cadena versionada está al día con las recetas: D-3).
- CA-14 DADO la cadena demo versionada CUANDO se abre con `redes proyecto info` y con la app (sin
  Blender) ENTONCES abre (`ok:true`, salida 0), cada tramo tiene su pieza horneada y cada nodo con
  receta la suya o figura como no horneado con `W_PARAMETRO_FALTANTE` y su motivo, sin rellenar
  ningún dato.
- CA-15 DADO la cadena demo versionada y la de `redes proyecto cadena` sin hornear CUANDO se
  comparan con `redes proyecto diff`, `redes validar` y `redes proyecto info` ENTONCES no hay cambios
  de diseño, los hallazgos de `validar` son los mismos, el estado de revisión de cada objeto es el
  mismo y el journal solo difiere en las entradas del horneado; en `cantidades`, las filas de diseño
  son las mismas y las nuevas son las del despiece de cada pieza, cada una con su fuente.
- CA-16 DADO la cadena demo versionada CUANDO se captura `--snap --scene validar --objeto TB-111
  --sin-terreno --distancia 1.5` ENTONCES se ven la campana y la espiga de la unión de TB-111 (captura
  aprobada por Jonnathan), y una prueba de la escena comprueba que los tubos de VL-110 se dibujan con
  su segmento horneado y no con el tubo de respaldo. La junta se dibuja solo si un catálogo declara su
  material (D16); la cadena demo no lo declara, así que no se exige aquí. (Enmienda del orquestador
  durante construir, 16/12: a 2,5 m de VL-110 no cae ninguna unión en el cuadro; ticket 02.)

**VR-08 · halo de la selección**
- CA-17 DADO TB-112 seleccionado en la app CUANDO un guion pulsa la pestaña Vista y el botón
  **Halo** ENTONCES `--tree` ya no tiene el halo de la selección y sigue teniendo el anillo, el
  color de selección y el rótulo; la luz cálida de la selección se apaga; volver a pulsarlo lo
  devuelve. Capturas `--snap` con y sin halo, de cerca (VL-111 a 2,5 m).
- CA-18 DADO cualquier escena CUANDO se arranca con `--sin-halo` (con `--snap`, `--video` o
  `--script`) ENTONCES la selección sale sin halo desde el primer cuadro; y `--snap`, `--video` y
  `--script` no leen ni escriben la preferencia guardada (dos capturas con la misma orden dan lo
  mismo sea cual sea la preferencia).
- CA-19 DADO la app con su carpeta de preferencias en una carpeta temporal CUANDO se apaga el halo,
  se cierra y se vuelve a abrir ENTONCES arranca sin halo; con el archivo de preferencias ausente,
  vacío o ilegible arranca con halo y, si estaba ilegible, la barra de estado lo dice sin cortar la
  app; apagar el halo no cambia el `.redes`, su revisión ni su journal.

## Decisiones
- **D149** (decidida por Jonnathan el 16/12): bocas al eje del tubo dibujado; el `apoyo` que no
  coincide es discrepancia y no se corrige; no se toca el demo ni el `apoyo` de la válvula oficial.
- **D151** (decidida por Jonnathan el 16/12): la vitrina se ve con la cadena horneada (VR-03 primero);
  las mejoras de los respaldos para redes sin hornear son VR-04, VR-05 y VR-07, fuera de este cambio.
- **D23** (paridad): la vista y la cámara son presentación («no aplica» en la auditoría de paridad
  del 15/12, filas 10, 16 y 53), pero todo lo nuevo de este cambio se puede pedir sin ventana:
  la discrepancia del apoyo sale en `redes validar` (y por tanto la ve un agente), el halo con
  `--sin-halo` o pulsando su botón en un guion, y «Acercar» pulsando su botón en un guion o con
  `--seleccion`, que ya pone la vista de revisión.
- Claves estables para guiones (contrato de `--script` y `--tree`): `btn-acercar` en la tarjeta del
  inspector y `cinta-halo` en la pestaña Vista; el halo conserva su clave actual y el anillo la suya.
- Sin `op` nuevo: nada de este cambio es un `Comando`, salvo el horneado de la cadena, que usa el
  `op` existente de las piezas horneadas por la CLI (D16, D64).
- Elegir es presentación: la selección no cambia el proyecto. La tolerancia sigue en 14 pt para un
  tramo y 18 pt para un nodo (F14-07); lo que cambia es contra qué se mide.
- Nada se calcula ni se corrige (D4): la altura del elemento sale de las cotas dibujadas de sus
  tubos y de la posición de sus bocas en el elemento fijado; la discrepancia es la diferencia entre
  dos alturas que ya existen.

## Calidad
- ARQ: toca en el núcleo `library_placement` (altura del origen del elemento), `validar` (una regla
  más de elementos, junto a las de conexión y parámetros), las notas de dibujo que publica la
  fachada para el inspector, y `seleccion` (candidatos por segmento recortado al plano cercano, con
  la exageración), que sigue sin E/S; en la app, el inspector, la tarjeta, la cinta, el halo de la
  selección y la lectura y escritura de la preferencia (E/S en el borde de la app, nunca en el
  núcleo). Reglas: `fachada-unica` (lo nuevo que usan la app y la CLI se reexporta en `api`),
  `io-por-puertos` (el núcleo no lee la preferencia ni el entorno; la app le pasa lo que necesita),
  `canal-unico-de-cambios` (la preferencia y la selección no son cambios del proyecto; el horneado
  va por la CLI como hoy), `capas-sin-ciclos` (sin aristas nuevas hacia arriba: la selección ya
  depende de la cámara de `view`), `claves-de-familia-en-tabla` sin tocar. Ninguna regla se rompe;
  no pide ADR.
- SEG: entradas nuevas: el archivo de preferencias de la app (se lee con tamaño acotado y forma
  cerrada; lo que no se entiende se ignora y arranca con los valores por omisión; nunca guarda
  rutas ni datos del proyecto) y la opción `--sin-halo`. El horneado de la cadena usa solo recetas
  de la oficial (D138) y no se ejecuta en la app (D16). El clic no lee entradas externas.
- DAT: no cambia el esquema `.redes` ni el journal. La cadena demo versionada cambia de contenido
  (piezas apuntadas y entradas del horneado en su journal) y gana su carpeta de piezas horneadas
  (`.glb` y despiece, sin `.blend`); su tamaño en el repo se mide y va a docs/21 (sin verificar
  hoy; como referencia, los 80 `.glb` versionados del repo pesan 3,1 MB). Invariante: hornear no
  cambia ni un vértice, cota, dato ni estado de revisión (CA-15). La preferencia vive fuera del
  `.redes` (D142: lo que es del usuario no va en el proyecto).
- REN: el clic no puede volverse caro con redes grandes: la rejilla se arma una vez por cámara al
  primer clic (como hoy) y cada clic mira solo su celda; con 20 000 tramos se conservan las cotas
  de candidatos examinados de docs/21 (< 10 % encuadrada, < 50 de cerca; CA-12). Pasar de cuerda a
  segmentos multiplica los candidatos por los vértices de cada tramo: el tiempo de armar la rejilla
  con 20 000 tramos se mide antes y después (sin verificar hoy) y va a docs/21. La cadena horneada
  dibuja más mallas: el tiempo de abrirla y de un cuadro en la vista GPU se mide antes y después
  (sin verificar hoy) y va a docs/21. La altura del elemento no añade trabajo por cuadro.
- FIA: un elemento con bocas a alturas que no coinciden con ejes distintos se coloca en el
  promedio, como hoy, sin fallar; un elemento sin tubos emparejados cae al apoyo o a la solera
  (CA-02); una preferencia ilegible no corta la app (CA-19); una receta que no puede hornear un
  objeto deja su respaldo y su aviso (CA-14). Un clic fuera del lienzo o con NaN no elige nada,
  como hoy.
- PRU: un test por CA-NN que lo nombra. Núcleo: colocación (CA-01, CA-02), regla de `validar`
  (CA-03), selección por segmento, recorte, exageración y desempate con su lineal de referencia
  (CA-07…CA-10, CA-12) y la escena (CA-05, CA-16). CLI con el binario real: `validar` (CA-03),
  cadena versionada al día sin Blender (CA-13), apertura y comparación (CA-14, CA-15). App con
  guiones `--script` y `--tree` (CA-04, CA-06, CA-09, CA-11, CA-17…CA-19) y capturas `--snap`.
  Mutaciones `-Solo` del código tocado con 0 sobrevivientes (entre ellas: volver a la cuerda,
  exigir los dos extremos delante, ignorar la exageración, dar prioridad al apoyo).
- ING: ningún número nuevo sin fuente. La discrepancia del apoyo se informa con `medido`, `umbral`
  con su fuente y unidad (D6), nunca se corrige; ni el demo ni la válvula oficial se tocan (D149).
  El horneado no rellena parámetros (D16): lo que falta sale como aviso y se dibuja el respaldo.
- UX: estados que el cambio toca, cada uno con su captura `--snap` (zona sensible `redes-app/src/`):
  inspector de un elemento fijado en el eje, con discrepancia y sin ella, y el de respaldo (CA-04);
  tarjeta con **Acercar** y sin selección (CA-11); selección con y sin halo, de cerca (CA-17);
  preferencia ilegible en la barra de estado (CA-19); la vitrina horneada de cerca (CA-16) y VL-111
  con el tubo en sus bridas (CA-05). El botón **Halo** dice su estado (encendido o apagado) y se
  alcanza con teclado como los demás de la cinta.

## Pruebas
Punto de entrada principal: la app sin ventana con guiones `--script`, `--tree` y `--snap` sobre una
copia de la cadena demo (VL-111 fijada con el binario real), como las pruebas de la app de F25-06.
El núcleo prueba la colocación, la regla de `validar`, la selección (con el banco de 20 000 tramos)
y la escena. La CLI prueba `validar`, la cadena versionada al día con la caché sin Blender y la
comparación con la cadena sin hornear. Las cifras de rendimiento van a docs/21 con su orden para
reproducirlas. Todo corre en `check`.

## Demo
Prueba de feature que se graba (feature `vista-de-cerca`, guion de la app con `--video`): la cadena
horneada de cerca en VL-110 (campana, espiga y junta); VL-111 fijada con el tubo en sus bridas y la
nota de discrepancia en el inspector; un clic sobre TB-112 a 2,5 m que lo elige y **Acercar**; un
clic sobre CL-403 en isométrica; y el halo apagado y encendido desde la cinta · recorre: CA-04,
CA-05, CA-06, CA-09, CA-11, CA-16, CA-17.

## Tests existentes que cambian
- `crates/redes-core/src/library_placement/tests.rs` — `the_support_goes_to_the_invert_and_names_its_anchor`
  coloca un elemento con apoyo y una conexión emparejada: con D149 el apoyo ya no decide; la prueba
  pasa a un elemento sin tubos emparejados (y el caso con tubo va a una prueba nueva) (CA-01, CA-02).
- `crates/redes-core/src/seleccion.rs` — sus pruebas comparan la rejilla con `elegir_lineal`, que
  pasa a medir por segmentos recortados con la exageración; se conserva la comparación y cambian solo
  los datos de la cámara que necesite (CA-07, CA-10, CA-12).
- `crates/redes-core/tests/escena.rs` — `la_rejilla_elige_como_el_recorrido_lineal_mirando_poco`:
  el número de candidatos pasa a contar segmentos; se conservan la igualdad con el lineal y las
  cotas de examinados (CA-12).
- `scripts/mutar.ps1` — las mutaciones de la altura del elemento y de los candidatos de la selección
  se reapuntan al código nuevo (CA-01, CA-07); el archivo conserva su BOM UTF-8.

## Fuera de alcance
- VR-04 (tubo de respaldo de primer plano en la GPU), VR-05 (respaldo de accesorio con bocas), VR-06
  (válvula en un quiebre sin codo, D150), VR-07 (reja de respaldo en su canal), VR-09 (perfil en
  otra ventana) y VR-10 (intersecciones entre perfiles).
- F24-12 (de lejos el tubo es una línea finísima) y F24-13 (campanas en simple).
- Corregir el demo, la cota solera de las válvulas o el `apoyo` de la válvula oficial (D149).
- Menú contextual tras el clic, selección múltiple o por arrastre.
- Una cuarta causa del clic que solo aparezca en la ventana real con escala distinta de 2 (duda 4
  del diagnóstico): si aparece, es un bug aparte.
- Cambiar cómo `scripts/empaquetar.ps1` hornea la cadena del paquete (puede reutilizar la
  versionada más adelante).
- Que la cadena demo versionada traiga elementos fijados.

## Decisiones tomadas en la puerta 1
Decididas por el usuario el 16/12 (acepta las recomendaciones): D-1 (a), D-2 (a), D-3 (a), D-4 (a).
- **D-1 · Umbral de la discrepancia apoyo–eje.** D149 dice que es discrepancia; no dice desde
  cuánto. Opciones: (a) regla nueva de `validar` sobre elementos fijados, aviso, con umbral del
  usuario como las demás (`--reglas`, guardable en el proyecto, D6) y por omisión 0,01 m, anotado
  como referencia de dibujo y no como norma; (b) umbral fijo de 1 mm, sin `--reglas`; (c) sin regla
  en `validar`: solo la nota del inspector. **Recomendación: (a)**: es el camino de D6, la ve un
  agente por la CLI (D23) y un centímetro no se distingue en el dibujo. CA-03 está escrito para (a).
- **D-2 · Dónde se recuerda el halo.** La app no guarda hoy ninguna preferencia (la de D142 para la
  capa oficial es de F25-14, sin hacer). Opciones: (a) un archivo de preferencias de la app en la
  carpeta del usuario de Redes (junto a la capa de usuario de D142, con una variable `REDES_*` para
  moverla en pruebas), primera preferencia de la app, que `--snap`, `--video` y `--script` no leen
  ni escriben; (b) no recordarlo: solo dura la sesión y `--sin-halo` (no cumple «recordado entre
  sesiones» de VR-08); (c) guardarlo en el `.redes` (contra D142: es del usuario, no del proyecto).
  **Recomendación: (a)**. CA-18 y CA-19 están escritos para (a).
- **D-3 · La cadena horneada se versiona y cómo se guarda al día.** Hornear exige Blender 5.1 y el
  CI no lo instala (D16). Opciones: (a) versionar la cadena horneada y sus piezas (`.glb` y despiece,
  sin `.blend`) junto a ella; se regenera en local con Blender con el mismo paso que el paquete, y
  `check` lleva una prueba sin Blender que hornea desde la caché (CA-13): si una receta cambia sin
  rehornear la cadena, `check` falla (como el piloto, AGENTS.md); (b) versionarla sin la guardia:
  puede quedar vieja sin que nadie se entere; (c) no versionarla: solo el paquete la trae horneada y
  la vitrina del repo sigue cruda (no cumple D151 para el repo). **Recomendación: (a)**. CA-13 está
  escrito para (a).
- **D-4 · ¿Apagar el halo apaga también la luz cálida de la selección?** La luz cuelga del halo.
  Opciones: (a) sí, se apagan juntos y quedan el anillo, el color de selección y el rótulo; (b) se
  apaga solo el degradado y la luz sigue. **Recomendación: (a)**: lo que molesta de cerca es el
  resplandor entero, y es lo que ya hace la app sin halo en pantalla. CA-17 está escrito para (a).
