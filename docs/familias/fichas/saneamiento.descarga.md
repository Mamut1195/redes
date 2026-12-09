# Descarga, alivio y disipación (`saneamiento.descarga` · todos sus subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.descarga` | `emisario_muro` | `tools/blender/build_outfall.receta.json` | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.descarga` | `emisario_talud` (sin fuente), `emisario_subacuatico` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.descarga` | `alivio_lateral`, `alivio_camara`, `vertedero_cresta`, `cso_reja` (sin fuente) | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.descarga` | `disipador_salto`, `disipador_tanque`, `disipador_enrocado` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.descarga` | `descarga_emergencia` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |

**Fuente de producto:** las únicas son [R4] y [R5], de Althon (Reino Unido; cabezales según BS EN
15258); no hay fuente de producto regional (ver «Fuentes pendientes»).

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Una ficha para los once subtipos, partida en
> cuatro grupos con su propio título (A emisario, B alivio, C disipador, D otros), como en el campo
> `tipo_descarga`; lo común va en §0 y las fuentes en §9. Es la ficha más delgada de la serie: casi
> todo en estas obras es diseño hidráulico particular (D4), y las normas dan tipos y pocas medidas.
>
> Decidido por el consejo (30/11), ratificado por el usuario el 09/12: el cabezal de descarga es
> obra de alcantarillado y vive en `saneamiento.descarga` · `emisario_muro`, con la receta
> `build_outfall`; `comun.cuerpo_receptor` es solo el cuerpo de agua que recibe y no tiene receta. Se
> quitaron `pozo_infiltracion` (es saneamiento en sitio) y `rebose_tanque` (duplica la familia de
> tanques). `emisario_talud` y `cso_reja` se mantienen, marcados «(sin fuente)» en la etiqueta del
> registro.

## 0. Común a los cuatro grupos

**Qué es.** Estructura en el extremo de un colector o emisario que entrega el agua al cuerpo receptor
sin erosionar el cauce [R3 §1.8, «Descarga»], o que desvía (alivia) el exceso de un sistema
combinado, o que disipa la energía de un salto.

| Grupo (`tipo_descarga`) | Qué es | Fuente |
|---|---|---|
| `emisario` | estructura de descarga que da estabilidad al conducto en la entrega a un canal, cuerpo de agua o a cielo abierto, con una estructura de disipación que evite la socavación | [R1 art. 159] |
| `emisario` subacuático | tubería que termina bajo el agua en un difusor con orificios para diluir rápido | [R2 novena parte, §3.9, §6] |
| `alivio` | estructura de rebose que desvía el excedente de aguas combinadas que no entra al interceptor | [R2 octava parte, §5.5.6]; [R3 §6.3.1, pp. 145–150]; [R1 art. 157] |
| `disipador` | estructura que baja la energía cinética del agua hasta valores que no dañen lo de aguas abajo | [R3 §5.3.22, p. 109] |

**No es esta familia:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| El río, la quebrada o el mar como objeto (sin cabezal ni receta) | — | `comun.cuerpo_receptor` |
| Caída dentro de un pozo | [R1 art. 155] | `saneamiento.pozo` · `caida_*` |
| Disipador dentro de un pozo (velocidad de entrada > 5 m/s) | [R1 art. 154.8] | `saneamiento.pozo` · `disipador` |
| Cámara de descarga de una impulsión dentro de la red | [R1 art. 163] | sin subtipo (preguntar) |
| Pozo de infiltración o de absorción (saneamiento en sitio) | — | ninguno en esta familia (se quitó `pozo_infiltracion`): el agente **pregunta** |
| Rebose de un tanque | — | la familia de tanques, no esta |

**Pistas para el agente de ingesta:** nodo final de la red (SWMM *Outfall*, Civil 3D *Structure* de
tipo *headwall*), nodo con vertedero en un combinado (SWMM *Divider* o *Weir*), o nota «descarga»,
«cabezal», «aliviadero», «CSO», «difusor», «disipador». El agente no elige el tipo de disipador ni de
alivio: usa el de la entrega y, si no viene, **pregunta**. `tipo_descarga` (requerido) se toma del
grupo del subtipo; si no cuadra, discrepancia. Un cabezal (*headwall*) es `emisario_muro`; el río al
que entrega, si la entrega lo trae, es un `comun.cuerpo_receptor` aparte.

