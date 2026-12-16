# Spec: Cambiar el elemento o la versión de un nodo

Estado: aprobada (puerta 1, 15/12)
Épica: [ROADMAP](../../product/ROADMAP.md), fila 10 «F25 Biblioteca jerárquica», ticket F25-06
(D136; docs/28 §6.3, §11 y §14).

## Problema
Desde F25-05 un nodo del plan dice qué elemento de la biblioteca usa y el proyecto lo fija: capa,
versión exacta, huella de cada nivel y copia de sus archivos. Pero una vez fijado no hay forma de
cambiarlo:
- Si la biblioteca publica `@1.1` de la válvula que usa VL-111, el revisor no puede pasarla a la
  versión nueva sin pedir otra entrega al proyectista; reimportar el plan tampoco sirve (D136 lo
  descarta y hoy reimportar no trae el `elemento`).
- Si alguien altera los bytes de una versión ya publicada, el proyecto sigue con su copia, pero nadie
  se entera: `W_ELEMENTO_ALTERADO` está en docs/28 y en D130 y no existe en el código.
- El único `op` que da una pieza a un nodo es `asignar_modelo` (`redes biblioteca aplicar` y el
  selector «Modelos de la biblioteca» de la app), que trabaja con la lista plana del
  `biblioteca.json` del proyecto y no conoce capas, versiones ni huellas. D136 decide que
  `asignar_elemento` lo reemplaza, con la misma cantidad de `op`.

## Solución
1. **El `op` `asignar_elemento` reemplaza a `asignar_modelo`** en la lista cerrada de `Comando` y en
   la tabla que publica `redes esquema`: la lista sigue con el mismo número de `op` (D136). Pide un
   elemento por referencia (`[capa/]familia/nombre@MAYOR.MENOR`, versión exacta) y los nodos que lo
   reciben, por código o por familia (y subtipo), nunca las dos cosas. Va por el canal único con las
   capas que le da quien llama (la CLI o la app; el núcleo no lee el entorno): resuelve el árbol con
   la misma resolución de F25-04, pasa cada elemento por su validación, lo fija en el proyecto como
   F25-05 (árbol con capa, versión y huella; copia al guardar) y escribe en cada nodo la referencia
   completa. Los parámetros y la fuente que el nodo ya tenía se conservan y se comprueban contra el
   elemento nuevo. Todo o nada: si un nodo no puede recibirlo, ninguno cambia.
2. **Una entrada del journal con la huella.** La entrada guarda el `op` con la referencia completa
   (con la capa que ganó) y la huella BLAKE3 del manifiesto del elemento fijado, y los códigos
   canónicos cuando se pidió por código. Esa misma entrada, copiada a un lote, vuelve a fijar
   exactamente lo mismo; si la biblioteca ya no trae esa huella, el lote se rechaza sin cambiar nada.
3. **`redes biblioteca fijar --elemento <ref> (--codigo C… | --familia F [--subtipo S])`**, sobre
   `redes.envelope/1`, con `--sin-oficial` y `--dry-run` como las demás órdenes que escriben. El
   sobre dice cuántos nodos cambiaron, cuáles (por código), la referencia completa fijada, su huella
   y los avisos de las capas. El `op` entra también en `redes aplicar --comandos` (lote todo o nada).
4. **La app por `State::apply`.** La sección «Elemento» del inspector gana un selector con los
   elementos de las capas encendidas de la misma familia que el nodo, cada uno con sus versiones; el
   actual va marcado. Elegir uno aplica `asignar_elemento` por la sesión, como la CLI, y `Ctrl Z` lo
   deshace. La app arma las capas como la CLI (mismas variables y la oficial junto al programa).
   Reemplaza al selector «Modelos de la biblioteca».
5. **Deshacer devuelve el proyecto entero.** Deshacer un `asignar_elemento` devuelve el nodo a su
   referencia anterior, quita del proyecto el árbol que ya no usa ningún nodo y la entrada del
   journal; rehacer lo vuelve a poner. Un árbol fijado que tras el cambio no usa ningún nodo sale del
   proyecto en el mismo paso.
