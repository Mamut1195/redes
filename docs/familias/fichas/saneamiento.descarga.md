# Descarga, alivio y disipación (`saneamiento.descarga` · todos sus subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.descarga` | `emisario_muro`, `emisario_talud`, `emisario_subacuatico` | sin receta (ver §7: `build_outfall` es de otra familia) | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.descarga` | `alivio_lateral`, `alivio_camara`, `rebose_tanque`, `vertedero_cresta`, `cso_reja` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.descarga` | `disipador_salto`, `disipador_tanque`, `disipador_enrocado` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |
| `saneamiento.descarga` | `pozo_infiltracion`, `descarga_emergencia` | sin receta | borrador (F20-02), pendiente de aprobación del usuario |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Una ficha para los catorce subtipos, agrupados
> en cuatro filas (entrega, alivio, disipación, otros) como en el campo `tipo_descarga`. Es la ficha
> más delgada de la serie: casi todo en estas obras es diseño hidráulico particular (D4), y las normas
> dan tipos y pocas medidas.

## 1. Qué es

Estructura en el extremo de un colector o emisario que entrega el agua al cuerpo receptor sin
erosionar el cauce [R3 §1.8, «Descarga»], o que desvía (alivia) el exceso de un sistema combinado, o
que disipa la energía de un salto.

| Grupo (`tipo_descarga`) | Qué es | Fuente |
|---|---|---|
| `emisario` | estructura de descarga que da estabilidad al conducto en la entrega a un canal, cuerpo de agua o a cielo abierto, con una estructura de disipación que evite la socavación | [R1 art. 159] |
| `emisario` subacuático | tubería que termina bajo el agua en un difusor con orificios para diluir rápido | [R2 novena parte, §3.9, §6] |
| `alivio` | estructura de rebose que desvía el excedente de aguas combinadas que no entra al interceptor | [R2 octava parte, §5.5.6]; [R3 §6.3.1, pp. 145–150]; [R1 art. 157] |
| `disipador` | estructura que baja la energía cinética del agua hasta valores que no dañen lo de aguas abajo | [R3 §5.3.22, p. 109] |

| Subtipo | Tipo de la fuente | Fuente |
|---|---|---|
| `emisario_muro` | muro de cabeza (cabezal) con la boca del tubo, alas y solera de salida | [R4 pp. 3–5] (producto) |
| `emisario_talud` | sin fuente leída con ese nombre (entrega sobre un talud con canaleta) | — |
| `emisario_subacuatico` | descarga subacuática o submarina con difusor | [R2 novena parte, §6–7] |
| `alivio_lateral` | vertedero lateral, paralelo al flujo en un lado de la alcantarilla | [R3 p. 146]; [R2 §5.5.6.2] |
| `alivio_camara` | cámara de alivio con orificio, vertedero transversal o vertedero de salto | [R3 pp. 147–150]; [R1 art. 157.3–157.4] |
| `vertedero_cresta` | vertedero transversal (pequeña presa perpendicular al flujo) | [R3 p. 147] |
| `rebose_tanque` | sin fuente leída en alcantarillado | — |
| `cso_reja` | alivio con reja | sin fuente leída propia; RAS pide rejillas antes de sifones ≤ 760 mm [R1 art. 158.7] |
| `disipador_salto` | cuenco disipador con resalto hidráulico (tipos 1 a 3 del USBR) | [R3 pp. 113–118] |
| `disipador_tanque` | disipador de pantalla (caja con pantalla colgante) o cuenco con dados | [R3 pp. 115, 123–125] |
| `disipador_enrocado` | dados disipadores en la rampa, o protección contra la erosión a la salida del cuenco | [R3 pp. 113, 131–134] |
| `pozo_infiltracion` | sin fuente leída para esta familia | — |
| `descarga_emergencia` | sin fuente leída propia; una impulsión que descarga a un cuerpo de agua pide sumergencia mínima de 0,20 m | [R1 art. 163] |

## 2. Cuándo se usa y cuándo no