**Datos comunes que trae el diseño:**

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Grupo | `tipo_descarga` (emisario, alivio, rebose, disipador) | sí (requerido) | `—`; discrepancia si no cuadra con el subtipo |
| Cota de entrega | `cota_entrega` | sí (requerido) | sin cota no se coloca |
| Cuerpo receptor | `cuerpo_receptor` (texto) | no | `—` |
| Válvula | `tipo_valvula` | no | `—` |

**Partes comunes (válvulas):**

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Válvula de clapeta o antirretorno | clapeta; válvula de pico de pato 100 % elastómero | compuerta (penstock) | [R4 pp. 3, 18–19]; [R5] |
| Válvula de pico de pato (producto) | Ø 100 a 2550 mm | — | [R5] |

**Datos de cálculo: el diseñador los declara; la app no los usa** (D4). Las fuentes dan criterios de
diseño hidráulico que explican de dónde salen las dimensiones de la entrega, pero no son medidas de la
pieza: factor de dilución del alivio [R1 art. 157.1]; velocidades de la descarga subacuática
[R2 novena parte, §6.2]; elección del cuenco disipador por número de Froude y velocidad (tipos 1 a 3
del USBR) [R3 pp. 113–117] y de la pantalla por Froude [R3 p. 123]; dimensionamiento de los dados
disipadores (alto respecto del tirante crítico, ancho, separación y filas, espesor, alto de los muros,
umbral de control) [R3 pp. 133–134]; y tubo de entrada del disipador de pantalla (largo horizontal y
velocidad a tubo lleno) [R3 p. 124].

## A. Emisario (`emisario_muro`, `emisario_talud`, `emisario_subacuatico`)

### A1. Qué es

| Subtipo | Tipo de la fuente | Fuente |
|---|---|---|
| `emisario_muro` | muro de cabeza (cabezal) con la boca del tubo, alas y solera de salida (zampeado) | [R4 pp. 3–5] (producto) |
| `emisario_talud` | **sin fuente** leída con ese nombre (entrega sobre un talud con canaleta) | — |
| `emisario_subacuatico` | descarga subacuática o submarina con difusor | [R2 novena parte, §6–7] |

### A2. Cuándo se usa y cuándo no

- **Toda red que descarga** a canales, cuerpos de agua o a cielo abierto lleva, según [R1 art. 159],
  estructura de descarga y de disipación. Según [R4 p. 3], toda tubería de drenaje que descarga a un
  curso abierto lleva un cabezal que proteja y ubique el tubo y reduzca la erosión.
- **Ecuador:** según [R2 novena parte, §4.3], no se acepta descarga cruda de un sistema sanitario o
  combinado a un cuerpo receptor; la descarga subacuática se usa en ríos grandes para diluir de
  inmediato [R2 §6.1].

### A3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Cabezal (muro de cabeza) con la boca del tubo | concreto reforzado prefabricado | vaciado en sitio; GRC ligero en tamaños pequeños | [R4 pp. 3–5, 21] |
| Alas (muros de ala) | concreto | rectas, horizontales o achaflanadas | [R4 web]; [R3 p. 134] |
| Solera o vertedero de salida (zampeado) | concreto | — | [R4 web] |
| Protección contra la erosión a la salida | — | enrocado | [R3 p. 113]; [R1 art. 159] |
| Rejilla de protección | acero galvanizado o inoxidable (cerrada, inclinada o acodada) | — | [R4 p. 20] |
| Barandas, escaleras | — | — | [R4 pp. 18–19] |
| Difusor (subacuático) | — | ramificado en aguas con marea | [R2 novena parte, §6.3] |

### A4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Cabezal prefabricado H3C (producto) | tubo ≤ 300 mm ID; muro trasero de 800 mm; ≈ 540 kg | [R4 p. 4] |
| Cabezal prefabricado H6C (producto) | tubo ≤ 600 mm ID; muro trasero de 1,10 / 1,55 / 2,05 m; ≈ 1150 / 1400 / 1650 kg | [R4 p. 5] |
| Boca del tubo sobre el vertedero (producto) | 100 a 150 mm sobre el vertedero de salida, de serie | [R4 web] |
| Aberturas del difusor | Ø 75 a 250 mm, alternadas a ambos lados | [R2 §6.4] |

### A5. Cómo se construye