6. **`W_ELEMENTO_ALTERADO`.** Cuando una orden de la CLI abre un proyecto con elementos fijados y
   tiene las capas, compara la huella de cada elemento del árbol fijado con la que la capa trae para
   la misma referencia (del índice, sin abrir manifiestos). Si difiere, avisa `W_ELEMENTO_ALTERADO`
   con la referencia, los nodos y las dos huellas, y el proyecto sigue con su copia: nada se
   reescribe. Dónde más se comprueba lo decide D-1 abajo.
7. **Lo que deja de existir con `asignar_modelo`** se decide en D-2 (la orden `biblioteca aplicar`, el
   selector de modelos y los datos con fuente `modelo:<id>`) y D-3 (los `.redes` con ese `op` en su
   journal).

## Historias de usuario
1. Como ingeniero revisor, quiero pasar una válvula a la versión nueva de la biblioteca y dejarlo
   escrito en el journal, para corregir el dibujo y el conteo sin pedir otra entrega al proyectista.
2. Como revisor, quiero deshacer ese cambio en la app como cualquier otro, para probar una versión y
   volver atrás sin miedo.
3. Como agente, quiero fijar elementos por lote con `redes aplicar --comandos`, para repetir en otro
   proyecto lo que el revisor decidió en uno.
4. Como responsable de un proyecto aprobado, quiero que publicar una versión nueva no cambie mi
   proyecto y que me avisen si alguien alteró una versión que ya usé, para que lo aprobado siga
   siendo lo que se aprobó.

## Criterios de aceptación
- CA-01 DADO un proyecto guardado cuyo nodo VL-111 tiene fijado `oficial/valvulas/compuerta-bridada@1.0`
  con parámetros y fuente, y la capa oficial con `@1.0` y `@1.1` CUANDO se corre `redes biblioteca
  fijar --elemento oficial/valvulas/compuerta-bridada@1.1 --codigo VL-111` ENTONCES el sobre es
  `ok:true` con un nodo cambiado (VL-111), la referencia completa y la huella de `@1.1`; el nodo
  guarda `@1.1` con los mismos parámetros y fuente; el proyecto guarda el árbol de `@1.1` con capa,
  versión y huella de cada nivel y su copia queda junto al `.redes`; la revisión sube en uno; y el
  journal tiene una sola entrada nueva `asignar_elemento` con la referencia completa, la huella y el
  código VL-111.
- CA-02 DADO el proyecto de CA-01 abierto en la app CUANDO se elige `@1.1` en el selector «Elemento»
  de VL-111 y luego se pulsa `Ctrl Z` ENTONCES tras elegir el proyecto queda igual que con la CLI de
  CA-01 (misma entrada del journal salvo fecha y usuario), y tras deshacer VL-111 vuelve a `@1.0`, el
  árbol de `@1.1` y la entrada del journal desaparecen y guardar da el mismo `.redes` que antes de
  elegir; `Ctrl Y` vuelve a `@1.1`.
- CA-03 DADO un proyecto que fijó `oficial/valvulas/compuerta-bridada@1.0` CUANDO se publica `@1.1`
  en la capa y no se fija ENTONCES al abrirlo sigue en `@1.0`, `redes cantidades` da la misma lista
  de materiales byte a byte y `redes proyecto diff` contra la copia anterior no ve cambios.
- CA-04 DADO un lote `redes.comandos/1` con un `asignar_elemento` igual al de CA-01 CUANDO se corre
  `redes aplicar --comandos` ENTONCES el proyecto queda como en CA-01; y DADO un lote cuyo primer
  comando es ese y el segundo falla CUANDO se aplica ENTONCES `ok:false`, el fallo nombra el segundo
  comando y el `.redes` no cambia (todo o nada).
- CA-05 DADO la entrada del journal de CA-01 copiada a un lote CUANDO se aplica a otro proyecto con la
  misma capa ENTONCES fija la misma referencia y la misma huella; y DADO que en la capa los bytes de
  esa versión cambiaron CUANDO se aplica el lote ENTONCES `ok:false`, salida ≠ 0, el mensaje da las dos
  huellas y el proyecto no cambia.