- **Toda red que descarga** a canales, cuerpos de agua o a cielo abierto lleva estructura de descarga
  y de disipación [R1 art. 159]. Toda tubería de drenaje que descarga a un curso abierto debería llevar
  un cabezal que proteja y ubique el tubo y reduzca la erosión [R4 p. 3].
- **Ecuador:** no se acepta descarga cruda de un sistema sanitario o combinado a un cuerpo receptor
  [R2 novena parte, §4.3]; la descarga subacuática se usa en ríos grandes para diluir de inmediato
  [R2 §6.1].
- **Alivios:** en sistemas combinados, en época seca todo el caudal pasa al interceptor y en lluvia se
  desvía solo el exceso [R2 octava parte, §5.5.6.2]; los más usuales son vertedero lateral,
  transversal, orificio, vertedero de salto y sifón aliviadero, con factor de seguridad contra el
  taponamiento [R3 §6.3.1, p. 145]. El vertedero transversal, el de salto y el sifón se emplean sobre
  todo en conductos pequeños [R3 pp. 147, 150].
- **Disipadores:** donde las velocidades superan las admisibles por las pendientes fuertes [R3 p. 109].
  Cuenco tipo 1 para números de Froude de 2,5 a 4,5; tipo 2 (con dados) para Froude > 4,5 y
  velocidades < 18 m/s; tipo 3 para más de 18 m/s [R3 pp. 113–117]. Pantalla para Froude ≤ 9
  [R3 p. 123]. Dados disipadores en caídas pequeñas y medianas, frecuentes en descargas a cauces
  abiertos [R3 pp. 131, 135].

**No es este subtipo:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| El río, la quebrada o el mar como objeto, con el cabezal de la receta `build_outfall` | — | `comun.cuerpo_receptor` (ver P1) |
| Caída dentro de un pozo | [R1 art. 155] | `saneamiento.pozo` · `caida_*` |
| Disipador dentro de un pozo (velocidad de entrada > 5 m/s) | [R1 art. 154.8] | `saneamiento.pozo` · `disipador` |
| Cámara de descarga de una impulsión dentro de la red | [R1 art. 163] | sin subtipo (preguntar) |

**Pistas para el agente de ingesta:** nodo final de la red (SWMM *Outfall*, Civil 3D *Structure* de
tipo *headwall*), nodo con vertedero en un combinado (SWMM *Divider* o *Weir*), o nota «descarga»,
«cabezal», «aliviadero», «CSO», «difusor», «disipador». El agente no elige el tipo de disipador ni de
alivio: usa el de la entrega y, si no viene, **pregunta**. `tipo_descarga` (requerido) se toma del
grupo del subtipo; si no cuadra, discrepancia.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Cabezal (muro de cabeza) con la boca del tubo | concreto reforzado prefabricado | vaciado en sitio; GRC ligero en tamaños pequeños | [R4 pp. 3–5, 21] |
| Alas (muros de ala) | concreto | rectas, horizontales o achaflanadas | [R4 web]; [R3 p. 134] |
| Solera o vertedero de salida (zampeado) | concreto | — | [R4 web] |
| Protección contra la erosión a la salida | — | enrocado | [R3 p. 113]; [R1 art. 159] |
| Válvula de clapeta o antirretorno | clapeta; válvula de pico de pato 100 % elastómero | compuerta (penstock) | [R4 pp. 3, 18–19]; [R5] |
| Rejilla de protección | acero galvanizado o inoxidable (cerrada, inclinada o acodada) | — | [R4 p. 20] |
| Barandas, escaleras | — | — | [R4 pp. 18–19] |
| Vertedero de placa (alivio de salto) | placa de acero ajustable | — | [R3 p. 150] |
| Dados disipadores | concreto | — | [R3 pp. 131–134] |
| Pantalla colgante (disipador de pantalla) | concreto | — | [R3 p. 123] |
| Difusor (subacuático) | — | ramificado en aguas con marea | [R2 novena parte, §6.3] |
| Tapa de inspección y escalera (cámara de alivio) | escalera anticorrosiva permanente o móvil | — | [R1 art. 157.3] |