Sin fuente leída con los pasos de obra de un cabezal vaciado en sitio. El prefabricado se coloca de
una pieza con puntos de izaje en las alas; en unidades altas se anclan al terreno con ángulos de
acero galvanizado de 50 × 50 mm hincados a los lados del tubo y unidos al muro con varillas roscadas
de hasta 3000 mm; luego se rellena [R4 p. 20]. Clapetas, compuertas y rejillas pueden venir montadas
de fábrica; el tamaño del marco de la clapeta limita el diámetro del tubo [R4 p. 3]. La válvula de pico
de pato se monta sobre el tubo con abrazadera, con brida o con placa de acero al cabezal [R5]. Según
[R2 novena parte, §7.3.1], los difusores marinos no quedan al aire con la marea.

### A6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Diámetro del tubo que llega | `diametro` (mm) y la conexión del tramo | sí (`emisario_muro`) | `—` |
| Alto del cabezal (muro) | `altura_muro` | sí (`emisario_muro`) | `—` |
| Ancho y espesor del cabezal | `ancho_cabezal`, `espesor_cabezal` | sí para el cabezal | `—`; la receta no inventa |
| Largo y espesor del zampeado | `longitud_zampeado`, `espesor_zampeado` | sí para el zampeado | `—` |
| Material del cuerpo | `material` | no | `—` |
| Alas y protección del cauce | **no existen** | no | `sin_dato` en el despiece (ticket P5) |
| Canaleta y talud | `longitud_canaleta`, `talud` | sí (`emisario_talud`) | `—` |
| Tramo subacuático y orificios | `longitud_subacuatica`, `numero_orificios`, `diametro_orificio` | sí (`emisario_subacuatico`) | `—` |

### A7. Medidas de la receta: clase y origen

`emisario_muro` se hornea con `tools/blender/build_outfall.receta.json` (decidido por el consejo
(30/11), ratificado por el usuario el 09/12; antes la receta era de `comun.cuerpo_receptor`). En
la cadena de demostración el cabezal es el objeto DS-001. `emisario_talud` y `emisario_subacuatico`
no tienen receta y se dibujan con la pieza de respaldo (ver D7).

| Parámetro de la receta | `desde` hoy | Clase | Valor de la receta | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| `subtype` | `subtipo` | dato del diseño | — | — | — |
| `headwall_width_m` | `atributo` `ancho_cabezal` | dato del diseño | — | sin fuente de rango | — |
| `headwall_height_m` | `atributo` `altura_muro` | dato del diseño | — | muro trasero 0,8–2,05 m en el producto | [R4 pp. 4–5] |
| `headwall_thickness_m` | `atributo` `espesor_cabezal` | dato del diseño | — | sin fuente de rango | — |
| `apron_length_m` | `atributo` `longitud_zampeado` | dato del diseño | — | sin fuente de rango | [R4 web] (existe el vertedero de salida) |
| `apron_thickness_m` | `atributo` `espesor_zampeado` | dato del diseño | — | sin fuente de rango | — |
| `body_material` | `atributo` `material` | dato del diseño | — | concreto [R4] | [R4 pp. 3–5] |
| `connections` | `conexiones` (tubo que llega) | dato del diseño | — | — | — |
| Despiece `cabezal`, `zampeado` | volumen | dato del diseño | — | — | [R4] |
| Despiece `aleros`, `proteccion_cauce` | `sin_dato` | adaptable al sitio | — | hay alas y enrocado en las fuentes; sin atributo | [R4]; [R3 pp. 113, 134]; [R1 art. 159] |

### A8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P1 | El cabezal estaba en dos familias: `saneamiento.descarga` (respaldo fijo) y `comun.cuerpo_receptor` (receta `build_outfall`) | — | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. El cabezal es `saneamiento.descarga` · `emisario_muro` con `build_outfall`; `comun.cuerpo_receptor` sin receta |
| P5 | Alas y protección del cauce (enrocado) quedan como `sin_dato` | [R1 art. 159]; [R3 p. 113]; [R4] | atributos para las alas; `disipador_enrocado` como pieza propia (C8) |
| P8 | `emisario_subacuatico` no dibuja el tramo ni el difusor | [R2 novena parte, §6] | receta con el tramo y los orificios desde sus atributos |

## B. Alivio (`alivio_lateral`, `alivio_camara`, `vertedero_cresta`, `cso_reja`)

### B1. Qué es