- CA-06 DADO un proyecto con tres nodos de la familia `agua.valvula` CUANDO se corre `fijar --familia
  agua.valvula` con una referencia válida ENTONCES los tres quedan con ella, el sobre da tres nodos
  cambiados, el árbol se resuelve una sola vez y el journal guarda una entrada por familia, sin lista
  de códigos.
- CA-07 DADO cada una de estas peticiones: referencia mal formada; elemento o versión que no está en
  ninguna capa encendida; versión `@MAYOR` sin menor; elemento que no pasa `biblioteca validar`;
  parámetros del nodo fuera de lo que declara el elemento nuevo; elemento cuya `familia_redes` no es la
  del nodo CUANDO se corre `fijar` ENTONCES `ok:false`, salida ≠ 0, un código de la tabla con el
  elemento o el nodo en el mensaje, y el `.redes`, su carpeta de copias y su journal quedan
  idénticos.
- CA-08 DADO cada una de estas peticiones: un código que no existe; una familia sin nodos; código y
  familia a la vez; ni código ni familia CUANDO se corre `fijar` ENTONCES `ok:false`, salida ≠ 0 y el
  proyecto intacto; con varios códigos y uno inexistente, ninguno cambia.
- CA-09 DADO la misma `valvulas/compuerta-bridada@1.1` en la capa usuario y en la oficial CUANDO se fija
  sin capa ENTONCES gana la de usuario, el sobre trae `W_ELEMENTO_SOMBREADO` y el nodo y el journal
  guardan `usuario/valvulas/compuerta-bridada@1.1` con su huella.
- CA-10 DADO un proyecto que fijó `@1.0` con huella X y una capa donde los bytes de `@1.0` se alteraron
  CUANDO una orden de la CLI que abre el proyecto con las capas lo abre ENTONCES el sobre trae
  `W_ELEMENTO_ALTERADO` con la referencia, VL-111 y las huellas X y la nueva; el proyecto sigue con su
  copia, se dibuja y se cuenta igual, y ningún archivo del proyecto cambia.
- CA-11 DADO un nodo que ya tiene fijada la referencia pedida CUANDO se corre `fijar` con ella ENTONCES
  `ok:true` con cero nodos cambiados, la revisión no sube y el journal no gana entrada.
- CA-12 DADO que VL-111 y VL-112 tienen fijado `@1.0` CUANDO se pasa solo VL-111 a `@1.1` ENTONCES el
  árbol de `@1.0` sigue en el proyecto; y CUANDO luego se pasa VL-112 ENTONCES el árbol de `@1.0` y su
  copia salen del proyecto al guardar.
- CA-13 DADO el proyecto de CA-01 guardado CUANDO se copia a otra carpeta y se abre sin ninguna capa
  (CLI con `--sin-oficial` y sin variables de capas, y la app) ENTONCES VL-111 se dibuja con la copia de
  `@1.1` y `cantidades` da lo mismo que en la carpeta original.
- CA-14 DADO el proyecto de CA-01 CUANDO se corre `fijar` con `--dry-run` ENTONCES el sobre es el mismo
  que sin `--dry-run` con `guardado: false`, y ningún archivo del proyecto cambia.
- CA-15 DADO el binario CUANDO se corre `redes esquema` ENTONCES publica el `op` `asignar_elemento` con
  sus campos y su descripción, no publica `asignar_modelo`, la lista de `op` tiene el mismo número de
  entradas que antes del cambio, publica la orden `biblioteca fijar` y el aviso `W_ELEMENTO_ALTERADO`, y las descripciones de
  `E_BIB_REFERENCIA` y `E_BIB_VERSION_PUBLICADA` nombran `fijar` (puerta 2).
