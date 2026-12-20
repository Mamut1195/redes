# Spec: Respaldo visual — tubo de primer plano en la GPU, accesorio con bocas, válvula en un quiebre y reja en su canal

Estado: entregada (puerta 3, 19/12; revisar APROBADO en la ronda 3)
Épica: [ROADMAP](../../product/ROADMAP.md), fila 16 «VR — Vista y revisión (ROADMAP 16)», tickets
VR-04, VR-05, VR-06 y VR-07 de docs/18 §VR (D150, D151). Diagnóstico de partida:
`out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2b, 3 y 4; ninguno lo causó F25-06, todos pasan
igual en `main`). Sigue a «Vista de cerca» (`docs/changes/archive/2026-12-16-vista-de-cerca/`), que
horneó la cadena de la vitrina (VR-03), y a «Paridad CLI–app»
(`docs/changes/archive/2026-12-17-paridad-cli-app/`), cuya guardia PARIDAD rige todo lo nuevo que
se vea en la ventana.

## Problema
La cadena de la vitrina ya se ve horneada, pero una red que llega sin hornear (la mayoría: hornear
exige Blender y recetas, D16) se ve con las piezas de respaldo, y de cerca no sirven para revisar:
- **El tubo de respaldo es un prisma de seis caras en la vista GPU**, sin juntas: el nivel fino
  (12 caras y la junta cada largo de tubo) solo existe en el pintor por CPU. Las piezas redondas de
  respaldo (tanque, cuerpo de la válvula, pozo) se ven a facetas.
- **El tubo atraviesa el codo y la tee de respaldo**: sin pieza horneada el tubo corre hasta el
  centro del accesorio («la pieza cubre la junta»), pero el cuerpo de respaldo es más delgado que el
  diámetro exterior del tubo, así que el tubo asoma por dentro y por fuera (AX-002, AX-001). En los
  vértices internos de un tramo cada tramo recto es un prisma suelto y se ven los ingletes (TB-003).
- **Una válvula en un quiebre de 90° sin codo** (VL-108, VL-109) se dibuja recta, alineada con un
  tubo, y el otro le llega de costado hasta el centro. `validar` lo dice como «no evaluable» por
  falta de catálogo, que esconde lo único seguro: una válvula es una pieza recta y no gira.
- **La reja de respaldo RJ-002 queda separada de sus colectores**: es solo un marco con barras, sin
  canal ni inclinación, paralelo a un tubo en planta, y sus colectores CL-307 y CL-308 se cortan a
  0,75 m como si fuera un pozo redondo.

## Solución
Todo es dibujo de la pieza de respaldo y un aviso de `validar`: nada calcula, nada corrige el
diseño (D4), ningún codo se inventa (D150) y nada cambia cuando la pieza está horneada.

1. **Tubo de respaldo de primer plano en la GPU (VR-04).** La geometría estática de la vista GPU
   gana un tercer nivel, el cercano: el mismo tubo que el pintor dibuja en su nivel completo (12
   caras y la junta a la separación de juntas del material, la convención de dibujo de F12-10: 6 m
   en PVC, PEAD y hierro dúctil, 2,5 m en hormigón, 12 m en acero). La vista lo elige con la misma
   regla de nivel por tamaño en pantalla, con histéresis y bajo el presupuesto de triángulos del
   detalle actual que ya usan piezas y celdas (F21-12); lejos siguen el prisma de seis caras y el de
   tres. En ese nivel la pared del tubo y las superficies redondas de las piezas de respaldo
   (tubo, tanque, cuerpo de válvula y de accesorio, pozo, hidrante) se dibujan lisas, con la normal
   interpolada alrededor de su eje, y sus bordes (tapas, bridas, losas) siguen vivos. Es
   presentación: cantidades, despiece y exportaciones no leen el nivel (D21). El anillo de campana
   en el nivel simple (F24-13) queda fuera.
2. **Respaldo de accesorio con bocas (VR-05).** El codo, la tee, la cruz, la reducción y la unión
   de respaldo tienen una boca por pata, como las anclas de boca de una pieza horneada, y el tubo de
   respaldo termina en la boca de su pata en vez de correr hasta el centro. El cuerpo de respaldo es
   algo más grueso que el diámetro exterior dibujado del tubo que llega a cada pata (proporción de
   dibujo, no `Dato`), así que ningún tubo asoma por el cuerpo. La orientación de las patas, el
   ángulo declarado del codo (D45: se dibuja el declarado) y el DN que toma del tubo no cambian. En
   cada vértice interno de un tramo dibujado como tubo de respaldo donde el tubo cambia de
   dirección (más de 0,5°, el mismo umbral de «sigue recto» de `cambio_direccion`) una rótula
   esférica del diámetro exterior del tubo tapa el inglete, en los niveles simple y cercano y en el
   pintor. Válvulas, llaves e hidrantes siguen recibiendo el tubo en su centro (RD-M10b).
3. **Válvula en un quiebre sin codo: aviso (VR-06, D150).** Cuando dos tubos giran en una válvula
   (pieza recta con bocas) y la regla `cambio_direccion` no podía juzgar el giro por falta de
   catálogo o de un valor suyo, el hallazgo deja de ser «no evaluable» y es un **aviso** sobre la
   válvula y sus dos tramos, con el giro medido en grados, el umbral y su fuente (D-1), y un mensaje
   que dice que la válvula es recta, que el diseño no trae codo, que no se corrige y qué dato faltó
   para saber si una junta lo absorbe. Un giro que el catálogo sí juzga sigue como hoy (cumple,
   informativo o aviso). En la vista, el tubo que entra de costado (el tramo del giro que no está
   alineado con el eje dibujado de la válvula; si ninguno lo está, los dos) se tiñe de ámbar en su
   último tramo recto hasta la válvula, en la vista GPU y en el pintor, sin inventar codo; el color
   de selección gana al ámbar. La marca sale de la misma función del núcleo que el aviso, así que se
   ve sin haber pulsado Validar y marca exactamente los tramos del aviso. El inspector de la válvula
   y `redes objeto ver` dan la misma nota de dibujo: qué tramo entra de costado y por qué.
4. **Reja de respaldo dentro de su canal (VR-07).** El respaldo de `comun.reja` dibuja el tramo de
   canal (losa y dos muros, ancho `ancho`, muros de `espesor_pared`) con el marco y las barras
   atravesados al flujo, inclinados `inclinacion` sobre la horizontal con la misma convención que la
   receta horneable de la reja, dentro del canal. El largo del canal es el de D-2. Sus colectores se
   cortan en los extremos del canal (la mitad de su largo), no a 0,75 m como un pozo. Lo que el
   diseño no declara se dibuja con la proporción de dibujo de hoy y la nota del inspector dice qué
   medida es proporción y no dato (D20, D22).

## Historias de usuario
1. Como ingeniero revisor de una red sin hornear, quiero ver de cerca un tubo redondo con sus
   juntas y piezas sin facetas, para juzgar la vista sin que me distraiga el respaldo.
2. Como revisor, quiero que el tubo llegue a la boca del codo o de la tee y que los quiebres de un
   tramo no muestren ingletes, para distinguir un problema del diseño de un defecto del dibujo.
3. Como revisor, quiero que una válvula puesta en un quiebre sin codo salga como aviso y se vea en
   ámbar, para que no se esconda entre los «no evaluables».
4. Como agente, quiero el mismo aviso y la misma nota por la CLI (`validar`, `objeto ver`), para
   informarle al ingeniero sin abrir la app.
5. Como revisor de una PTAR, quiero ver la reja dentro de su canal con los colectores entrando en
   él, para reconocer la obra.

## Criterios de aceptación
Salvo que se diga otra cosa, «la cadena sin hornear» es la cadena de `redes proyecto cadena` en una
carpeta temporal, sin pasar por `redes biblioteca hornear` (en el núcleo, la misma cadena armada sin
biblioteca). La cadena versionada de `demo/` está horneada (VR-03) y no sirve para ver respaldos.

**VR-04 · tubo de respaldo de primer plano en la GPU**
- CA-01 DADO la cadena sin hornear CUANDO se arma la escena GPU y se planea el cuadro con la cámara
  de `--scene validar --objeto VL-110 --distancia 2.5` ENTONCES las celdas de TB-110 y TB-111 se
  dibujan en el nivel cercano: sus tubos tienen 12 caras y la junta a la separación de su material,
  con los mismos triángulos que el pintor da a esos segmentos en su nivel completo; con la cámara a
  40 m las mismas celdas usan el prisma de seis caras y en `--scene iso` el de tres. La histéresis
  y el presupuesto de triángulos del detalle se respetan como en las demás celdas (una prueba que
  baja el presupuesto ve el nivel cercano ceder primero lejos del pivote).
- CA-02 DADO la escena del CA-01 CUANDO se leen las normales del nivel cercano ENTONCES la normal de
  cada vértice de la pared de un tubo de respaldo es radial a su eje (± 1°) y lo mismo en la pared
  del tanque TQ-002, el cuerpo de VL-110 y el fuste de un pozo de respaldo, mientras las tapas, las
  caras de las bridas y las losas conservan la normal de su cara (arista viva); la normal de cada
  vértice mira al mismo lado que su cara. (18/12, Jonnathan: TQ-002 en vez de TQ-001, que en la
  cadena sin hornear es una cámara rectangular; toda pared redonda de las piezas de respaldo sale
  lisa, como `shade_round` en las recetas horneadas.)
- CA-03 DADO la cadena sin hornear CUANDO se captura `--snap --scene validar --objeto VL-110
  --sin-terreno --distancia 2.5` (vista GPU) ENTONCES se ven los tubos redondos con su junta y la
  válvula sin facetas (captura aprobada por Jonnathan), y la misma orden con `--cpu` muestra el mismo
  tubo del pintor, sombreado por cara. La junta se comprueba en una segunda captura a `--distancia
  12`, porque a 2,5 m de VL-110 no cae ninguna. (18/12, Jonnathan: la vista lisa es solo de la GPU;
  el pintor rellena cada polígono con un color y sigue por cara.)
- CA-04 DADO la red sintética de 20 000 tramos del banco CUANDO se arma la escena y se dibuja el
  primer cuadro ENTONCES el tiempo de armarla sigue bajo el umbral del banco (1 000 ms) y los bytes
  por objeto bajo su tope (4 000), la escena cabe en el presupuesto de GPU sin aviso, y el tiempo
  de armarla, sus MB y el primer cuadro de `--snap --scene iso` se miden antes y después en release
  y quedan en docs/21; el primer cuadro no sube más de un 20 %.
- CA-05 DADO la cadena sin hornear CUANDO se comparan `cantidades`, el despiece, `exportar dxf`,
  `exportar geojson`, `perfil` y `validar` con el nivel cercano y sin él ENTONCES son idénticos byte
  a byte.

**VR-05 · respaldo de accesorio con bocas**
- CA-06 DADO la cadena sin hornear CUANDO se dibujan la tee AX-002 y el codo AX-001 de respaldo
  ENTONCES el eje dibujado de cada tubo que llega termina en la boca de su pata (distancia en planta
  al nodo igual al largo de la pata ± 1 mm, a la altura del eje), el radio del cuerpo en cada pata
  es mayor que el radio exterior dibujado de su tubo, y ningún vértice de la malla de un tubo cae
  dentro del cuerpo del accesorio; la orientación de las patas y el ángulo dibujado del codo son los
  de hoy.
- CA-07 DADO un tramo de respaldo con un vértice interno donde gira más de 0,5° (en la cadena, el
  quiebre de TB-003) CUANDO se dibuja en el nivel cercano de la GPU y en el pintor
  ENTONCES hay una rótula esférica del diámetro exterior dibujado del tubo centrada en el vértice;
  un vértice donde gira 0,5° o menos no la lleva, los niveles simple y lejano no la llevan, y un
  tramo con segmento horneado no la lleva. Con una red de 20 000 tramos de 10 vértices quebrados
  cada uno, el banco sigue dentro del presupuesto de memoria de la GPU (decisión de Jonnathan del
  18/12 tras ADV-04-01, cifras en `evidencia/04-adversario.md`).
- CA-08 DADO la cadena sin hornear CUANDO se captura `--snap --scene validar --sin-terreno` de
  AX-002 a 3 m (iso y planta), de AX-001 a 3 m y del quiebre de TB-003 a 3 m ENTONCES no se ve tubo
  dentro del cuerpo ni asomando por él, y el quiebre no muestra inglete (capturas aprobadas por
  Jonnathan).
- CA-09 DADO la cadena sin hornear CUANDO se dibuja un tubo que llega a una válvula, una llave o un
  hidrante de respaldo, o a un accesorio con pieza horneada, ENTONCES termina donde termina hoy
  (en el centro de la válvula, la llave o el hidrante; en el ancla de boca de la pieza horneada).

**VR-06 · válvula en un quiebre sin codo (D150)**
- CA-10 DADO la cadena sin hornear y, aparte, la cadena versionada de `demo/` CUANDO se corre
  `redes validar` con el binario real ENTONCES cada una trae un hallazgo `cambio_direccion` de
  severidad `aviso` sobre VL-108 y otro sobre VL-109, con `objetos` [válvula, tramo que llega, tramo
  que sale], `medido` el giro en grados (90 ± 0,1 en la cadena), `umbral` y `unidad` «°» según D-1,
  la fuente del umbral, un mensaje que dice que la válvula es recta, que el diseño no trae codo, que
  no se corrige y qué dato faltó; ningún hallazgo `cambio_direccion` `no_evaluable` tiene una válvula
  como primer objeto; el `resumen` cuenta esos avisos como incumplimientos; `ok:true` y salida 0
  (D6); sin `--guardar` el `.redes` no cambia byte a byte; y `--solo cambio_direccion` da los
  mismos. La descripción de la regla en el `resumen` de `validar` cambia con ella
  (puerta 2).
- CA-11 DADO un giro en un accesorio que no es codo, en un vértice de tramo, o en una válvula cuyo
  catálogo juzga el giro CUANDO se valida ENTONCES el hallazgo es el de hoy (`no_evaluable` con su
  `falta`, cumple, informativo o aviso del catálogo).
- CA-12 DADO la cadena sin hornear CUANDO se arma la escena GPU y el dibujo del pintor ENTONCES el
  último tramo recto del tubo que entra de costado en VL-108 y en VL-109 lleva el color ámbar de
  aviso y el otro tubo no; en toda la cadena los tramos marcados son exactamente los de los avisos
  de CA-10; con VL-108 seleccionada su tubo lleva el color de selección; y con la capa del tubo
  apagada no hay marca.
- CA-13 DADO la cadena sin hornear abierta con `--seleccion VL-108 --tree` ENTONCES una nota de
  dibujo del inspector nombra el tramo que entra de costado y dice que la válvula es recta y el
  diseño no trae codo (D150), y `redes objeto ver --codigo VL-108` da la misma nota, texto a texto;
  y capturas `--snap --scene validar --objeto VL-108 --sin-terreno --distancia 3` en iso y en planta
  muestran el tubo en ámbar (aprobadas por Jonnathan).
- CA-14 DADO la app con la cadena sin hornear CUANDO corren las pruebas de la guardia PARIDAD
  ENTONCES la marca de quiebre tiene su clave en `--tree` y su fila de «presentación» con el motivo
  (la marca del aviso `cambio_direccion` de `validar`), la nota del CA-13 coincide con `objeto ver`,
  ninguna fila queda pendiente, y `redes esquema` no cambia (ni código `W_` ni regla nueva: su golden
  sigue igual).

**VR-07 · reja de respaldo dentro de su canal**
- CA-15 DADO la cadena sin hornear CUANDO se dibuja RJ-002 de respaldo ENTONCES hay un canal (losa
  y dos muros) de ancho interior `ancho` (1,6 m) y del largo de D-2, alineado en planta (± 1°) con el
  colector que sale de la reja (CL-308; sin él, con el que entra; sin tramos, sin girar), porque
  CL-307 y CL-308 llegan a unos 115° entre sí y el canal no se acomoda a los dos (decisión del
  18/12, `evidencia/07-tanda.md`); el plano de las barras es perpendicular al eje del canal en planta (± 1°) e
  inclinado `inclinacion` (75° ± 0,5°) sobre la horizontal con el sentido de la receta, y el marco
  cabe dentro del canal.
- CA-16 DADO la cadena sin hornear CUANDO se arma el eje dibujado de CL-307 y CL-308 ENTONCES cada
  uno termina en la cara exterior del canal de RJ-002 que cruza, donde están las anclas de la pieza
  horneada (± 1 mm), no a 0,75 m como en un pozo (decisión del 18/12).
- CA-17 DADO una reja sin `inclinacion`, sin `espesor_pared` o sin `ancho` CUANDO se dibuja su
  respaldo ENTONCES se dibuja con la proporción de dibujo de hoy, ningún atributo del nodo se
  rellena, y las notas de dibujo del inspector y de `objeto ver` dicen qué medida es proporción de
  dibujo y no dato; el largo del canal sale en las notas con el origen de D-2. DADO la cadena sin
  hornear ENTONCES las notas de dibujo de RJ-002, en el inspector y en `objeto ver` texto a texto,
  dicen «el colector CL-307 entra aguas abajo de la reja: el agua que trae no cruza las barras; el
  dibujo sigue al diseño y no se corrige», porque el eje de CL-307 cruza la cara del canal aguas
  abajo del marco y las barras; un colector que entra aguas arriba de ellas no da nota; el dibujo no
  cambia (decisión de Jonnathan del 19/12, ADV-T1-06).
- CA-18 DADO la cadena sin hornear CUANDO se captura `--snap --scene validar --objeto RJ-002
  --sin-terreno --distancia 8` en iso y en planta ENTONCES se ven los dos colectores entrando al
  canal y la reja atravesada en él (capturas aprobadas por Jonnathan).

**Formas del respaldo (18/12, decisión de Jonnathan tras ver las capturas del 02 y del 03)**
- CA-21 DADO la cadena sin hornear CUANDO se dibuja el codo AX-001 de respaldo ENTONCES su cuerpo es
  una curva (sector de toro) del ángulo declarado (D45) entre sus dos bocas, de radio de eje
  `radio_curvatura` cuando el diseño lo trae (AX-001: 0,16 m), tal cual, sin tope; sin él, o con un
  radio menor que el radio exterior dibujado (pieza imposible: el dato no se toca), 1 DN rotulado en
  las notas de dibujo «sin especificación de fabricante» o «radio declarado imposible» (decisión de
  Jonnathan del 18/12, `evidencia/09-normativa-codos.md`); la pared es lisa (normales como el CA-02) y las
  caras de las bocas conservan su arista; los tubos terminan en sus bocas (la misma función da la boca
  a la pieza y al recorte, CA-06), sin hueco ni tubo dentro del cuerpo; lo ven la GPU, el pintor, la
  selección (D153), la exportación glTF y la escena de `redes exportar blender` (y su IFC), con la
  misma forma: la geometría del codo no se acomoda para que calce.
- CA-22 DADO la cadena sin hornear CUANDO se dibuja un tubo de respaldo en el nivel cercano (GPU) y
  en el nivel completo del pintor ENTONCES cada junta, a la separación de su material, es un anillo
  corto coaxial con el tubo (más grueso que el diámetro exterior dibujado, proporción de dibujo), con
  la pared lisa y sus dos caras planas, en cualquier pendiente u orientación del tubo; ninguna junta
  es una caja alineada con los ejes del mundo.
- CA-23 (UX) DADO la cadena sin hornear CUANDO se capturan `--snap --scene validar --objeto AX-001
  --sin-terreno --distancia 3` y `--objeto VL-110 --distancia 12` (GPU) ENTONCES se ven el codo
  curvo con sus tubos en las bocas y las juntas como anillos (capturas aprobadas por Jonnathan).

**Todo el cambio**
- CA-19 DADO la cadena sin hornear CUANDO se comparan antes y después del cambio `cantidades`, el
  despiece, `exportar dxf`, `exportar geojson`, `perfil`, `proyecto info` y el journal ENTONCES son
  idénticos; `validar` solo difiere en los avisos de CA-10; la revisión no cambia; la exportación
  glTF (`.glb`), que dibuja los tubos de respaldo como la vista en su nivel simple, cambia solo en
  los accesorios AX-001 y AX-003 (los codos curvos de CA-21) y AX-002 (las bocas de CA-06), en el
  canal de CA-15 de toda reja de respaldo (RJ-002 y RJ-001, la de la bocatoma) y en los recortes de
  CA-06, CA-16 y CA-21 de sus tubos (TB-201 a TB-205, CL-307 y CL-308), sin rótulas ni anillos (son del nivel
  cercano, CA-07 y CA-22); la escena de `redes exportar blender` de la cadena sin hornear cambia solo
  en esos mismos objetos (AX-001 a AX-003, RJ-001, RJ-002, TB-201 a TB-205, CL-307 y CL-308), en los
  ejes de revisión de esos tubos y en las cámaras «obra · RJ-001» y «obra · RJ-002», que encuadran la
  pieza más grande (decisión de Jonnathan del 19/12, ADV-T1-01; las bocas de AX-002 y TB-203,
  aceptadas por Jonnathan el 19/12), con una huella que lo vigila y una captura de RJ-001 en su
  canal. (Ronda 1 de revisar, B4: corregido con lo medido en `evidencia/revisar-r1-dat-ren.md`.)
- CA-20 DADO la cadena versionada de `demo/` (horneada) CUANDO se captura `--snap --scene validar
  --objeto VL-110 --sin-terreno --distancia 2.5` y se corre la guardia sin Blender de la cadena
  horneada ENTONCES los tubos y piezas horneados se dibujan como antes (prueba de escena: mismas
  mallas horneadas), y la guardia sigue en verde sin rehornear (ninguna receta cambia).

## Decisiones
- **D150** (decidida por Jonnathan el 16/12): la válvula en un quiebre sin codo es un aviso de
  `cambio_direccion`, no «no evaluable»; la vista la marca en ámbar y no inventa el codo. Alcance y
  umbral: D-1.
- **D151** (decidida por Jonnathan el 16/12): los respaldos mejoran para las redes que llegan sin
  hornear (VR-04, VR-05, VR-07).
- **D4, D6, D16, D22**: nada se calcula ni se corrige; `validar` informa con `medido`, `umbral` y
  fuente, `ok:true` aunque haya hallazgos; lo que falta no se rellena y el respaldo se rotula como
  proporción; las proporciones de un respaldo son dibujo y nunca se presentan como dato.
- **D21**: el nivel de detalle es presentación; cantidades, despiece y exportaciones leen el
  proyecto y las mallas completas.
- **D153**: la selección mide por el eje dibujado; los recortes de CA-06 y CA-16 la acompañan solos.
- **D154** (paridad): la marca ámbar es presentación con motivo y su camino en la CLI es el aviso
  de `validar`; la nota de dibujo de la válvula y la de la reja salen de la misma función del núcleo
  en el inspector y en `objeto ver`.
- Sin `op` nuevo: nada de este cambio es un `Comando` ni toca el `.redes`, su esquema o el journal.
- Sin regla nueva de `validar` ni código `W_` nuevo: el aviso es de la regla `cambio_direccion`, que
  ya está en `REGLAS` y en `--solo`; su descripción gana «una válvula en un quiebre sin codo es
  aviso (D150)».
- Las proporciones nuevas del respaldo (cuerpo del accesorio frente al tubo, rótula del diámetro
  exterior) son convención de dibujo de la pieza de respaldo, como las de hoy (GLOSSARY «Pieza de
  respaldo»): no se muestran como número ni se cuentan.

## Calidad
- ARQ: toca en el núcleo `pipe_layout` (dónde termina un tubo de respaldo: boca del accesorio,
  extremo del canal de la reja), `parts` y `parts_cadena` (accesorio con bocas, rótula, reja en su
  canal), la geometría estática y `scene3d`/`scene_lod` (nivel cercano de las celdas y normales
  lisas), `view` (rótula y marca ámbar en el pintor), `routing` y `validar` (el aviso de la válvula y
  su fuente de umbral) y las notas de dibujo de la pieza de respaldo; en la app, el pase GPU (tercer
  nivel de las celdas, color de la marca), el inspector y la tabla PARIDAD. Reglas: `fachada-unica`
  (lo que la app y la CLI usen de nuevo sale por `api`), `capas-sin-ciclos` (la marca de la vista
  usa la función de giros del núcleo, sin arista hacia `validar` desde `view` si no existe ya: si
  hiciera falta, la función vive debajo de los dos), `io-por-puertos` (todo sin E/S, salvo leer el
  largo de D-2 si se toma de la receta: entonces se lee por el puerto existente de recetas, nunca en
  `parts`), `canal-unico-de-cambios` (nada es un cambio del proyecto), `claves-de-familia-en-tabla`
  (la reja y los accesorios se reconocen por su familia de la tabla, sin cadenas sueltas). Ninguna
  regla se rompe; no pide ADR.
- SEG: sin entradas nuevas. Los atributos que lee el respaldo (`ancho`, `inclinacion`,
  `espesor_pared`) ya entran validados por la ingesta; un valor no finito o fuera de rango se dibuja
  como hoy con la proporción, sin pánico (FIA).
- DAT: no cambia el esquema `.redes`, el journal, `redes.envelope/1` ni `redes esquema`. El volumen
  de la escena GPU crece por el tercer nivel de las celdas: se mide en el banco de 20 000 tramos
  (CA-04, docs/21). La exportación glTF cambia de geometría (CA-19), no de formato.
- REN: presupuesto: armar la escena de 20 000 tramos bajo 1 000 ms, bajo 4 000 B por objeto y
  dentro del presupuesto de GPU sin aviso; primer cuadro de `--snap --scene iso` con 20 000 tramos
  como mucho un 20 % sobre el de antes; antes y después en release en docs/21 con la orden para
  reproducirlo (CA-04). El nivel cercano compite por el presupuesto de triángulos del detalle con lo
  demás (F21-12); las rótulas solo se añaden en vértices que giran. La marca ámbar se calcula al
  armar la escena, no por cuadro.
- FIA: un accesorio sin DN ni tubos sigue siendo el símbolo «sin dato» de hoy; un accesorio cuyas
  patas no apuntan a sus tubos (codo con ángulo declarado distinto, D45) deja llegar a su vértice
  declarado el tubo que no va a lo largo de ninguna pata (más de 4° en planta, margen de dibujo, no
  deflexión de junta), y recorta en su boca el que sí (18/12, H1 del adversario del 03); con el codo
  curvo ese vértice puede quedar fuera del cuerpo y el hueco se ve: es la discrepancia que marca
  `validar` (D83) y no se acomoda (decisión de Jonnathan del 18/12, ADV-09-01); un tubo cuyo primer tramo no tiene largo en planta no
  se recorta;
  una válvula donde los dos tramos van por su eje en planta y solo quiebra la pendiente sigue con su
  aviso (D150), pero ningún tramo «entra de costado» ni lleva ámbar: el mensaje y la nota dicen
  «quiebre de pendiente» (ADV-T1-02); con un vértice repetido en la boca de la válvula, el ámbar va
  al último tramo recto con largo, el que se ve, en la GPU y en el pintor (ADV-T1-04);
  un tubo entre dos nodos muy cercanos sigue dejando un trozo visible (tope de recorte de hoy); una
  válvula con más o menos de dos tramos no se juzga, como hoy; una reja sin tramos dibuja su canal
  sin recortar nada.
- PRU: un test por CA-NN que lo nombra. Núcleo: escena y plan con el nivel cercano, normales,
  banco (CA-01, CA-02, CA-04), presentación (CA-05, CA-19, CA-20), bocas, rótula y recortes (CA-06,
  CA-07, CA-09, CA-15, CA-16, CA-17), aviso y marca (CA-11, CA-12). CLI con el binario real:
  `validar` y `objeto ver` (CA-10, CA-13, CA-17). App con `--script`, `--tree` y la guardia PARIDAD
  (CA-13, CA-14) y capturas `--snap` (CA-03, CA-08, CA-13, CA-18). Mutaciones `-Solo` del código
  tocado con 0 sobrevivientes (entre ellas: volver a recortar en el centro del accesorio, dejar la
  rótula en vértices rectos, dejar la válvula como `no_evaluable`, marcar el tubo alineado, cortar la
  reja a 0,75 m, no elegir el nivel cercano).
- ING: ningún número nuevo sin fuente. El aviso lleva `medido`, `umbral` con su fuente y unidad
  (D6, D-1). Las proporciones del respaldo no se muestran como dato; lo que falta en la reja se
  dice en sus notas (D20, D22). Ninguna norma incrustada (D40).
- UX: estados que el cambio toca, cada uno con su captura `--snap` sobre la cadena sin hornear
  (zona sensible `redes-app/src/`): tubo y válvula de cerca en la GPU (CA-03), tee, codo y quiebre de
  tramo (CA-08), válvula en un quiebre en iso y planta con la nota del inspector (CA-13), reja en
  iso y planta (CA-18), y la cadena horneada sin cambios (CA-20). El ámbar es el de aviso de la app,
  legible sobre el fondo de `--scene validar`; la nota dice qué tramo y por qué, sin códigos
  internos.

## Pruebas
Punto de entrada principal: la escena del núcleo sobre la cadena sin hornear (niveles, normales,
bocas, rótulas, recortes y marca), con la red de 20 000 tramos del banco para el rendimiento.
`validar` y `objeto ver` se prueban con el binario real sobre una copia sin hornear de la cadena y
sobre la versionada. La app se prueba con `--script`, `--tree`, la guardia PARIDAD y capturas
`--snap`. Las cifras van a docs/21 con su orden. Todo corre en `check`.

## Demo
Prueba de feature que se graba (feature `respaldo-visual`, guion de la app con `--video` sobre la
cadena sin hornear, más una orden de la CLI): VL-110 de cerca con el tubo redondo y sus juntas; la
tee AX-002 y el codo AX-001 con los tubos en sus bocas; el quiebre de TB-003 con su rótula; VL-108 con
el tubo de costado en ámbar y la nota del inspector; RJ-002 en planta con los colectores en su
canal; y `redes validar --solo cambio_direccion` con el aviso de VL-108 · recorre: CA-03, CA-08,
CA-10, CA-13, CA-18.

## Tests existentes que cambian
- `crates/redes-core/src/scene3d.rs` — `far_pipe_cells_draw_coarse_and_near_ones_fine` y
  `a_coarser_detail_draws_less_but_everything`: las celdas ganan el nivel cercano; se conservan sus
  afirmaciones y cambian solo los conteos por nivel que lo nombran (CA-01, CA-04).
- `crates/redes-core/tests/piezas_de_respaldo.rs` — `a_fitting_without_dn_takes_the_dn_its_pipes_agree_on`
  (largo en planta de la tee DN 63) y `a_tee_turns_its_run_and_branch_toward_its_pipes` (largo de
  las patas que mide su ayudante): solo si el cuerpo con bocas cambia esas medidas; se conservan el
  DN tomado de los tubos y la orientación de las patas (CA-06).
- `crates/redes-core/tests/piezas_de_respaldo.rs` — `a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes`:
  con el codo curvo de CA-21 el borde de la boca ya no sigue la pata; comprueba el centro de cada boca
  con 0,5° de tolerancia y conserva el ángulo de 135° entre ramas (añadido el 18/12, ticket 09).
- `scripts/mutar.ps1` — las mutaciones del recorte en accesorios, de la reja y de la severidad de
  `cambio_direccion` se reapuntan al código nuevo (CA-06, CA-10, CA-16); el archivo conserva su BOM
  UTF-8.
- Pruebas del 01 y del 02 que cuentan o leen los triángulos de la junta (`respaldo_visual.rs`,
  `scene3d.rs`) y `las_juntas_dependen_del_material`: cambian solo los conteos por la forma en anillo
  (CA-22); la separación por material y la paridad GPU/pintor se conservan.

## Fuera de alcance
- VR-08 a VR-18 (en particular VR-13, la escena de Blender con el elemento fijado, y VR-16, el
  tubo elegido que no se tiñe en la GPU de cerca): la marca ámbar no arregla el teñido de selección.
- F24-12 (nivel símbolo) y F24-13 (anillo de campana en el nivel simple); de VR-04 solo entra el
  nivel cercano y la junta en anillo de CA-22. F24-15 y F24-20 (largo comercial y junta del catálogo).
- La exportación a Blender (`redes exportar blender` sigue con su tubo de hoy, sin rótulas ni
  anillos; su codo sí es el de CA-21).
- Radio y longitud centro a boca del accesorio en `redes.catalogo/1` (VR-19) y el aviso de `validar`
  por radio de codo imposible (VR-20).
- Bocas de respaldo para válvulas, llaves e hidrantes: siguen recibiendo el tubo en su centro.
- Dibujar el codo que falta, girar la válvula o mover un tubo (D4, D150).
- Curvas verticales en la marca: la marca ámbar sigue el aviso, que ya mide en el espacio cuando
  las cotas son dato (F20-12), sin regla nueva.
- Recetas y piezas horneadas: no cambian ni se rehornean.

## Decisiones tomadas en la puerta 1
Decididas por el usuario el 17/12 (acepta las recomendaciones): D-1 (a), D-2 (a); la marca ámbar se ve siempre, sin pulsar Validar (sale de la misma función que el aviso). Opciones como se escribieron:
- **D-1 · Umbral y alcance del aviso de una válvula en un quiebre.** D150 dice «aviso, no no
  evaluable»; no dice desde qué giro ni qué pasa si el catálogo juzga el giro. Opciones: (a) solo
  cambia el caso que hoy sale «no evaluable» en una válvula: pasa a aviso con `medido` el giro en
  grados y `umbral` 0,5° (el mismo «sigue recto» de `cambio_direccion`, F20-00c), fuente «referencia
  de Redes, no norma: una válvula es una pieza recta (D150)», y el mensaje conserva lo que faltó para
  saber si una junta lo absorbe; lo que el catálogo juzga sigue igual; (b) todo giro de más de 0,5°
  en una válvula es aviso aunque el catálogo lo cubra con la deflexión de la junta; (c) como (a) pero
  con un umbral nuevo del usuario en `reglas_validacion` (`--reglas`, guardable). **Recomendación:
  (a)**: cumple D150 sin contradecir lo que el catálogo sí dice (D22), no añade clave al contrato de
  reglas y reusa el umbral que ya decide qué es un giro. Los CA-10 y CA-11 están escritos para (a).
  Resultados posibles en la puerta 1: (a), (b), (c), o aceptada con condiciones que decide Jonnathan.
- **D-2 · Largo del canal de la reja de respaldo.** El diseño no trae el largo del canal (la ficha
  de `comun.reja` §7 lo tiene como forma de la receta: 3,0 m, en ámbar, sin fuente). Opciones: (a)
  el mismo valor que la receta horneable usa como forma (`channel_length_m`), leído de una sola
  fuente y rotulado «forma de la receta, sin fuente»: el respaldo y la pieza horneada cortan los
  colectores en el mismo sitio; (b) una proporción propia del respaldo (por ejemplo, dos veces el
  ancho), rotulada «proporción de dibujo»; (c) un atributo nuevo `largo_canal` del diseño y, sin él,
  (a) — exige tocar la ficha y la ingesta. **Recomendación: (a)**: una sola cifra para la misma obra,
  sin atributo nuevo ni contrato nuevo. CA-15 a CA-17 están escritos para (a) o (b) por igual.
  Resultados posibles: (a), (b), (c), o aceptada con condiciones que decide Jonnathan.