| Subtipo | Tipo de la fuente | Fuente |
|---|---|---|
| `alivio_lateral` | vertedero lateral, paralelo al flujo en un lado de la alcantarilla | [R3 p. 146]; [R2 §5.5.6.2] |
| `alivio_camara` | cámara de alivio con orificio, vertedero transversal o vertedero de salto | [R3 pp. 147–150]; [R1 art. 157.3–157.4] |
| `vertedero_cresta` | vertedero transversal (pequeña presa perpendicular al flujo) | [R3 p. 147] |
| `cso_reja` | alivio con reja: **sin fuente** propia leída; RAS pide rejillas antes de sifones ≤ 760 mm | [R1 art. 158.7] |

### B2. Cuándo se usa y cuándo no

En sistemas combinados, en época seca todo el caudal pasa al interceptor y en lluvia se desvía solo
el exceso [R2 octava parte, §5.5.6.2]. Según [R3 §6.3.1, p. 145], los más usuales son vertedero
lateral, transversal, orificio, vertedero de salto y sifón aliviadero. El vertedero transversal, el de
salto y el sifón se emplean sobre todo en conductos pequeños [R3 pp. 147, 150].

### B3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Vertedero de placa (alivio de salto) | placa de acero ajustable | — | [R3 p. 150] |
| Tapa de inspección y escalera (cámara de alivio) | escalera anticorrosiva permanente o móvil | — | [R1 art. 157.3] |

### B4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Cámara de alivio circular: Ø interior | ≥ 1,20 m | [R1 art. 157.4] |
| Cámara de alivio rectangular: entre muros opuestos | ≥ 1,20 m; entre muros internos ≥ 0,30 m | [R1 art. 157.4] |
| Acceso a la cámara de alivio | ≥ 0,60 m de diámetro o de lado | [R1 art. 157.3] |

### B5. Cómo se construye

Sin fuente leída con pasos de obra propios.

### B6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Vertedero | `longitud_vertedero`, `cota_cresta`, `tipo_cresta`, `altura_cresta` | sí (alivios y vertedero) | `—` |
| Control y salida del alivio | `tipo_control`, `diametro_salida` | sí (`alivio_camara`) | `—` |
| Reja | `longitud_reja`, `abertura_reja`, `numero_barras` | sí (`cso_reja`) | `—` |

### B7. Medidas de la receta

Sin receta: pieza de respaldo (ver D7). Tickets: los comunes de D8.

## C. Disipador (`disipador_salto`, `disipador_tanque`, `disipador_enrocado`)

### C1. Qué es

| Subtipo | Tipo de la fuente | Fuente |
|---|---|---|
| `disipador_salto` | cuenco disipador con resalto hidráulico (tipos 1 a 3 del USBR) | [R3 pp. 113–118] |
| `disipador_tanque` | disipador de pantalla (caja con pantalla colgante) o cuenco con dados | [R3 pp. 115, 123–125] |
| `disipador_enrocado` | dados disipadores en la rampa, o protección contra la erosión a la salida del cuenco | [R3 pp. 113, 131–134] |

### C2. Cuándo se usa y cuándo no

Donde las velocidades superan las admisibles por las pendientes fuertes [R3 p. 109]. Dados
disipadores en caídas pequeñas y medianas, frecuentes en descargas a cauces abiertos
[R3 pp. 131, 135]. El tipo de cuenco y su dimensionamiento son cálculo hidráulico (nota de §0).

### C3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Dados disipadores | concreto | — | [R3 pp. 131–134] |
| Pantalla colgante (disipador de pantalla) | concreto | — | [R3 p. 123] |
| Protección contra la erosión a la salida | — | enrocado | [R3 p. 113] |

### C4. Rangos habituales

Sin medidas de la pieza que no sean de cálculo: lo que dan las fuentes está en la nota de §0.

### C5. Cómo se construye

Según [R3 p. 134], los dados disipadores se construyen con la cara de aguas arriba normal al piso de
la rápida, con muros de ala al final y, si el cauce se degrada, tablestaca bajo la solera.

### C6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Poza y salto | `altura_caida`, `largo_poza`, `ancho_poza` | sí (`disipador_salto`) | `—` |
| Tanque y dados | `largo_tanque`, `ancho_tanque`, `numero_dados` | sí (`disipador_tanque`) | `—` |
| Enrocado | `largo_enrocado`, `ancho_enrocado`, `espesor_enrocado` | sí (`disipador_enrocado`) | `—` |