- CA-16 DADO la app con un nodo seleccionado CUANDO se abre la sección «Elemento» ENTONCES: con capas,
  el selector lista los elementos de la familia del nodo con sus versiones y marca el actual; sin
  ninguna capa encendida, dice «No hay bibliotecas encendidas» con la pista de dónde se configuran;
  y si el cambio se rechaza, la barra de estado da el mensaje del error y el proyecto no cambia. Cada
  estado tiene su captura `--snap`.
- CA-17 DADO las propiedades `guardar-abrir-identidad` y `comando-fallido-intacto` CUANDO corren con
  casos de `asignar_elemento` (por código, por familia, rechazados) ENTONCES se cumplen.
- CA-18 DADO D-2 (a) CUANDO se corre `redes biblioteca aplicar` ENTONCES
  `ok:false`, salida ≠ 0 y la pista nombra `redes biblioteca fijar`; y DADO un `.glb` propio con
  despiece importado con `biblioteca importar --glb … --capa usuario` CUANDO se fija en un nodo y se
  corre `cantidades` ENTONCES el nodo cuenta las filas de su despiece con su fuente, como contaba con
  `biblioteca aplicar`.
- CA-19 DADO D-3 (a) CUANDO se abre un `.redes` de la versión anterior del
  esquema (con o sin `asignar_modelo` en su journal) ENTONCES `E_PROJ_SCHEMA` (salida 4) dice qué
  versión trae, cuál abre Redes y que se regenera reimportando la entrega; los `.redes` versionados
  del repo abren en la versión nueva.

## Decisiones
- **D136** (decidida por Jonnathan el 10/12) es la decisión que AGENTS.md exige para el `op`: el `op`
  nuevo `asignar_elemento` reemplaza a `asignar_modelo`, misma cantidad de `op`; va por
  `aplicar_con` con sus `Fuentes` (con las capas que da quien llama, la variante de F25-05); una
  entrada del journal con la huella; en la CLI, `redes biblioteca fijar`. Se descarta cambiarlo
  reimportando el plan.
- Forma del `op` (contrato, lo publica `redes esquema`):

  | Campo | Requerido | Qué es |
  |---|---|---|
  | `elemento` | sí | referencia `[capa/]familia/nombre@MAYOR.MENOR`; en el journal, la completa con la capa que ganó |
  | `codigos` | no | lista de códigos; en el journal, los canónicos |
  | `familia` | no | familia Redes de los nodos; excluye `codigos` |
  | `subtipo` | no | solo con `familia` |
  | `huella` | no | BLAKE3 del manifiesto del elemento; la escribe el canal en el journal; si la trae la petición y no coincide, se rechaza |

  Sin campo de parámetros: el nodo conserva los suyos (los del plan, con su fuente). Darle
  parámetros nuevos a un nodo queda fuera.
- Decisiones menores de esta spec (se apuntan en docs/28 como «Lo que fija F25-06»): la versión va
  exacta, como en el plan; un elemento no encontrado o rechazado **rechaza el `Comando`** (es un acto
  explícito), a diferencia de la importación, que avisa y dibuja el respaldo; la petición que no
  cambia nada no entra en el journal (CA-11); el campo `pedida` del nodo pasa a ser la referencia que
  pidió `fijar`; un árbol que ningún nodo usa sale del proyecto en el mismo paso (CA-12); la familia
  del elemento debe ser la del nodo cuando el elemento la declara.
- Sin capas encendidas, `fijar` solo acepta una referencia con capa que el proyecto ya tiene fijada
  (como F25-05), para que el journal y los lotes se apliquen sin bibliotecas.
- Es presentación y conteo, no diseño: ningún vértice ni dato del diseño se mueve (D46 P1); la
  colocación y las anclas las da `library_placement` como en F25-05. Sin cálculo, sin norma
  incrustada (D40), sin precios (D3).
- Un `.redes` lo escribe un solo escritor (D147): `fijar` toma el cerrojo como las demás órdenes que
  guardan y escribe las copias en el mismo guardado atómico.