## 4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Cámara de alivio circular: Ø interior | ≥ 1,20 m | [R1 art. 157.4] |
| Cámara de alivio rectangular: entre muros opuestos | ≥ 1,20 m; entre muros internos ≥ 0,30 m | [R1 art. 157.4] |
| Acceso a la cámara de alivio | ≥ 0,60 m de diámetro o de lado | [R1 art. 157.3] |
| Factor de dilución del alivio | ≥ 5 a 1 (caudal de lluvia sobre caudal medio de aguas residuales) | [R1 art. 157.1] (cálculo, D4) |
| Descarga subacuática: velocidad | 0,6 a 0,9 m/s a caudal medio; ≤ 3 m/s a caudal máximo horario | [R2 novena parte, §6.2] (cálculo, D4) |
| Aberturas del difusor | Ø 75 a 250 mm, alternadas a ambos lados, separadas «entre 2,5 mm [sic] y 4,5 m» | [R2 §6.4] |
| Sumergencia de una impulsión que descarga a un cuerpo de agua | ≥ 0,20 m | [R1 art. 163] |
| Dados disipadores: alto del dado | ≈ 0,9 × tirante crítico | [R3 p. 133] |
| Dados disipadores: ancho y separación | iguales, entre hb y 1,5 hb; filas a menos de 2 hb y no más de 1,80 m; mínimo cuatro filas | [R3 pp. 133–134] |
| Dados disipadores: espesor arriba | > 20 cm y ≤ 25 cm | [R3 p. 134] |
| Dados disipadores: muros | alto ≈ 3 × alto del dado | [R3 p. 134] |
| Umbral de control | ranura de 15 cm; radio ≤ 2,7 m, frecuente 1,80 m | [R3 p. 133] |
| Disipador de pantalla: tubo de entrada | horizontal al final en ≥ 3 diámetros; diámetro para 3,6 m/s a tubo lleno | [R3 p. 124] |
| Cabezal prefabricado H3C (producto) | tubo ≤ 300 mm ID; muro trasero de 800 mm; ≈ 540 kg | [R4 p. 4] |
| Cabezal prefabricado H6C (producto) | tubo ≤ 600 mm ID; muro trasero de 1,10 / 1,55 / 2,05 m; ≈ 1150 / 1400 / 1650 kg | [R4 p. 5] |
| Boca del tubo sobre el vertedero (producto) | 100 a 150 mm sobre el vertedero de salida, de serie | [R4 web] |
| Válvula de pico de pato (producto) | Ø 100 a 2550 mm | [R5] |

## 5. Cómo se construye