### C7. Medidas de la receta

Sin receta: pieza de respaldo (ver D7).

### C8. Tickets propuestos

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P7 | Caída vórtice, pozo de bandejas y escalones tipo Chanson no tienen subtipo | [R3 pp. 110–112, 125–130] | ver los tickets P5 y P6 de la ficha de pozos de caída ([saneamiento.pozo.caida.md](saneamiento.pozo.caida.md)) |

## D. Otros (`descarga_emergencia`)

### D1. Qué es

| Subtipo | Tipo de la fuente | Fuente |
|---|---|---|
| `descarga_emergencia` | sin fuente leída propia; una impulsión que descarga a un cuerpo de agua lleva sumergencia mínima de 0,20 m según la fuente | [R1 art. 163] |

### D2, D3, D5. Cuándo se usa, partes y cómo se construye

Sin fuente leída propia; las válvulas están en §0.

### D4. Rangos habituales

| Medida | Según la fuente | Fuente |
|---|---|---|
| Sumergencia de una impulsión que descarga a un cuerpo de agua | ≥ 0,20 m | [R1 art. 163] |

### D6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Diámetro del tubo que llega | `diametro` (mm) | sí | `—`; hoy el respaldo usa `diametro_nominal` o 200 mm (ver P2) |
| Válvula | `tipo_valvula` | sí | `—` |

### D7. Pieza de respaldo (todos los subtipos sin receta, grupos A a D)

Los subtipos sin receta se dibujan con la pieza de respaldo `crates/redes-core/src/parts.rs`, función
`descarga` (llamada desde `single_piece` en `view.rs` con su DN: `diametro_nominal` o `diametro`, si
no el común a sus tramos, D36 b; sin DN, símbolo «sin dato»; sin mínimo desde RD-M10, D45 f), igual
para todos:

| Parámetro del respaldo | Origen hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| Ancho del cabezal | 3 × DN declarado (sin los mínimos de 250 mm en la vista ni de 0,15 m en parts.rs, RD-M10) | dato del diseño | 0,90 m con DN 300 | sin fuente para la regla 3 × DN (RD-M10b) | — |
| Cabezal: espesor × alto | fijo 0,45 × 1,5 m | dato del diseño (`altura_muro`) | — | muro trasero 0,8–2,05 m en el producto; no usa `altura_muro` | [R4 pp. 4–5] |
| Alas | prismas inclinados fijos, 1,1 m de alto | adaptable al sitio | — | hay alas en el producto y en las fuentes; medidas sin fuente | [R4]; [R3 p. 134] |
| Losa de fondo («disipador») | 1,6 × ancho × 1,6 m × 0,25 m | dato del diseño | — | sin fuente; no usa `largo_poza`, `largo_enrocado`, etc. | — |
| Vertedero, cámara de alivio, dados, pantalla, difusor, reja, válvula | no se dibujan | dato del diseño / forma de catálogo | — | — | [R1 art. 157]; [R2 §6]; [R3 pp. 113–150] |

### D8. Tickets propuestos (comunes)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P2 | El respaldo usa `diametro_nominal` (que esta familia no declara) en vez de `diametro` | — | leer `diametro`; si falta, `sin_dato` |
| P3 | Los subtipos sin receta se dibujan igual | [R3 §5.3.22, §6.3.1]; [R2 §6] | recetas por grupo: cámara con vertedero u orificio (alivio), cuenco o rampa con dados o pantalla (disipador), con los atributos que ya existen |
| P4 | No se dibujan clapeta, compuerta, rejilla ni válvula de pico de pato | [R4 pp. 3, 18–20]; [R5] | componentes opcionales con forma de catálogo del fabricante (D22), activados por `tipo_valvula` |
| P6 | `emisario_talud` y `cso_reja` sin fuente leída | — | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. Se mantienen con «(sin fuente)» en la etiqueta; `pozo_infiltracion` y `rebose_tanque` se quitaron |
| P9 | El enum `tipo_descarga` conserva `rebose` aunque se quitó `rebose_tanque` | — | revisar si `rebose` sigue teniendo subtipo; si no, quitarlo del enum |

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
- Separación entre aberturas del difusor en [R2 §6.4]: la copia leída da un intervalo imposible
  (errata de la copia o de la transcripción); se quitó hasta releer el original.