## Calidad
- ARQ: toca `base` (la lista cerrada `Comando` y `COMMAND_SPECS`), `session` (el `op` sale de la
  rama de presentación y va con las capas, como la importación del plan), `library_pin` (fijar a
  petición, no solo lo que pide el plan), `undo` (el paso guarda también los árboles fijados),
  `project_io` (copias de los árboles que quedan, versión del esquema según D-3), la CLI (orden
  `biblioteca fijar`, retiro según D-2) y la app (selector del inspector). Reglas: `canal-unico-de-cambios`
  (todo por `api::aplicar_con` y sus variantes; la app por `State::apply`), `fachada-unica` (lo que la
  CLI y la app necesitan se reexporta en `api`), `io-por-puertos` (el núcleo lee las capas por
  `Fuentes`; las raíces las arma la CLI o la app con las funciones del núcleo que reciben el entorno
  ya leído), `capas-sin-ciclos` (sin aristas nuevas hacia arriba). Ninguna regla se rompe; no pide ADR.
  Cambia el contrato `COMMAND_SPECS` con la decisión D136.
- SEG: entradas nuevas: la referencia y los objetivos de `fijar` y del `op` en un lote. La referencia
  se interpreta solo con la gramática de `ElementRef` y la carpeta se arma desde la identidad, nunca
  desde el texto; cada elemento del árbol pasa `check_element` (rutas confinadas, lista blanca, topes)
  antes de copiarse; las copias van a la carpeta de su huella. Nada se ejecuta (D138: fijar no genera
  variantes). Un lote con huella que no coincide se rechaza (CA-05). Mensajes con referencia, nodo y
  huella, sin rutas internas de otras máquinas.
- DAT: cambia el journal (el `op` y su forma) y, según D-3, la versión del esquema `.redes`, sin
  migración (D10; nada en producción). Invariantes: todo nodo con referencia fijada tiene su árbol en
  el proyecto; ningún árbol sin nodo sobrevive a un paso; las copias en disco son las de los árboles
  del proyecto. Todo o nada en el `Comando` y en el lote; guardado atómico y bajo cerrojo (D147).
  Volumen: un árbol por elemento distinto, no por nodo.
- REN: sin presupuesto nuevo. `--familia` resuelve una vez por elemento, no por nodo. La comprobación
  de `W_ELEMENTO_ALTERADO` lee el índice de cada capa y no abre manifiestos; su costo con la capa
  oficial (36 elementos) y con un proyecto de muchos elementos fijados: sin verificar, se mide y va a
  docs/21. Las metas de F25-23 (5 000 elementos) no cambian.
- FIA: un `Comando` rechazado deja el proyecto idéntico (CA-07, CA-08, CA-17); una capa ilegible o
  sin índice no rompe la apertura: avisa como hoy y no da `W_ELEMENTO_ALTERADO` falso; una versión
  alterada no cambia un proyecto (CA-10).
- PRU: un test por CA-NN que lo nombra. Núcleo con `MemoryStorage`/`FuentesMemoria` (resolución,
  rechazo, todo o nada, deshacer y rehacer, árboles huérfanos, huella del lote); CLI con el binario
  real en la prueba de la biblioteca jerárquica (CA-01, CA-03…CA-15, CA-18, CA-19); app con su
  prueba de CLI igual a app y capturas `--snap` (CA-02, CA-16). Propiedades ampliadas (CA-17).
  Golden de `redes esquema` regenerado solo por lo que dice CA-15 (y CA-19 si cambia el esquema).
  Mutaciones `-Solo` del código tocado con 0 sobrevivientes.
- ING: ningún número nuevo: el conteo sale del árbol fijado con sus fuentes (D133); lo que no tiene
  fuente sigue «—». Una discrepancia de parámetros sigue siendo aviso de `validar`, no se corrige.
- UX: inspector «Elemento» con selector de elementos y versiones, el actual marcado, estado vacío
  con pista y error en la barra de estado (CA-16); mensajes de la CLI que nombran la referencia, el
  nodo y qué hacer (`biblioteca lista --versiones`). Zona sensible `redes-app/src/`: cada estado con
  captura.