Sin fuente leída con los pasos de obra de un cabezal vaciado en sitio. El prefabricado se coloca de
una pieza con puntos de izaje en las alas; en unidades altas se anclan al terreno con ángulos de
acero galvanizado de 50 × 50 mm hincados a los lados del tubo y unidos al muro con varillas roscadas
de hasta 3000 mm; luego se rellena [R4 p. 20]. Clapetas, compuertas y rejillas pueden venir montadas
de fábrica; el tamaño del marco de la clapeta limita el diámetro del tubo [R4 p. 3]. La válvula de pico
de pato se monta sobre el tubo con abrazadera, con brida o con placa de acero al cabezal [R5]. Los
difusores marinos no deben quedar al aire con la marea [R2 novena parte, §7.3.1]. Los dados
disipadores se construyen con la cara de aguas arriba normal al piso de la rápida; muros de ala al
final y, si el cauce se degrada, tablestaca bajo la solera [R3 p. 134].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Grupo | `tipo_descarga` (emisario, alivio, rebose, disipador) | sí (requerido) | `—`; discrepancia si no cuadra con el subtipo |
| Cota de entrega | `cota_entrega` | sí (requerido) | sin cota no se coloca |
| Diámetro del tubo que llega | `diametro` (mm) | sí (`emisario_muro`, `pozo_infiltracion`, `descarga_emergencia`) | `—`; hoy el respaldo usa `diametro_nominal` o 200 mm (ver P2) |
| Cuerpo receptor | `cuerpo_receptor` | no | `—` |
| Alto del muro | `altura_muro` | sí (`emisario_muro`) | `—` |
| Canaleta y talud | `longitud_canaleta`, `talud` | sí (`emisario_talud`) | `—` |
| Tramo subacuático y orificios | `longitud_subacuatica`, `numero_orificios`, `diametro_orificio` | sí (`emisario_subacuatico`) | `—` |
| Vertedero | `longitud_vertedero`, `cota_cresta`, `tipo_cresta`, `altura_cresta` | sí (alivios y vertedero) | `—` |
| Control y salida del alivio | `tipo_control`, `diametro_salida` | sí (`alivio_camara`) | `—` |
| Rebose | `tipo_rebose` | sí (`rebose_tanque`) | `—` |
| Poza y salto | `altura_caida`, `largo_poza`, `ancho_poza` | sí (`disipador_salto`) | `—` |
| Tanque y dados | `largo_tanque`, `ancho_tanque`, `numero_dados` | sí (`disipador_tanque`) | `—` |
| Enrocado | `largo_enrocado`, `ancho_enrocado`, `espesor_enrocado` | sí (`disipador_enrocado`) | `—` |
| Pozo de infiltración | `diametro`, `profundidad`, `area_infiltracion` | sí | `—` |
| Válvula | `tipo_valvula` | no | `—` |
| Reja | `longitud_reja`, `abertura_reja`, `numero_barras` | sí (`cso_reja`) | `—` |
| Alas, espesor del cabezal, largo y espesor de la solera | **no existen** en esta familia (sí en `comun.cuerpo_receptor`) | sí para el cabezal | — (ticket P1) |

## 7. Medidas de la receta: clase y origen

No hay receta de Blender para esta familia. La receta `build_outfall` existe, pero es de
`comun.cuerpo_receptor` (subtipos `rio` y `quebrada`) y dibuja el cabezal y el zampeado con los
atributos `ancho_cabezal`, `altura_cabezal`, `espesor_cabezal`, `longitud_zampeado` y
`espesor_zampeado`; deja aleros y protección del cauce como `sin_dato`. Esta familia se dibuja con la
pieza de respaldo `crates/redes-core/src/parts.rs`, función `descarga` (llamada desde `single_piece`
en `view.rs` con `diametro_nominal`, mínimo 250 mm), igual para los catorce subtipos:

