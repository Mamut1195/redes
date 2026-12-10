# 27 — Realismo y detalle: que la red se vea como lo que es (propuesta, F24)

Fecha: 09/12/2026. Estado: **aprobada por el usuario el 09/12** (las preguntas A17–A24 son D104–D111
en docs/22, y su dirección de gemelo digital, D112 con D113–D120, añade la fase 6 y la vitrina E). Nada de lo que
sigue está construido; no se compiló ni se midió nada para escribirla (había dos agentes
compilando). Lo que se afirma del código se leyó en el código, y cada afirmación dice dónde.

Pedido del usuario (09/12): la red se ve muy mal; en Blender y en IFC (Bonsai) casi no se puede ver
ni recorrer la cadena de ~3 km; quiere que se vea real, «como un juego», recorriendo cada línea y
cada estructura para revisar su conexión; y exige el detalle acordado: tubería en tramos del largo
del fabricante, espiga-campana, juntas, válvulas, bombas, llaves, accesorios y piezas de planta
«como modelos armados». «Si no se va a poder tener ese nivel de detalle, la app no tiene sentido.»

Respuesta corta: **se puede, y la mayor parte ya está en los datos; lo que falla es cómo se
dibuja.** El detalle de F17 existe en los `.glb` y en el tendido de tramos, pero el pase 3D lo
ilumina con una sola fórmula casi plana, sin sombras, sin contornos y sin suavizado de bordes; y
los modos donde se mira lo enterrado (Rayos X, Corte, Explosión) ni siquiera usan la GPU. Todo el
render que hace falta cabe en el repo, sin tocar `vendor/rune`. Lo que sí falta de verdad son
piezas (bombas, llaves, medidores, acometidas, sumideros) y detalle fino de las que hay (pernos,
volantes, equipos de planta).

Esta propuesta no decide la implantación (D96) ni el modo Recorrido (D97), que ya tienen su spec
en `docs/26-implantacion-y-recorrido.md` y sus tickets F23-01…12: los usa (§5).

---

## 1. Diagnóstico

### 1.1 Lo que se ve en las capturas de hoy