## Pruebas
Punto de entrada principal: la CLI con el binario real (`biblioteca fijar`, `aplicar --comandos`,
`cantidades`, `proyecto diff`, `esquema`) sobre capas de prueba en una carpeta temporal, con las
variables de capas fijadas y sin `APPDATA`, como las pruebas de F25-03…F25-05. El núcleo prueba el
`op` por la sesión con capas en memoria (todo o nada, deshacer y rehacer, árboles huérfanos,
huella). La app prueba que el selector y la CLI dejan el mismo proyecto y el mismo journal, y el
deshacer. Las propiedades de proyecto ganan casos del `op`. Todo corre en `check`.

## Demo
Prueba de feature que se graba (feature `fijar-elemento`, guion de terminal): proyecto con VL-111 en
`@1.0`; publicar `@1.1` y ver que `cantidades` no cambia; `biblioteca fijar` a `@1.1` y ver el sobre
y la entrada del journal; alterar `@1.0` en la capa y ver `W_ELEMENTO_ALTERADO`; lote con la entrada
copiada; y las capturas de la app con el selector y tras `Ctrl Z` · recorre: CA-01, CA-02, CA-03,
CA-04, CA-10, CA-16.

## Tests existentes que cambian
Con D-2 (a) y D-3 (a):
- `crates/redes-cli/tests/snapshots/golden_esquema__esquema.snap` — `asignar_modelo` sale y entra
  `asignar_elemento`; sale la orden `biblioteca aplicar` y entra `biblioteca fijar`; aviso nuevo
  `W_ELEMENTO_ALTERADO`; versión del `.redes` en el texto de `E_PROJ_SCHEMA` (CA-15, CA-18, CA-19).
- `crates/redes-core/src/base/command.rs` — la lista de variantes de sus pruebas cambia el
  `AsignarModelo` por `AsignarElemento` (CA-15).
- `crates/redes-core/src/session/presentation.rs` — sus pruebas de `asignar_modelo` (por código, por
  familia, conservar datos de otra fuente, sin mover vértices) se retiran o pasan a `asignar_elemento`
  (CA-01, CA-06, CA-18).
- `crates/redes-core/src/session/tests.rs` — los casos que usan `AsignarModelo` pasan a
  `AsignarElemento` (CA-01, CA-07).
- `crates/redes-core/tests/undo.rs` — su comando «el que manda la app» pasa a `asignar_elemento`
  (CA-02).
- `crates/redes-core/tests/propiedades_proyecto.rs` — los casos con `AsignarModelo` pasan a
  `asignar_elemento` (CA-17).
- `crates/redes-core/tests/reimportar.rs` — el caso que deja el modelo con `AsignarModelo` antes de
  reimportar lo deja con `asignar_piezas_horneadas`, que sigue escribiendo `modelo` (D64) (CA-18).
- `crates/redes-cli/tests/reimportar.rs` — idem con la CLI: el modelo se pone con `biblioteca
  hornear` en vez de `biblioteca aplicar` (CA-18).
- `crates/redes-cli/tests/contrato.rs` — la prueba de `biblioteca aplicar` con anclas sin mover
  vértices pasa a `biblioteca fijar` con un elemento con conexiones (CA-01, CA-18).
- `crates/redes-cli/tests/pieza_propia.rs` — aplicar la pieza propia pasa por `biblioteca importar
  --glb … --capa usuario` y `biblioteca fijar`; el caso de biblioteca fuera del proyecto se retira
  con la orden (CA-18).
- `crates/redes-app/src/cli_equals_app.rs` — «selector de modelos igual a `biblioteca aplicar`» pasa a
  «selector Elemento igual a `biblioteca fijar`» (CA-02, CA-16).