| Parámetro del respaldo | Origen hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| Ancho del cabezal | 3 × DN (DN ≥ 0,25 m) | dato del diseño | 0,75 m con DN 250 | sin fuente para la regla; no usa `diametro` | — |
| Cabezal: espesor × alto | fijo 0,45 × 1,5 m | dato del diseño (`altura_muro`) | — | muro trasero 0,8–2,05 m en el producto; no usa `altura_muro` | [R4 pp. 4–5] |
| Alas | prismas inclinados fijos, 1,1 m de alto | adaptable al sitio | — | hay alas en el producto y en las fuentes; medidas sin fuente | [R4]; [R3 p. 134] |
| Losa de fondo («disipador») | 1,6 × ancho × 1,6 m × 0,25 m | dato del diseño | — | sin fuente; no usa `largo_poza`, `largo_enrocado`, etc. | — |
| Vertedero, cámara de alivio, dados, pantalla, difusor, reja, válvula | no se dibujan | dato del diseño / forma de catálogo | — | — | [R1 art. 157]; [R2 §6]; [R3 pp. 113–150] |

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P1 | El cabezal está en dos familias: `saneamiento.descarga` (respaldo fijo) y `comun.cuerpo_receptor` (receta `build_outfall` con atributos) | — | **pregunta abierta**: ¿el cabezal es del nodo de descarga (y `build_outfall` pasa a esta familia, `emisario_muro`) o del cuerpo receptor? |
| P2 | El respaldo usa `diametro_nominal` (que esta familia no declara) en vez de `diametro` | — | leer `diametro`; si falta, `sin_dato` |
| P3 | Los catorce subtipos se dibujan igual | [R3 §5.3.22, §6.3.1]; [R2 §6] | recetas por grupo: cabezal con alas (emisario), cámara con vertedero u orificio (alivio), cuenco o rampa con dados o pantalla (disipador), con los atributos que ya existen |
| P4 | No se dibujan clapeta, compuerta, rejilla ni válvula de pico de pato | [R4 pp. 3, 18–20]; [R5] | componentes opcionales con forma de catálogo del fabricante (D22), activados por `tipo_valvula` |
| P5 | La protección del cauce (enrocado) queda fuera del dibujo | [R1 art. 159]; [R3 p. 113] | `disipador_enrocado` como pieza propia; en los demás, componente `sin_dato` como hace `build_outfall` |
| P6 | `emisario_talud`, `rebose_tanque`, `cso_reja` y `pozo_infiltracion` sin fuente leída | — | **pregunta abierta**: ¿se mantienen? `pozo_infiltracion` parece de saneamiento en sitio (RAS art. 178), no de descarga |
| P7 | Caída vórtice, pozo de bandejas y escalones tipo Chanson no tienen subtipo | [R3 pp. 110–112, 125–130] | **pregunta abierta** (también en la ficha de pozos de caída) |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Resolución 0330 de 2017 (RAS) | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 08/06/2017, texto compilado | arts. 154.8, 155, 157, 158.7, 159, 163 | https://normas.cra.gov.co/gestor/docs/resolucion_minviviendact_0330_2017.htm |
| R2 | CPE INEN 5 Parte 9-1:1992 | INEN, Ecuador | primera edición, 1992 (copia de Public.Resource.Org) | octava parte §5.5.6 (p. impresa 197); novena parte §3.9, §4.3, §6, §7.3 (pp. impresas 199–207) | https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf |
| R3 | Normas de diseño de sistemas de alcantarillado para la EMAAP-Q | EMAAP-Q, Quito, Ecuador | 2009, primera edición | §1.8 «Descarga»; §5.3.22 (pp. 109–135); §6.3.1 (pp. 145–150) | https://www.aguaquito.gob.ec/Alojamientos/PROYECTO%20LA%20MERCED/ANEXO%202%20NORMAS_ALCANTARILLADO_EMAAP.pdf |
| R4 | Standard Precast Concrete Headwalls (folleto) y página «Standard Precast Concrete Headwalls» | Althon Ltd, Reino Unido | folleto 2018; página consultada 30/11/2026 («[R4 web]») | folleto pp. 3–5, 18–21; página: gama, alas, boca del tubo | https://content.althon.co.uk/uploads/datasheets/Althon_Standard_Precast_Concrete_Headwalls_Brochure_2018.pdf ; https://althon.co.uk/products/standard-precast-concrete-headwalls/ |
| R5 | Tideflex Check Valve Series TF-1 (página de producto del distribuidor) | Althon Ltd, Reino Unido | página sin fecha, consultada 30/11/2026 | descripción, tamaños, materiales, montaje | https://althon.co.uk/products/tideflex-check-valve-series-tf-1/detail/ |

**Fuentes pendientes:**

- Perú: la OS.070 no trata estructuras de descarga ni aliviaderos; no se buscó otra norma peruana.
- Ficha original de Tideflex (Red Valve) con dimensiones: solo se hallaron copias en Scribd y
  catálogos de terceros; R5 es la página del distribuidor.
- Un cabezal de descarga de fabricante latinoamericano o un detalle tipo de empresa de agua de la
  región (EMAAP-Q no trae dibujo de cabezal): no se halló. R4 es un fabricante del Reino Unido (BS EN
  15258).
- USBR, *Design of Small Canal Structures* (1978), al que remite EMAAP-Q para cuencos y dados: no se
  leyó.
- RAS art. 178 (pozos de absorción) no se leyó para `pozo_infiltracion`.