Capturas del ejecutable release en `out\vista-cadena\` del checkout principal (el ejecutable es
anterior a F20-07e) y de aprobación en `out\f17-08\`.

| Captura | Qué se ve | Causa (leída en el código) |
|---|---|---|
| `iso.png` (toda la cadena, d = 3 285 m) | Líneas de 1 px azules y naranjas sobre el terreno; ninguna estructura se distingue | A esa distancia un tubo DN 200 mide menos de una décima de píxel y una planta de 10 m, 3–4 px: las piezas bajan a «caja» (`scene_lod.rs`: caja por debajo de 3 px de radio). No hay ningún nivel **simbólico**: ni marcador, ni icono, ni rótulo de estructura a escala de km |
| `valvula-VL-001.png` (d = 6 m, Rayos X) | Válvula de aire sobre el tubo; anillos de junta apenas visibles; todo teñido de verde; rayas a lo largo del tubo; barra de estado «1 309 malla» | **No es el pase 3D.** Con Rayos X, Corte o Explosión la app dibuja con el pintor 2D de CPU (`main.rs:1137`, `gpu3d.rs:13-14`), con tope de 20 000 triángulos (`modelos.rs`, `TRIANGULOS_PINTOR`) y mallas reducidas. El verde es el terreno translúcido pintado encima. Las rayas son las caras del cilindro (24 lados) con una normal por cara |
| `pozo-tubos.png` (PZ-403, d = 8 m, Rayos X) | Pozo con estrías verticales, verde uniforme, tubo sin espesor aparente | Igual: pintor de CPU, 48 lados con normal por cara, tinte del terreno. **No es z-fighting**: el pintor no tiene búfer de profundidad |
| `validar-FP.png` | Muro curvo del filtro percolador liso y claro, sin contacto con el suelo | Sombreado casi plano, sin sombra ni oclusión: la pieza «flota» |
| `out\f17-08\foco-VL-111-gpu3d.png` (pase 3D, d = 2 m) | Válvula de compuerta con bridas y volante, reconocible; tubo con bandas longitudinales; fondo negro; bridas sin pernos | Pase 3D de GPU, pero con normal por cara y la fórmula de luz de abajo |
| `out\f17-08\ptap-gpu3d-sin-terreno.png` (d = 122 m) | Las unidades de la PTAP son cajas de hormigón con láminas azules y amarillas; los tubos, hilos | Recetas de planta esquemáticas; nivel «simple»; sin sombras que den volumen |

Sobre lo que observó el coordinador: coincido en todo, con dos precisiones. Las estrías son
**facetas** (normal por cara), no z-fighting. Y F20-07e (el visor ya lee las normales del `.glb`)
solo las quita en lo que la receta hornea suave: hoy **solo `plant_units.py` marca caras suaves**;
`build_pipe.py`, `build_valve.py`, `build_manhole.py`, codos, tes, reducciones, hidrantes y tanques
no lo hacen (ninguno contiene «smooth»), así que tubos, válvulas y pozos seguirán facetados con el
ejecutable nuevo. Hay que comprobarlo con una captura nueva, pero el código lo anticipa.
**Hecho en F24-01 (09/12):** tubo, pozo, codo, te, reducción, válvulas, hidrante y los peldaños y
tubos del tanque se hornean suaves alrededor de su eje con los anillos de esquina vivos; la captura
de VL-111 a 2 m en el pase 3D ya no tiene bandas (`out\f24-01\`). Quedan facetadas la alcantarilla
vial, la tapa del pozo y las cámaras de captación (F24-01b).

### 1.2 Por qué el detalle que existe no se percibe (app)

1. **La luz es una sola línea y casi no distingue caras.** `gpu3d.rs:96-97`:
   `o.col = i.col * (0.78 + 0.30 * abs(dot(n, luz)))`. Es por vértice, de dos caras (`abs`), con
   78 % de luz ambiente: entre la cara más iluminada y la más oscura hay un 28 % de diferencia.
   Sin especular, sin sombra arrojada, sin oclusión. Una campana que sobresale un 10–15 % del
   radio del tubo, del mismo color que el tubo, no produce ningún borde visible.
   **Hecho en F24-02 (10/12):** luz por píxel con la normal interpolada, hemisferio cielo/suelo,
   el sol del terreno y brillo Blinn-Phong, y un tono con rodilla en 0,6 (R1 y R8; docs/16
   §F24-02). En VL-111 a 2 m el tubo se oscurece hacia abajo y la brida se separa del cuerpo; en
   PZ-403 la losa, el cono y el cuerpo tienen cada uno su tono (`out\f24-02\`). Sin coste
   medible (docs/21 §4.38).
2. **El material se pierde al cargar.** Las recetas solo escriben color base (`build_pipe.py`,
   `material()`: `Base Color`, sin metal ni rugosidad); el lector toma `baseColorFactor` y lo
   convierte en color por vértice (`biblioteca.rs`, `color_base_del_material`); el vértice del
   pase lleva posición, normal y color, nada más. Hierro dúctil, PVC, hormigón y caucho se
   distinguen solo por el tono.
3. **Sin suavizado de bordes.** Todos los pipelines del pase usan `sample_count: 1`
   (`gpu3d.rs:1767`, `2059`). Un tubo fino a media distancia es una escalera de píxeles.
4. **Sin contornos.** No hay línea de silueta ni de arista: en un visor de ingeniería es lo que
   separa una pieza de la contigua (lo que hace legible un ensamblaje en un CAD).
5. **Lo enterrado se mira con el pintor de CPU.** La red está bajo el terreno. Para verla, el
   usuario activa Rayos X o Corte, y en ese momento sale del pase 3D (punto 1.1). Es decir: **justo
   cuando se revisa una conexión enterrada, se ve la peor versión.** En el pase 3D la alternativa
   es el terreno translúcido sobre las obras (F21-09b) o apagar el terreno (`--sin-terreno`).
6. **Tres niveles de detalle y ninguno simbólico.** Completa (≥ 14 px de radio), simple (≥ 3 px)
   y caja (`scene_lod.rs`). Para un tubo el radio de decisión es 3 × el radio del tubo
   (`scene3d.rs`, `PIPE_DETAIL_PER_RADIUS`): un DN 200 muestra campana a partir de unos 47 px/m,
   es decir, a menos de ~25 m con la ventana de las capturas. Es razonable; lo que falta es que
   por debajo de la caja haya algo que se lea (marcador, rótulo, línea con ancho mínimo en
   pantalla y color por sistema), y que por encima de «completa» haya un nivel de primer plano.
7. **La cámara solo orbita.** `screen.rs`: órbita con elevación entre 2° y 88°, distancia mínima
   5 m, paneo y acercamiento. No hay cámara que siga un eje. Es lo que D97 resuelve, con esa
   misma cámara orbital y una pose calculada por ruta y abscisa (docs/26 §4.5).
8. **El fondo y la profundidad no ayudan.** Sin cielo ni niebla: a 3 km todo tiene el mismo
   contraste que a 30 m y no hay horizonte.

Lo que **sí** está bien y hay que conservar: instancias y recorte por celdas (20 000 pozos como
cajas en 2–3 ms en la RTX 3060, docs/21 §4.22), presupuesto de triángulos con prioridad al pivote,
histéresis, detalle adaptativo por tarjeta (F21-11), terreno y ortofoto por teselas con detalle por
distancia, y coordenadas en `f64` con origen local.

### 1.3 Escena de Blender

- `build_scene.py` enlaza copias por objeto de cada plantilla (`copy_parts`: `template.copy()` por
  parte y por tramo tendido). En 3 km a 6 m son del orden de 500 tramos por 2–3 partes: más de mil
  objetos de malla en el árbol, en colecciones por red, familia y estado. Comparten la malla, pero
  Blender paga por objeto en el outliner, la selección y el viewport. Con 20 000 tramos de red
  (≈ 200 000 tubos) no es viable. Hace falta **instanciado de verdad** (colección instanciada o
  nodos de geometría sobre el eje) con los tramos reales solo a petición.
- Los materiales son un color base: en el viewport «sólido» y en EEVEE se ve igual de plano que
  en la app. No hay rugosidad, metal ni bisel.
- Navegar 3 km con la cámara de Blender (órbita alrededor de un punto, recorte fijo) es incómodo
  por diseño; la escena ya trae cámaras con marcador, pero no una ruta. D97 da las rutas: la
  escena puede llevar una cámara animada por ruta (una curva y una restricción «seguir ruta»).
- Las estructuras «medio enterradas» son las mismas en la app: la pieza se apoya en su cota y el
  terreno no se recorta. Es D96, no un defecto de la escena.

### 1.4 IFC (Bonsai)

- La geometría es correcta y reutilizada (`IfcMappedItem` por pieza y variante,
  `IfcTriangulatedFaceSet`), con clases IFC 4.3 por familia. El estilo es
  `IfcSurfaceStyleShading` con un color: Bonsai lo muestra plano, sin material.
- Cada tubo tendido es un producto: en redes grandes el árbol espacial y la carga de Bonsai se
  vuelven lentos. Falta agrupar por tramo de diseño (un `IfcPipeSegment` por tramo con sus tubos
  como representación mapeada repetida, o un `IfcElementAssembly`), que además es lo que el
  revisor quiere seleccionar.
- IFC no es un formato para recorrer: ningún visor IFC da vuelo por una ruta. El recorrido se
  hace en la app; el IFC es la entrega BIM. Conviene decirlo en docs/04 para no prometer lo que
  Bonsai no da.

### 1.5 Familias y piezas que faltan

El registro (`family_key.rs`) tiene 47 familias. Con receta de Blender (`tools/blender/*.receta.json`):
tubería (agua y saneamiento), accesorio (5 recetas: codo, te, reducción, adaptador de brida,
junta de desmontaje), válvula (compuerta, mariposa, retención; aire; purga), hidrante, pozo,
bocatoma, cámaras, desarenador, tanque, caseta, cruce, aforador, reja, descarga, laguna y las
unidades de PTAP y PTAR.

**Sin receta** (se dibujan con la pieza paramétrica de respaldo o como un pozo):

| Falta | Familias del registro | Hoy |
|---|---|---|
| **Bombas y estaciones de bombeo** | `agua.bombeo`, `saneamiento.bombeo` | Cámara de hormigón genérica (`parts_cadena.rs`, `bombeo`); la de saneamiento se dibuja como un pozo. No hay bomba, motor, múltiple de succión e impulsión ni tablero. La única «bomba» horneada es la dosificadora genérica de la desinfección, una caja de 0,4 × 0,3 × 0,35 m |
| **Llaves** | `agua.llave` (corporación, banqueta, paso, tapón) | Sin pieza |
| **Medidores** | `agua.medidor` (7 subtipos) | Sin pieza |
| **Acometidas** | `agua.acometida`, `saneamiento.acometida` | Sin pieza (collarín, tubo de acometida, caja) |
| Sumideros, cajas, trampas de grasa, sifón, canal, arenero | `saneamiento.sumidero`, `.caja`, `.trampa_grasa`, `.sifon`, `.canal`, `.arenero` | Paramétricas |
| Dados de anclaje, arquetas, tapas, escaleras, compuertas, hitos | `agua.dado_anclaje`, `agua.arqueta`, `comun.tapa`, `comun.escalera`, `comun.compuerta`, `comun.hito` | Paramétricas o nada |
| Captación (pozo profundo, galería, manantial) | `agua.captacion` | Paramétrica |

**Detalle que falta en las que hay:**

- Bridas sin pernos ni tuercas (se cuentan por catálogo, no se dibujan: `build_flange_adapter.py`).
- Válvulas sin prensaestopas, indicador ni cuadro de maniobra modelado al detalle; la ventosa es
  un cuerpo de revolución.
- Unidades de planta: muros, canales y láminas. Faltan barandas, pasarelas, escaleras, compuertas
  con su vástago, vertederos dentados, tuberías de interconexión con sus bridas, equipos
  (agitadores, puentes barredores, dosificadores). Es la distancia entre un esquema y un «modelo
  armado».
- Nada lleva bisel ni arista redondeada: sin eso no hay brillo de borde, que es media percepción
  de «pieza real».

### 1.6 Datos de catálogo

- **Largo comercial:** existe y está bien resuelto. `build_pipe.receta.json` lo toma del
  catálogo (`longitud_m`) y, sin catálogo, de una tabla por material: PVC 6 m, hierro dúctil 6 m,
  acero 12 m, hormigón 2,44 m y PRFV 6 m **con fuente**; PEAD 12 m, fundición 6 m, asbesto-cemento
  5 m, gres 2 m y «otro» 6 m **sin fuente** (la receta lo marca). No hay que inventar nada: hay
  que pedir el catálogo o mostrar el aviso.
- **Junta:** el catálogo declara `juntas` y `deflexion_junta_grados`; la receta dibuja campana
  con anillo solo si la junta declarada es elastomérica, campana sin anillo, cordón de
  termofusión, manguito o bridas. **La forma de la campana y del anillo no tiene fuente todavía**
  (`docs/familias/fichas/tuberia.juntas.md`): profundidad de inserción, diámetro exterior de la
  campana y sección del anillo son proporciones de la receta. Para que la espiga-campana sea la
  del fabricante hacen falta tres campos más por fila de tubo (§7, D106).
- **Pernos y taladrado de bridas, cara a cara de válvulas:** no están en `redes.catalogo/1` como
  geometría. Sin ellos, los pernos dibujados serían invento. Van al catálogo (D106) o a un `.glb`
  del fabricante (§3.3); para contarlos en la lista de materiales, D112 (§9).

### 1.7 FerroUI

Coincido con la valoración del coordinador: es un framework de interfaz con un visor 3D básico
(Blinn-Phong; sin PBR, sombras, oclusión, iluminación por entorno, instancias ni niveles de
detalle). **No conviene adoptarlo**: Redes ya está por delante en instancias, teselas y detalle
adaptativo, y cambiar de framework costaría meses sin acercar el objetivo. Dos ideas sí valen y
están recogidas en el plan: el **rasterizador de CPU como oráculo de pruebas** (F24-18: una
referencia determinista contra la que comparar el pase de GPU en WARP) y el **árbol de volúmenes
perezoso** para elegir pieza con el ratón y para la colisión de la cámara de vuelo. No se revisó
su código en esta sesión; se toma la descripción recibida.

---

## 2. Solución de render

Principio: **un solo camino de dibujo, el de la GPU, para todos los modos**, con calidad
escalonada por tarjeta (la escalera de F21-11 ya existe), y cada efecto apagable por separado con
su coste medido. Nada de esto cambia un dato del proyecto: es presentación (D21).

### 2.1 Qué se construye

| # | Pieza | Qué hace | Escalón mínimo |
|---|---|---|---|
| R1 | **Luz por píxel con hemisferio y sol** | Sustituye la fórmula de `vs`: normal interpolada, sol direccional (el mismo vector que el terreno), luz de cielo arriba y de suelo abajo, especular | Todos (también WARP) |
| R2 | **Material metal/rugosidad** | El vértice gana un índice de material; una tabla pequeña en un búfer uniforme (color, metal, rugosidad) leída de `pbrMetallicRoughness` del `.glb`. Las recetas escriben metal y rugosidad por material desde una tabla única en `redes_bake.py` (hierro dúctil pintado, acero, PVC, PEAD, hormigón, caucho, bronce, agua). BRDF de Cook-Torrance con GGX | Todos |
| R3 | **Suavizado de bordes** | MSAA ×4 en un destino propio que se resuelve sobre el de Rune (el pase ya dibuja en un `Rgba16Float` propio cuando la luz del rediseño está encendida, `lighting.rs`) | Integrada y dedicada; apagado en WARP |
| R4 | **Contornos de pieza** | Pase de pantalla completa que detecta bordes en profundidad, normal e **identificador de pieza** (un segundo destino con el id de objeto): silueta y aristas vivas en tinta oscura de 1–1,5 px. Separa campana de espiga y brida de tubo aunque sean del mismo color | Todos (es barato: un pase de 9 lecturas) |
| R5 | **Oclusión ambiental (SSAO)** | A media resolución desde la profundidad, con desenfoque que respeta bordes. Da el contacto entre tubo y pared de pozo, brida y cuerpo, pieza y suelo | Dedicada por omisión; integrada con «Alto» |
| R6 | **Sombras del sol en cascadas** | 3 cascadas de 2048 px (2 de 1024 en integrada), filtrado 3 × 3, estabilizadas al téxel. Proyectan terreno y piezas; la cascada lejana se redibuja cada varios cuadros | Dedicada por omisión; integrada con «Alto» |
| R7 | **Cielo, niebla y entorno** | Cielo analítico (gradiente por altura del sol), niebla por distancia y altura del mismo color que el horizonte, y un entorno pequeño generado del cielo (cubo de 64 px prefiltrado) para el reflejo de los metales | Cielo y niebla en todos; entorno en integrada y dedicada |
| R8 | **Tono y exposición** | Todo el pase en HDR lineal y una curva de tono al final (ACES aproximada), con la conversión que ya hace `to_target` | Todos |
| R9 | **Rayos X, Corte y Explosión en la GPU** | Rayos X: terreno translúcido y lo enterrado con contorno reforzado y trama; Corte: plano de recorte en el sombreador con tapa de sección; Explosión: desplazamiento por instancia. El pintor de CPU queda para `--cpu` y sin adaptador | Todos |
| R10 | **Niveles de detalle jerárquicos** | Cinco niveles: **símbolo** (marcador y rótulo con tamaño mínimo en pantalla; tubos como cinta de ancho mínimo con color de sistema), **caja**, **simple**, **completa** y **primer plano** (malla con bisel, pernos y anillo, solo para lo que está a menos de ~15 m o seleccionado). La campana y la espiga se conservan en «simple» como un anillo de 8 lados por tubo en vez de desaparecer | Todos |
| R11 | **Instancias de tubo por tramo** | Ya existe la instancia por tubo tendido (`pipe_instance`). Se añade el paso intermedio: por tramo de diseño, un cilindro estirado más N anillos de campana instanciados, antes de la celda de 3 caras | Todos |
| R12 | **Carga progresiva a escala de km** | Las mallas de primer plano y completas se suben a la GPU por anillos alrededor de la cámara y por delante en la ruta del recorrido (D97 da la ruta), con el mismo presupuesto y prioridad que las teselas (`terrain_gpu::Streaming`); lo que sale del anillo se libera | Todos |

Orden de dibujo por cuadro: sombras → geometría opaca (color HDR, normal, id) con MSAA → resolver
→ SSAO → composición con contornos, niebla y cielo → translúcidos (terreno sobre obras, Rayos X,
otras superficies) → tono → interfaz de Rune.

### 2.2 Qué se hace en el repo y qué pediría un cambio en Rune

**Todo R1–R12 se hace en `crates/redes-app` y `crates/redes-core`, sin tocar `vendor/rune`.** El
pase 3D ya es un pase propio de wgpu sobre el dispositivo de Rune (`gpu3d.rs`), con sus texturas
y pipelines, y Rune deja pedir características del adaptador desde la app
(`Compositor::features`, `vendor/rune/crates/rune/src/compose.rs:39`).

Lo que **sí** dependería de Rune, y se pediría upstream solo si se confirma la necesidad:

| Necesidad | Por qué | ¿Bloquea? |
|---|---|---|
| Subir límites del dispositivo (`max_buffer_size` queda en los 256 MB por omisión de wgpu, `render.rs`, `device_on`) | Un solo búfer de vértices mayor de 256 MB. Se evita partiendo en varios búferes, que es lo correcto para la carga progresiva | No |
| Captura del puntero (ratón relativo) para un vuelo libre | No encontré `cursor_grab` en `vendor/rune/crates/rune/src`. D97 no la necesita: su vuelo sigue rutas con la cámara orbital y el teclado (docs/26 §4.5–4.6). Solo haría falta para un vuelo libre que hoy nadie ha pedido | No |
| Redibujo continuo mientras dura una animación de cámara | El banco de terreno ya anima una órbita, así que existe un camino; hay que confirmar que sirve con la ventana interactiva | No. **Por verificar** |
| Coste de `rune-light` en integradas (+5 ms a 1280 × 800, +17 ms a 2560 × 1600, docs/21 §4.36) | Si la luz del rediseño y este render conviven, en integrada no caben los dos. Aquí se decide en la app (se apaga una), no en Rune | No |

Ninguna bloquea la fase 1 ni la 2.

### 2.3 Cómo se mide

Cifras de partida **medidas** (docs/21): pase 3D con 20 000 tramos y terreno de 5 M de puntos,
2,1–2,8 ms en la RTX 3060 y 6,4–7,3 ms en la AMD integrada (§4.22, a batería); pase solo a
1280 × 800, 0,84 ms y 2,86 ms (§4.36).

Cifras **objetivo** (no medidas; son el criterio de aceptación de cada ticket):

| Escalón | Tarjeta de referencia | Efectos encendidos | Objetivo por cuadro (mediana / p95) a 1920 × 1200 |
|---|---|---|---|
| Sin tarjeta | WARP | R1, R2, R4, R8, R9, R10 | No más lento que hoy (≈ 100 ms con el terreno grande; ≤ 33 ms en la cadena) |
| Integrada | AMD Radeon del portátil | + R3, R7 (cielo y niebla) | ≤ 12 ms / ≤ 16,6 ms (60 fps) |
| Integrada, «Alto» | AMD Radeon | + R5, R6 (2 cascadas de 1024) | ≤ 22 ms / ≤ 33 ms (30 fps): el límite `SLOW_FRAME_MS` de `detail.rs` |
| Dedicada | RTX 3060 portátil | Todo | ≤ 6 ms / ≤ 8,3 ms (120 fps); en recorrido, ningún cuadro > 16,6 ms |

Presupuesto por efecto en la RTX 3060 a 1920 × 1200 (objetivo): sombras ≤ 1,5 ms, SSAO ≤ 1,0 ms,
contornos ≤ 0,3 ms, MSAA ×4 ≤ 0,8 ms, cielo, niebla y tono ≤ 0,3 ms.

Memoria (objetivo): GPU ≤ 512 MB en total (el presupuesto de escena que ya existe en
`scene3d.rs`), de los cuales destinos intermedios ≤ 120 MB a 2560 × 1600 y sombras ≤ 50 MB;
RAM del proceso sin subir más de 100 MB sobre la de hoy en la cadena.

Método, el que ya usa el repo: `--banco-terreno gpu` con pares alternos por efecto (como §4.36),
en las tres clases de adaptador, enchufado, mediana y p95 de 120 cuadros; se añade un banco de
**recorrido** (el de F23-11, con los efectos encendidos) que informa del peor cuadro y de los MB
subidos por segundo. Cada ticket deja su fila en docs/21. El controlador de
F21-11 apaga efectos en este orden cuando el cuadro pasa de 22 ms: sombras lejanas, SSAO, MSAA,
sombras; y solo después baja triángulos.

### 2.4 Riesgos

- **Determinismo de las capturas.** MSAA y SSAO varían entre adaptadores. Las capturas de
  aprobación se hacen en una tarjeta declarada; las pruebas automáticas comparan en WARP con
  tolerancia y contra el oráculo de CPU (F24-18).
- **Integradas.** Si la AMD no llega a 60 fps con R3 y R7, se quedan en «Alto». El criterio de
  aceptación de cada ticket lo exige medido, no supuesto.
- **Tamaño del cambio en `gpu3d.rs`** (3 260 líneas). Antes de R3 conviene sacar los pipelines a
  módulos (`gpu3d/` con `scene_pass`, `post`, `shadows`); es el primer paso de F24-03.
- **Recetas rehorneadas.** Marcar caras suaves y escribir material cambia la clave de todas las
  piezas: hay que rehornear los pilotos y la cadena (≈ 22 recetas), como en F20-07d.

---

## 3. Solución de detalle (piezas y datos)

### 3.1 Tubería espiga-campana que se vea

- Receta: caras suaves alrededor del eje con las aristas de los anillos vivas (lo que ya hace
  `plant_units.RoundShell`), bisel en el borde de la campana y de la espiga, anillo de junta en
  material de caucho (negro mate), y una **marca de inserción** en la espiga (la línea que el
  fabricante pinta) solo si el catálogo da la profundidad de inserción.
- Color: el cuerpo conserva el color por sistema; campana y junta salen un paso más oscuras por
  material, no por invento: son partes distintas del despiece (D24).
- Nivel «simple»: un anillo por tubo. Así, a 60–100 m la línea se sigue leyendo como tubos de 6 m
  y no como un cilindro continuo. Es el cambio que más acerca a lo que pidió el usuario.
- Dato: con catálogo, el largo es el del fabricante; sin catálogo y con material sin fuente
  (PEAD, fundición, asbesto-cemento, gres), la app ya avisa. El inspector debe decirlo en el
  tramo: «Largo comercial: 6,00 m · fuente: catálogo X» o «— (sin catálogo: dibujado a 6 m)».

### 3.2 Familias nuevas (recetas)

Por orden de valor para la revisión de conexiones: bombeo de agua y de saneamiento (cámara, bomba
con motor, múltiples, válvulas de succión e impulsión instanciadas de las recetas que ya existen),
llave (4 subtipos), medidor (cuerpo por subtipo con sus bridas o roscas), acometida de agua
(collarín, llave de corporación, tubo, llave de banqueta, caja) y de alcantarillado (silleta,
tubo, caja), sumidero y caja. Cada una con su ficha de familia y su contrato, como en F17 y F20:
lo que no tiene fuente se dibuja en ámbar y se dice.

### 3.3 «Modelos armados»: de dónde sale el detalle fino

Aquí está el límite honesto. Redes no inventa medidas. Un «modelo armado estilo SolidWorks» de
una válvula tiene decenas de medidas que solo conoce el fabricante. Hay tres fuentes posibles, y
las tres caben en lo que ya existe:

1. **Modelo del fabricante** (`.glb` convertido de su STEP) importado con `redes biblioteca
   importar` y la skill `redes-modelado` (F20-15). Es la vía para bombas y válvulas reales.
   Falta: que el visor respete sus materiales (R2) y un nivel reducido automático (ya existe,
   `reduced_model`).
2. **Receta con medidas del catálogo**: pernos, taladrado y cara a cara como campos nuevos del
   catálogo (D106). La receta dibuja el número de pernos que el catálogo declara, y la lista de
   materiales los cuenta con esa fuente (D112).
3. **Detalle de dibujo sin fuente, marcado**: barandas, pasarelas, volantes, bisel. Se dibuja en
   el nivel «primer plano» con la marca ámbar de siempre y **nunca entra en cantidades** (D107): la
   lista de materiales dice «sin dato» para esa pieza (D112).

La pieza propia tiene además una **segunda vía de modelado**, SolidCraft (D122), para ensamblajes
con tornillería normalizada: ver §9.

Para las plantas, el paso de esquema a armado es una **biblioteca de componentes** en
`plant_units.py` (baranda, pasarela, escalera, compuerta con vástago, vertedero, tubo de
interconexión con brida) que las recetas de unidad instancian donde el diseño declara que existen.

---

## 4. Blender e IFC

- **Escena de Blender:** materiales con metal y rugosidad (los mismos de R2); tubos por
  instancias de colección por tramo de diseño, con los tubos reales solo al pedirlos
  (`--tubos reales`); una cámara por ruta de D97 con animación de seguimiento; cielo y sol de la
  escena coherentes con los de la app. Con eso, `blender -a` da el vídeo del recorrido.
- **IFC:** un elemento por tramo de diseño con sus tubos como representación repetida;
  `IfcSurfaceStyleRendering` con rugosidad y metal además del color; y decir en docs/04 que el
  recorrido es de la app.

---

## 5. Encaje con D96 (implantación) y D97 (recorrido)

No se duplica nada: D96 y D97 dicen **qué** se muestra y **por dónde** se mueve la cámara; F24
dice **cómo se ve** y **cuánto detalle** hay. La frontera:

| Tema | D96 / D97 (docs/26, F23) | F24 (este documento) |
|---|---|---|
| Estructura enterrada en la ladera | Cota de implantación con fuente, recorte del terreno, taludes «explanación dibujada», aviso «enterrada X m» | Las sombras (R6) y la oclusión (R5) hacen que el recorte y el talud se lean; la malla de la explanación y su material propio son de F23-04; F24 solo le da entrada en la tabla de materiales de R2 y en las sombras |
| Rutas, paradas, minimapa, vuelo | Todo: topología, paradas, controles, minimapa | Lo que se ve durante el vuelo: niebla, cielo, niveles de detalle, carga progresiva de las **mallas de pieza** por delante en la ruta. F23-11 ya precarga las **teselas del terreno** a lo largo de la ruta: R12 reutiliza ese mecanismo y esa ruta, no los repite |
| Cámara | Modo y controles de recorrido | Ninguno. F24 solo expone al planificador de detalle «la cámara irá por aquí» |
| Escala de km | Minimapa (F23-10) y paradas | Nivel símbolo (R10): marcadores y rótulos de estructura en la vista lejana |
| Lo enterrado | — | Rayos X y Corte en GPU (R9): durante el recorrido se ve la red bajo el suelo con la misma calidad |

Dependencias: F24 fases 1 y 2 no dependen de F23. F24-14 (carga de piezas por delante) va
después de F23-07, F23-08 y F23-11: usa `tour::pose_at` y la precarga de teselas, y su banco es
el de F23-11 con los efectos encendidos, no uno nuevo. La explanación de F23-04 debe proyectar y
recibir sombra: se coordina en F24-08. La tanda de capturas del recorrido (F23-12) conviene
hacerla **después** de la fase 1 de F24, para no aprobar dos veces las mismas vistas.

---

## 6. Plan por fases

Tickets de rebanada vertical: cada uno termina en una captura que el usuario puede aprobar o
rechazar. Estimaciones en días de un agente con la definición de terminado de docs/18 (pruebas,
mutaciones del código tocado, doc y captura). Las capturas se hacen **sobre la cadena con terreno
y ortofoto**, no sobre fixtures.

### Fase 1 — Que lo que ya existe se vea (≈ 9 días)

Lo que más cambia la percepción con menos riesgo: no añade pases nuevos salvo el de contornos.

| Ticket | P | Días | Qué | Captura de aprobación |
|---|---|---:|---|---|
| F24-01 | P0 | 1 | **Recetas suaves**: caras suaves y aristas vivas en tubo, válvulas, pozo, codo, te, reducción, hidrante, tanque (lo de `RoundShell`); rehornear pilotos y cadena | VL-111 a 2 m en el pase 3D: el tubo es un cilindro liso, sin bandas |
| F24-02 | P0 | 2 | **Luz por píxel** (R1) y **tono** (R8): sol, hemisferio y especular; normal interpolada | La misma vista: se distingue arriba de abajo y la brida del cuerpo |
| F24-03 | P0 | 2 | **Material** (R2): tabla de materiales en `redes_bake.py`, lector de metal y rugosidad, índice por vértice; antes, partir `gpu3d.rs` en módulos | Válvula de hierro dúctil junto a tubo de PVC y pozo de hormigón: tres materiales distintos sin mirar el color |
| F24-04 | P0 | 2 | **Contornos** (R4) con id de pieza | Unión espiga-campana a 8 m: se ve la línea de la campana y el anillo |
| F24-05 | P0 | 1 | **MSAA ×4** (R3) | Tubo DN 110 a 40 m sin escalera de píxeles |
| F24-06 | P1 | 1 | **Cielo y niebla** (R7, sin entorno) | Iso de la cadena con horizonte: lo lejano se aclara |

### Fase 2 — Profundidad y lo enterrado (≈ 11 días)

| Ticket | P | Días | Qué | Captura de aprobación |
|---|---|---:|---|---|
| F24-07 | P0 | 3 | **Rayos X y Corte en la GPU** (R9); el pintor queda para `--cpu` | `valvula-VL-001` y `pozo-tubos` repetidas con Rayos X: mismas piezas, sin tinte verde ni estrías, barra de estado con los triángulos del pase |
| F24-08 | P0 | 3 | **Sombras en cascadas** (R6) | PTAP a 60 m con sol bajo: cada unidad proyecta sombra y la recibe del terreno |
| F24-09 | P1 | 2 | **SSAO** (R5) | Entrada de tubo en pozo: contacto oscuro en la unión |
| F24-10 | P1 | 1 | **Entorno para metales** (R7) | Volante y bridas con reflejo de cielo |
| F24-11 | P1 | 2 | **Escalones y medición**: orden de apagado en el controlador, filas en docs/21 para las tres clases, banco con pares alternos | Tabla de docs/21 con los objetivos de §2.3 cumplidos o el motivo |

### Fase 3 — Detalle a escala de km (≈ 10 días)

| Ticket | P | Días | Qué | Captura de aprobación |
|---|---|---:|---|---|
| F24-12 | P0 | 2 | **Nivel símbolo** (R10): marcadores y rótulos de estructura, cinta de tubo con ancho mínimo | `iso.png` repetida: cada estructura de la cadena se identifica a 3 km |
| F24-13 | P0 | 2 | **Anillo de campana en «simple»** y cilindro por tramo (R11) | Conducción a 80 m: se cuentan los tubos de 6 m |
| F24-14 | P1 | 3 | **Nivel primer plano** y **carga progresiva** (R12) por anillos y por ruta; después de F23-11 | Banco de F23-11 con los efectos encendidos: ningún cuadro > 16,6 ms en la RTX 3060; MB subidos por segundo en docs/21 |
| F24-15 | P1 | 1 | **Largo comercial y junta en el inspector** con su fuente o el aviso | Inspector de un tramo con y sin catálogo |
| F24-16 | P1 | 2 | **Explosión en la GPU** y retiro del pintor de los modos interactivos | Explosión de la válvula de aire: partes separadas con sombra |

### Fase 4 — Piezas que faltan y modelos armados (≈ 18 días, en paralelo con 2 y 3)

F24-25 (pernos y cara a cara desde el catálogo) salió de esta fase: subió a P0 y se partió en
F24-25a, F24-25b y F24-25c (fase 6, D112).

| Ticket | P | Días | Qué | Captura de aprobación |
|---|---|---:|---|---|
| F24-20 | P0 | 2 | **Tubo de primer plano**: bisel, anillo de caucho, marca de inserción con dato | Unión a 1,5 m, la captura vitrina A |
| F24-21 | P0 | 4 | **Bombeo** de agua y de saneamiento (ficha, receta, contrato) | Estación con bombas, múltiples y válvulas, con Corte |
| F24-22 | P1 | 3 | **Llave y medidor** | Caja de medidor abierta a 1 m |
| F24-23 | P1 | 3 | **Acometidas** de agua y alcantarillado | Acometida completa de la red al predio con Rayos X |
| F24-24 | P1 | 3 | **Componentes de planta** en `plant_units.py` (baranda, pasarela, escalera, compuerta, vertedero, interconexión) | Sedimentador a 15 m con pasarela y compuertas |
| F24-26 | P2 | 3 | **Sumidero, caja, dado de anclaje, tapa** | Cruce de calle con sumidero y pozo |

### Fase 5 — Entregables y pruebas (≈ 7 días)

| Ticket | P | Días | Qué | Captura de aprobación |
|---|---|---:|---|---|
| F24-17 | P1 | 3 | **Escena de Blender**: materiales, instancias por tramo, cámara por ruta | Render de EEVEE de la PTAP y vídeo corto del recorrido |
| F24-19 | P2 | 2 | **IFC**: un elemento por tramo, estilo con rugosidad y metal | La cadena en Bonsai: árbol por tramo, carga medida |
| F24-18 | P2 | 2 | **Oráculo de CPU**: rasterizador de referencia para comparar el pase en las pruebas | Prueba que falla si la luz o el material cambian sin querer |

### Fase 6 — Gemelo digital hasta el perno (D112–D120, ≈ 12 días)

Rebanadas verticales para que el perno se cuente si tiene fuente, se vea de cerca, se seleccione, se
inspeccione con su fuente (también por la CLI) y `validar` diga qué falta (§9). F24-25a y F24-25b no
dependen del render y pueden empezar ya; F24-25c va en la **misma tanda de rehorneado** que F24-01 y
F24-03; F24-27 va tras F24-04; F24-28 al final. F24-25 era un ticket P2 de 2 días de la fase 4: sube a
P0 y se parte en tres.

| Ticket | P | Días | Qué | Captura de aprobación |
|---|---|---:|---|---|
| F24-25a | P0 | 2 | **Catálogo de bridas, pernos y juntas** (D106, D116): campos opcionales por fila de `redes.catalogo/1`: junta (profundidad de inserción, diámetro exterior de campana, sección y material del anillo) y brida (norma y clase del taladrado, número, diámetro y largo de pernos, tuercas y arandelas por perno, círculo de pernos, empaque y su material, cara a cara de válvulas), cada uno con unidad y referencia; `redes importar catalogo` los valida sin rellenar; la norma de bridas del usuario entra como otro archivo de catálogo, nunca incrustada; la skill `redes-catalogo` dice dónde se leen en la ficha. Ya, sin depender del render | Sin captura (no toca la UI). Prueba: ficha de brida DN 150 PN 10 → 8 pernos con diámetro, largo y referencia; un campo sin unidad o sin referencia → `E_FMT_CAMPO` que nombra fila y clave; sin los campos nuevos el catálogo sigue siendo válido |
| F24-25b | P0 | 3 | **Despiece por unión, regla y discrepancia** (D24, D112 a–b, D113, D117, D119; después de F24-25a; **hecho 10/12**, módulo `joint_breakdown`, docs/18): las recetas dejan de declarar pernos y empaques (`build_valve.receta.json:68`, `build_flange_adapter.receta.json:26`, `build_air_valve.receta.json:30`); el despiece de cada unión bridada (dos bocas conectadas) cuenta una vez pernos, tuercas, arandelas y empaque, y el de cada junta su anillo, desde el catálogo, la norma del usuario o el plan, con fuente por línea, aunque no se dibujen; `cantidades --grupo despiece` y su CSV por especificación; lo que es dibujo sale «—» con las uniones afectadas y no suma; caras con DN o taladrado distinto → discrepancia y «—»; regla `pieza_sin_especificacion` (un hallazgo `informativo` por objeto con lo que falta y el campo del catálogo) | `--scene validar --seleccion VL-111` con el hallazgo en la tarjeta. Pruebas: válvula entre dos adaptadores bridados → cada unión cuenta 8 pernos una sola vez (falla con la suma por objeto de `breakdown.rs:603-641`); sin catálogo → «—» sin número; caras PN 10 y PN 16 → discrepancia; el interruptor «solo lo que tiene fuente» no cambia `cantidades` |
| F24-25c | P0 | 2 | **Pernos como partes instanciadas en primer plano** (D106, D114, D118; en la misma tanda de rehorneado que F24-01 y F24-03): partes del `.glb` con identidad `<código>/<parte>/<índice>`, una malla por (diámetro, largo) e instancias; solo a menos de 15 m; sin dato, proporción en ámbar | Brida de VL-111 a 0,8 m con los pernos que declara el catálogo; a 20 m, sin pernos dibujados y la misma lista de materiales |
| F24-27 | P0 | 3 | **Selección de parte, inspector y CLI** (D114, D115, D119, D120; tras F24-04): el id de pieza de los contornos (R4) da en el píxel la instancia y la parte, y el perno se resuelve en CPU; marco de esquinas (D91 a) a su tamaño; tarjeta «Parte» con especificación, cantidad, material y fuente o «dibujo, sin fuente» en ámbar; observar cita la parte, sin aprobación por perno; `--seleccion VL-111 --parte <parte>`; la CLI lista las partes de un objeto con identidad, especificación y fuente (solo lectura); un `.glb` del fabricante con tornillería fusionada y `redes_piezas` se cuenta pero no se selecciona perno a perno | Brida de VL-111 a 0,8 m con un perno seleccionado y su tarjeta. Pruebas: clic en el perno → pieza y parte, en el cuerpo → solo la pieza; contrato de la CLI con el binario real; observación con la parte en el journal |
| F24-28 | P1 | 1 | **Banco de 10⁵ pernos** (D118; al final): cuadro y memoria con 10⁵ instancias en primer plano y claves de caché por variante de brida | Fila nueva en docs/21 con la cifra, o el motivo si no cumple D108 |
| F24-29 | P1 | 1 | **Vitrina E — la brida con sus pernos** (D112; después de F24-20, F24-25b, F24-25c y F24-27): tanda en `out/f24-vitrina-e/` con su LEEME | VL-111 a 0,8 m con catálogo: pernos en acero, uno seleccionado con su fuente; sin los campos: pernos en ámbar, «dibujo, sin fuente», el hallazgo y la línea «—» de la lista de materiales, más la salida de `redes cantidades --grupo despiece --pretty`. Aprobada por el usuario |

Riesgos de la fase 6:

- **Rehornear dos veces** si F24-25c no va en la misma tanda que F24-01 y F24-03.
- **Muchos catálogos no publican pernos**: habrá muchos «—»; es la respuesta honesta (D112 b), y
  la norma de bridas del usuario (D116) los cubre cuando la trae.
- **Las variantes de brida multiplican las claves de la caché** de mallas: se mide en F24-28.

Total: ≈ 67 días de agente (55 de las fases 1–5 y 12 de la 6); con tres frentes, unas cinco semanas. La fase 1 sola (≈ 9 días) ya
cambia la impresión de «juguete».

### 6.1 Capturas vitrina (el objetivo)

Se aprueban al cerrar la fase 2 (sin piezas nuevas) y otra vez al cerrar la 4.

- **Vitrina A — la válvula con sus tubos, de cerca.** VL-111 (compuerta DN 150, hierro dúctil) a
  2 m, sol de media mañana, terreno translúcido sobre la obra. Debe verse: tubo azul liso con
  brillo a lo largo; a cada lado, una unión espiga-campana con el bisel de la campana, el anillo
  negro y la línea de contorno; bridas con sus pernos (o sin ellos y la marca ámbar, según D106 y D112);
  cuerpo de la válvula en hierro pintado, vástago y volante en acero con reflejo de cielo; sombra
  de la válvula sobre el tubo y contacto oscuro en las uniones; fondo con cielo y ladera en
  niebla suave. El inspector, al lado, con DN, material, largo comercial y junta con su fuente.
- **Vitrina B — la planta.** PTAP a 40 m y 25° de elevación, con el terreno recortado a la cota
  de implantación (D96): unidades de hormigón con sombra propia y arrojada, agua con reflejo,
  barandas y pasarelas, compuertas, tuberías de interconexión con bridas visibles, taludes
  marcados; al fondo, la conducción bajando la ladera con los tubos contables.
- **Vitrina C — en recorrido.** Un cuadro del vuelo de D97 sobre la conducción, a la altura de
  vuelo de docs/26 (25 m) y otro bajando a 8 m: la línea
  se aleja hacia la niebla, los tubos de 6 m se distinguen 80–100 m por delante, la próxima
  parada (una ventosa) ya tiene su rótulo, y el minimapa marca la posición. Acompañada de la
  cifra del banco: peor cuadro del recorrido.
- **Vitrina E — la brida con sus pernos (D112).** Se aprueba al cerrar la fase 6 (F24-29): VL-111 a
  0,8 m, con catálogo y sin él; el perno se selecciona, la tarjeta dice su especificación y su
  fuente (o «dibujo, sin fuente» en ámbar), `validar` dice qué falta y la lista de materiales lo
  cuenta o dice «—». La CLI da las mismas partes con su fuente.
- **Vitrina D — toda la cadena.** La `iso.png` de hoy repetida: cada estructura con su marcador
  y código, la red con ancho legible, cielo y horizonte.

---

## 7. Decisiones (tomadas por el usuario el 09/12)

Eran A17–A24. El usuario aprobó el 09/12 todas las recomendaciones tal como estaban: son D104–D111
en docs/22. Su dirección de gemelo digital es D112, precisada por D113–D120 (§9).

| D# (era) | Pregunta | Decisión (la recomendación) |
|---|---|---|
| D104 (A17) | ¿Se aprueba F24 y entra **antes** del release v1 (F16)? | Sí para las fases 1 y 2 (≈ 20 días): son las que responden a «se ve muy mal». Las fases 3–5 pueden repartirse, pero la vitrina A y la C deberían ser condición de v1 |
| D105 (A18) | ¿Los modos Rayos X, Corte y Explosión dejan el pintor de CPU y pasan a la GPU? | Sí. El pintor queda solo para `--cpu` y equipos sin adaptador. Es el cambio con más efecto sobre la revisión de lo enterrado |
| D106 (A19) | ¿Se amplía `redes.catalogo/1` con la geometría de la junta (profundidad de inserción, diámetro exterior de campana, sección del anillo) y de la brida (número y diámetro de pernos, círculo de pernos, cara a cara de válvulas)? | Sí, todos opcionales. Sin el dato, la receta dibuja su proporción en ámbar, como hoy; con el dato, la pieza es la del fabricante. La skill `redes-catalogo` los lee de la ficha |
| D107 (A20) | ¿Se admite **detalle de dibujo sin fuente** (pernos genéricos, barandas, volantes, bisel) en el nivel primer plano, marcado y fuera de cantidades? | Sí, con dos condiciones: marca ámbar visible e interruptor «solo lo que tiene fuente». Sin esto no hay «modelo armado» salvo con el `.glb` del fabricante |
| D108 (A21) | ¿Qué rinde como mínimo aceptable en una integrada: 60 fps con luz, material, contornos, MSAA y cielo, y sombras y oclusión solo con «Alto»? | Sí. Prometer sombras a 60 fps en la integrada sin medirlo sería inventar una cifra |
| D109 (A22) | Cuando el realismo y la **luz del rediseño** (rune-light, D88 h) no caben juntos en una integrada, ¿cuál se apaga? | La luz del rediseño: el realismo del modelo vale más que la sombra de los paneles. En dedicada conviven |
| D110 (A23) | ¿Orden de las familias nuevas: bombeo → llave y medidor → acometidas → componentes de planta → sumidero y caja? | Sí, salvo que la vitrina de alcantarillado (F16-14) necesite antes sumideros y acometidas |
| D111 (A24) | ¿La escena de Blender instancia los tubos por tramo de diseño por omisión, con los tubos reales a petición? | Sí: es lo que la hace navegable a 3 km y viable a 20 000 tramos |

---

## 8. Qué no se hace

- No se adopta FerroUI ni se cambia de framework.
- No se edita `vendor/rune`; lo que hiciera falta se pide upstream (§2.2) y hoy nada bloquea.
- No se inventan medidas: lo que no tiene fuente va marcado o no se dibuja (D107), y no se cuenta
  (D112).
- No se añade trazado de rayos, iluminación global ni texturas fotográficas de materiales: el
  salto de percepción viene de luz, sombra, contorno y borde, y cuesta diez veces menos.
- No se toca el diseño, ni cantidades, ni exportaciones: todo es presentación (D21), salvo los
  campos nuevos del catálogo (D106), las recetas nuevas, que siguen el camino de F17 y F20, y el
  conteo con fuente de pernos, empaques y anillos en la lista de materiales (D112).

---

## 9. Gemelo digital hasta el perno (D112)

Pedido del usuario el 09/12: «la idea es que salga bien el conteo de materiales y que se vea
realista la app, que sea un gemelo digital, hasta el perno pequeño tenemos que tener capacidad de
detectar».

- **Contar con fuente o no contar.** Un perno, una tuerca, una arandela, un empaque, una junta o un
  anillo entra en la lista de materiales (D24) solo si su especificación y su cantidad salen de una
  fuente: el catálogo del fabricante ampliado (D106), una norma de bridas que traiga el usuario o
  el plan. Cada línea dice su fuente.
- **Lo que es solo dibujo** (D107) se ve en ámbar y en la lista de materiales sale como «sin dato»,
  con cuántas uniones lo tienen: nunca un número inventado.
- **Detectar** es poder seleccionarlo en la vista, verlo en el inspector con su especificación y su
  fuente, pedirlo por la CLI (para agentes) y que `validar` diga qué le falta
  (`pieza_sin_especificacion`).
- Sigue sin valorar (D3), sin calcular (D4) y sin editar el diseño.

Lo precisan D113–D120 (propuesta de Fable, decididas por el usuario el 09/12):

- **Gemelo del diseño entregado** (D119): sin estado operativo, sensores ni as-built. Una parte tiene
  tres estados: con fuente (se cuenta), dibujada sin fuente (ámbar y «—»), con dato y sin dibujar
  (se cuenta igual: contar no depende de dibujar).
- **La tornillería es de la unión** (D113): dos bocas bridadas conectadas son un juego y se cuentan
  una vez; las piezas dejan de declarar sus pernos (hoy contaría doble).
- **Partes, no objetos** (D114): pernos, tuercas, arandelas, juntas, anillos, abrazaderas y anclajes
  son partes del `.glb` y del despiece con identidad `<código>/<parte>/<índice>`; ningún `Comando`
  nuevo. Una observación se ancla al objeto y cita la parte; no hay aprobación por perno (D115).
- **Norma de bridas por archivo** (D116): un catálogo que trae el usuario, nunca una tabla incrustada.
- **Caras que no cuadran** (D117): DN o taladrado distinto en una unión → discrepancia y «—».
- **Dibujar cerca, contar siempre** (D118): pernos solo a menos de 15 m, una malla por (diámetro,
  largo) e instancias; la lista sale del despiece, nunca de la GPU.
- **Modelo del fabricante con tornillería fusionada** (D120): se acepta con `redes_piezas`; se
  cuenta, pero no se selecciona perno a perno.

Tickets: fase 6 (F24-25a, F24-25b, F24-25c, F24-27, F24-28, F24-29) en §6, con sus riesgos; vitrina E
en §6.1.

Estado (10/12): F24-25a y F24-25b hechos. La lista de materiales ya cuenta la tornillería, el
empaque y el anillo por unión con su fuente o «—» (`cantidades --grupo despiece`, `data.uniones`),
marca las caras que no cuadran (`brida_discrepante`) y `validar` dice qué falta por pieza
(`pieza_sin_especificacion`); las recetas ya no declaran pernos ni empaques. Sigue F24-25c (dibujarlos).

### 9.1 SolidCraft, segunda vía para la pieza propia (D122–D126, piloto F24-30)

El usuario aprobó el 09/12 las A33–A37 (ahora D122–D126): SolidCraft 0.60.0 es la segunda vía para
piezas propias, al lado de Blender (D122); no hay importador STEP en el núcleo (D123); el BOM del CAD
es fuente de cantidad y no de especificación (D124); no reemplaza las recetas de Blender (D125); la
skill fija la versión y el `chord` (D126). Pidió «bibliotecas, modelar lo que falta, para un
detallado 10 de 10».

**Piloto (09/12, `out/piloto-solidcraft/`): pasa como vía de modelado, con dos huecos de entrega.**

- Válvula de compuerta DN 150 PN 10 como ensamblaje: cuerpo, bonete, vástago, volante, dos bridas,
  dos empaques y, por brida, 8 pernos ISO 4017 M20 × 80, 8 tuercas ISO 4032 y 16 arandelas ISO 7089
  de la biblioteca de SolidCraft. Cara a cara 210 mm (EN 558-1 serie 14, R+A J013014) y taladrado
  EN 1092-1 PN 10 (285/240/8 × 22, M20, tabla de wermac.org) con URL; el resto es dibujo y lo dice.
- `.glb` en metros, determinista (STEP y BOM también): 20 006 triángulos con `chord 0,5`, 35 266 con
  `0,2`. Unos 10 s y 254 MB de RAM.
- El BOM pasa al despiece fila a fila, sin reglas (D124); `biblioteca importar` lo da `valido` y
  `cantidades --grupo despiece` cuenta VL-111 (las arandelas, «—»: ninguna fuente dice que la unión
  las lleve).
- **Huecos** (F24-31): el `.glb` no trae `redes_parte` ni anclas (sin ellas, 72 avisos
  `W_DESPIECE_NO_DECLARADO` y la válvula en la cota de tapa); el piloto los añadió a mano. Y cada
  perno es una malla propia, sin instancias (D118).
- **Pernos y unión (D113)**: la válvula aislada lleva sus dos juegos. En una red los cuenta la unión
  (F24-25b) y la pieza los declara en `no_se_cuenta` o no los dibuja.

Siguientes: F24-31 (entrega sin editar el `.glb`), F24-32 (una planta como prueba de escala), F24-33
(biblioteca de piezas de red en SolidCraft). Guía: `skills/redes-modelado/references/solidcraft.md`.