- `crates/redes-cli/tests/biblioteca_jerarquica.rs` — afirma `"redes.project/10"`: pasa a `/11` (CA-19; puerta 2).
- `crates/redes-cli/tests/contrato.rs` — además, las pruebas de D10 que escriben `/10` pasan a `/11` (CA-19; puerta 2).
- `crates/redes-core/src/biblioteca.rs` — salen `a_model_writes_no_datum_its_glb_does_not_carry` y `aplicar_a_un_objeto_es_lo_que_usa_el_inspector` con `aplicar_a`, que retira D-2 (a) (revisar, ronda 1, B5).
- `crates/redes-core/tests/propiedades_proyecto.rs` — además, el caso SEG-02 de una biblioteca fuera de la carpeta pasa a `asignar_piezas_horneadas` con su nombre nuevo (revisar, ronda 1, B5).
- `scripts/mutar.ps1` — las mutaciones de la orden `biblioteca aplicar` y de la rama
  `asignar_modelo` de la sesión se retiran o pasan al código nuevo (CA-18).

## Fuera de alcance
- Reimportar o la ida y vuelta por DXF trayendo el `elemento` (pendiente de F25-05): hoy reimportar no
  traslada el `elemento` del nodo y por tanto tampoco lo que se fijó con `fijar`; queda para un
  ticket propio de F25.
- Dar parámetros nuevos a un nodo al fijar, y generar variantes paramétricas (§8.3, F25-11).
- El panel Bibliotecas y la preferencia de la app para apagar la oficial (D142, F25-14); la app usa
  las capas que hallan sus variables.
- Comparar una menor con la anterior (D140) y que `validar --capa` resuelva ensambles.
- Elementos en tramos: `fijar` es por nodo (D64 «a mano solo se asigna a nodos»).
- `asignar_piezas_horneadas` y `biblioteca hornear` no cambian.

## Decisiones tomadas en la puerta 1
Decididas por el usuario el 15/12, cada una con la opción recomendada:
- **D-1 (a) · Dónde se comprueba `W_ELEMENTO_ALTERADO`.** docs/18 dice «al abrir»; docs/28
  §16 dice que la app no lee las capas al abrir (carpeta de empresa en red lenta). Opciones: (a) solo
  la CLI, en toda orden que abre un `.redes` con elementos fijados y tiene capas, leyendo los
  índices; (b) además la app al abrir, con el mismo índice y sin bloquear la ventana; (c) solo en
  `fijar`, `importar plan`, `aplicar` y `validar`. **Recomendación: (a)** — cumple «al abrir» en la
  CLI, que es lo que usan los agentes, sin pagar la red lenta en la app; la app lo gana con el panel
  Bibliotecas (F25-14). CA-10 está escrito para (a).
- **D-2 (a) · Qué pasa con `redes biblioteca aplicar`, el selector «Modelos de la
  biblioteca» y los datos `modelo:<id>`.** Sin `asignar_modelo` no tienen canal. Opciones: (a)
  retirarlos: la orden falla con la pista de `fijar`, el selector lo reemplaza «Elemento», una pieza
  propia entra como elemento de la capa usuario (`importar --glb --capa usuario`, F25-12) y cuenta por
  su despiece; deja de escribirse el volumen y el área medidos con fuente `modelo:<id>` (D64 sigue
  valiendo para lo horneado); (b) mantener `asignar_modelo` además del nuevo (rompe «misma cantidad de
  `op`» de D136). **Recomendación: (a)**, que es lo que dicen D136 y docs/28 §8.1 («un modelo propio
  importado con F20-15 se vuelve un elemento de la capa usuario»); se pierde una función entregada
  (docs/02 §8 «Aplicar un modelo»), por eso pide tu visto bueno. CA-18 y la lista de tests que cambian
  están escritos para (a).
- **D-3 (a) · Los `.redes` con `asignar_modelo` en su journal.** El journal guarda el
  `Comando` completo; al quitar el `op`, esos `.redes` ya no se pueden leer. Opciones: (a) subir el
  esquema a `redes.project/11`: todo `.redes` anterior da `E_PROJ_SCHEMA` con el mensaje de D10 y los
  versionados del repo se regeneran; (b) no subirlo: solo fallan los que usaron el `op`, con un error
  de lectura menos claro. **Recomendación: (a)** — es el camino de D10 (antes de la v1 no hay
  migraciones y nada está en producción) y da un error que dice qué hacer. CA-19 está escrito para
  (a).
