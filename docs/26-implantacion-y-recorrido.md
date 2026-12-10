# 26 — Implantación de las estructuras y recorrido en vuelo (spec, F23)

Estado: **spec, sin código** (09/12). Decisiones de partida: **D96** (implantación) y **D97**
(recorrido), decididas por el usuario el 09/12. Las preguntas que quedaron (A11–A16) las decidió el
usuario el mismo 09/12 tal como se proponían: D98–D103 en [docs/22](22-decisiones.md). Tickets en [docs/18](18-backlog.md) §F23.

> El número 24 ya lo usa la norma del usuario y el 25 la propuesta de la fachada; por eso esta
> spec es la 26.

## 1. Problema

En la cadena de San Bartolo (`redes proyecto cadena`, unos 3 km, cotas de 2 980 a 3 518 m) pasan dos
cosas, en la app y en las escenas de Blender e IFC:

1. **Las estructuras de las plantas quedan medio enterradas en la ladera.** Cada estructura se
   apoya en la cota del terreno **en su centro**: la demo pone la corona a `z_at(centro) + 0,3 m`
   (`demo_cadena::place`, `top_above_ground_m`), y un plan real trae una sola `cota_terreno` por
   nodo. En una ladera de 15 %, un sedimentador de 11 m tiene el lado alto 0,8 m bajo el terreno y
   el lado bajo 0,8 m en el aire. En obra eso se resuelve con una plataforma (explanación) a una
   cota de implantación que fija el diseño; esa cota hoy no entra en Redes.
2. **La red es difícil de recorrer.** Para revisar cada línea y cada estructura con su conexión hay
   que orbitar, acercar y buscar a mano por kilómetros. **Foco** (F18-22, D69) encuadra un objeto,
   pero no hay forma de seguir una línea de punta a punta ni de pasar de una estructura a la
   siguiente.

Que las piezas de planta se vean como modelos armados **no es parte de esta spec**: ya está en curso
con las recetas de Blender horneadas (F20-07b, F20-07d, F20-08b; docs/17 y
[docs/20](20-familias-captacion-tratamiento.md)). El recorrido y la explanación usan la pieza que
haya, horneada o de respaldo.

## 2. Alcance y fuera de alcance

### 2.1 Dentro

| Parte | Qué hace |
|---|---|
| **Dato de implantación** | el plan puede traer, por estructura, `datos.cota_implantacion` (`Dato`: valor, unidad, fuente) y, si el diseño los da, el margen y los taludes de la plataforma |
| **Explanación dibujada** | con el dato, la vista deja de dibujar el terreno real dentro de la huella de la estructura más el margen y dibuja una plataforma a esa cota con taludes hasta el terreno; rotulada siempre «explanación dibujada (no es diseño)» |
| **Discrepancia de implantación** | sin el dato, no se toca el terreno; `validar` y la tarjeta dicen cuánto sube y cuánto baja el terreno en la huella respecto de la rasante declarada («enterrada X m en el lado alto», «flotando Y m en el lado bajo») |
| **Rutas** | las líneas de la red (conducción, colectores, redes) salen de la topología, en un orden fijo; la CLI las publica en JSON |
| **Modo Recorrido** | la cámara vuela sobre cada ruta a una altura fija, para en cada estructura con su tarjeta (aprobar u observar como en la revisión), con siguiente/anterior, pausa, velocidad y minimapa |
| **Capturas** | una posición del recorrido se captura sin ventana (`--snap`, `--script`) |

### 2.2 Fuera (límites duros: D4, D12, docs/01 §1)

- **No calcula movimiento de tierras.** La explanación no da volúmenes, áreas de corte o relleno,
  ni entra en `cantidades`, el acta como cantidad, el CSV o la lista de materiales. Las alturas de
  talud que se ven son geometría de dibujo, no cómputo.
- **No diseña la plataforma.** No propone cota de implantación, ni la deduce de la rasante, ni la
  «mejora». Sin `cota_implantacion` no hay plataforma.
- **No mueve la estructura.** La pieza queda donde la pone el diseño (solera, tapa, rasante
  declaradas); la explanación solo cambia el suelo que se dibuja alrededor.
- **No corrige el terreno.** El TIN guardado, `z_at`, el perfil, `validar` y las exportaciones de
  terreno siguen leyendo el terreno real (como Obras visibles, F21-09, D21). La explanación es una
  capa de dibujo encima.
- **No edita el diseño ni el proyecto.** El recorrido es solo cámara: no hay `Comando` nuevo
  (D46, D49). Aprobar y observar desde la tarjeta de una parada usan los comandos que ya existen.
- **No dibuja rutas a mano.** Las rutas salen de los tramos y su sentido declarado; no hay editor de
  rutas ni rutas guardadas en el `.redes`.

## 3. Contrato del dato

### 3.1 En `redes.plan/1`

Claves nuevas de `datos` de un **nodo** (todas opcionales; van en `datos` porque son números del
origen con unidad y fuente que no son atributos de la familia, plan.md §«`datos` frente a `attrs`»):

| Clave | Unidad | Qué es | Si falta |
|---|---|---|---|
| `cota_implantacion` | `m` | cota de la plataforma (explanación terminada) sobre la que se asienta la estructura, en el datum vertical del plan | no hay explanación; se mide la discrepancia (§4.3) |
| `margen_implantacion` | `m` | ancho de la plataforma más allá de la huella de la estructura | se usa el **valor de dibujo** (§3.3) |
| `talud_corte` | `H/V` | talud de corte, en horizontal por cada unidad vertical (`1.5` = 1,5H:1V) | valor de dibujo |
| `talud_relleno` | `H/V` | talud de relleno, igual | valor de dibujo |

```json
{ "tipo": "nodo", "familia": "agua.sedimentador", "subtipo": "convencional", "codigo": "SD-001",
  "e": 757062.0, "n": 9779030.0, "cota": 3021.40, "cota_terreno": 3024.10, "cota_tapa": 3024.40,
  "datos": {
    "cota_implantacion": { "valor": 3024.10, "unidad": "m", "fuente": "Civil 3D (planta-ptap.dwg, plataforma P-2)" },
    "talud_corte":       { "valor": 1.0,     "unidad": "H/V", "fuente": "Civil 3D (planta-ptap.dwg, grading)" }
  } }
```

Validación al importar (sin inventar, sin corregir):

- unidad distinta de la de la tabla → se rechaza como cualquier `Dato` mal formado del plan
  (`E_FMT_CAMPO`, nombrando el objeto, la clave y la unidad esperada; un código nuevo solo si hiciera
  falta, como fila nueva de la tabla `ErrorCode`, D41);
- `margen_implantacion` negativo, o un talud ≤ 0 → error del plan;
- en un tramo, cualquiera de estas claves → se descarta el dato con aviso (solo los nodos se
  implantan).

Coherencia que **no** bloquea la importación y se informa en `validar` (§4.3): una cota de
implantación por encima de la corona o por debajo de la solera/fondo de la estructura.

El formato del `.redes` no cambia de versión: `datos` ya es un mapa libre de `Dato` y viaja entero en
el DXF de ida y vuelta (`REDES_INFO`, D94), así que la cota vuelve igual desde AutoCAD.

### 3.2 En la skill de ingesta (`skills/redes-ingesta`)

| Archivo | Cambio |
|---|---|
| `references/plan.md` | §2 (campos de nodo) y §4 (cotas): las cuatro claves, su unidad y que la cota de implantación **no** es la `cota_terreno` (rasante en el centro) ni la solera; ejemplo trabajado |
| `references/dxf-civil3d.md` | de dónde sale en Civil 3D: cota de la plataforma de la explanación (grading/feature line de la plataforma), del perfil de la estructura o de la tabla de la memoria; nunca de la superficie del terreno existente |
| `references/tablas.md` | columna «cota de implantación» o «nivel de plataforma» en un cuadro de estructuras; unidad y fuente |
| `references/topografia.md` | aviso: la superficie de proyecto (terreno terminado) es otra superficie (F21-07), no se mezcla con la cota de implantación |
| `SKILL.md` §Preguntar | si el origen no da la cota de implantación, **no** se copia la rasante: se pregunta o se deja sin dato |

### 3.3 Margen y taludes: valor del diseño o valor de dibujo

Lo que el plan trae manda. Si no lo trae, la explanación se dibuja con **valores de dibujo de
Redes**, que no son de diseño y lo dicen siempre:

| Parámetro | Valor de dibujo (D98) | Rótulo |
|---|---|---|
| margen | 1,0 m | «margen 1,0 m · valor de dibujo de Redes, no de diseño» |
| talud de corte | 1H:1V | «talud de corte 1:1 · valor de dibujo de Redes, no de diseño» |
| talud de relleno | 1,5H:1V | «talud de relleno 1,5:1 · valor de dibujo de Redes, no de diseño» |

- Viven en **una** tabla del núcleo (`implantation::DRAWING_DEFAULTS`), cada uno con su texto de
  procedencia (`fuente: "dibujo Redes (no es diseño)"`), igual que las `forma` de las recetas con
  procedencia `dibujo` (docs/24 §1).
- Se ven en la **leyenda** de la vista mientras haya alguna explanación dibujada, en la tarjeta de la
  estructura y en cada salida que la lleve (§6). Nunca se escriben en `datos` del objeto ni en el
  `.redes`.
- La plataforma con borde vertical hasta el terreno (sin talud declarado, sin talud) se descartó en
  D98.

## 4. Comportamiento

### 4.1 Huella

La huella de una estructura es la de Obras visibles (F21-09, `works_footprints`): la caja en planta
de su pieza, horneada o paramétrica, con su giro. La plataforma es esa huella crecida en el margen
(con esquinas rectas: es un rectángulo girado).

### 4.2 Explanación dibujada (con `cota_implantacion`)

Superficie dibujada `G(x)` en una rejilla local alrededor de cada estructura (paso 0,5 m, solo donde
haga falta):

- dentro de la plataforma, `G = cota_implantacion`;
- fuera, a distancia `d` del borde de la plataforma, el talud limita al terreno real `T`:
  `G = clamp(T, z − d / talud_relleno, z + d / talud_corte)`; donde `G` vuelve a ser `T` está la
  **línea de pie o de coronación** del talud (*daylight*), que cierra la explanación;
- **varias plataformas cercanas** se combinan con los mismos límites
  (`G = clamp(T, máx inferiores, mín superiores)`); donde dos se contradicen (el límite inferior de
  una pasa el superior de otra), esa zona se dibuja rayada y se informa como «explanaciones que se
  cruzan: SD-001 y FI-001» (informativo), sin elegir ninguna.

Vista (GPU y pintor):

- el terreno real no se dibuja dentro de la huella total de la explanación (máscara en planta de
  `works_window`, por píxel en la GPU y por triángulo en el pintor, F21-09d), y en su lugar se dibuja
  la malla de `G` con su propio material: tono de tierra apisonada, borde de la plataforma y línea
  de pie del talud en trazo fino discontinuo;
- **Terreno → Explanación dibujada: sí / no** (sí por omisión cuando alguna estructura trae
  `cota_implantacion`); `--explanacion si|no` al arrancar. Es opción de vista: no se guarda ni pasa
  por `Comando`;
- leyenda: «Explanación dibujada (no es diseño ni movimiento de tierras) · cota de implantación:
  fuente del plan · margen y taludes: …» con la procedencia de cada parámetro (§3.3);
- tarjeta de la estructura (inspector flotante, D88): fila «Cota de implantación» con valor, unidad
  y fuente; filas de margen y taludes con su procedencia; altura máxima del talud de corte y de
  relleno **rotulada «dibujo»** (geometría de la vista, no cómputo); nada de volumen ni área;
- Obras visibles y Rayos X siguen funcionando encima (abren también la explanación);
- el perfil (`redes perfil`, el perfil bajo la tarjeta) sigue mostrando el terreno real; la
  explanación se marca en él como una línea aparte, rotulada «explanación dibujada».

### 4.3 Discrepancia de implantación (sin `cota_implantacion`)

No se toca el terreno. Se mide el terreno real bajo la huella (rejilla de 0,5 m más los vértices del
TIN dentro de la huella) y se compara con la **rasante declarada** de la estructura (`cota_terreno`;
si no la hay, no se evalúa: `no_evaluable`, falta `cota_terreno`):

- `sube = máx(T) − rasante` > 0 → «enterrada X m en el lado alto (terreno sobre la rasante
  declarada)»;
- `baja = rasante − mín(T)` > 0 → «flotando Y m en el lado bajo (terreno bajo la rasante
  declarada)».

Regla nueva de `validar`: **`implantacion`**, solo para las familias marcadas como estructuras
apoyadas (D99). Severidad (D100): **informativo** siempre que haya desnivel, con `medido`
(sube y baja) y la ubicación del punto más alto y más bajo; **aviso** si pasa
`implantacion_tolerancia_m` (umbral del usuario, sin valor de referencia, como `tapa_terreno`, D62,
y rotulado con su fuente, D28). La misma regla da **aviso** sin tolerancia cuando la
`cota_implantacion` declarada queda por encima de la corona o por debajo de la solera/fondo de la
estructura (contradicción del dato, no juicio de diseño). Nunca corrige.

Se ve en el panel Validación, en `--scene validar` (anillo y tarjeta, F18-23) y en la tarjeta de la
estructura como «Terreno en la huella: −0,8 m / +2,3 m respecto de la rasante declarada».

### 4.4 Rutas

Una **ruta** es una línea de la red de punta a punta, sacada de la topología con el sentido
declarado (F12-06), igual que los colectores de `redes perfil` y de los perfiles DXF
(`colector_de`, `collectors`, D73): misma familia, en una bifurcación sigue el DN mayor, cada tramo
en una sola ruta, las acometidas fuera.

- **Identidad estable**: `R-<código del primer tramo>`; no cambia al reimportar si no cambia el
  trazado.
- **Orden** (D103): agua antes que saneamiento; dentro de cada red, primero la ruta que
  nace en una fuente (captación, bocatoma) y después las demás por su primer tramo en el orden del
  proyecto; empates por código. Siempre el mismo orden para el mismo proyecto.
- **Paradas** (D102): cada nodo de la ruta que sea estructura (D99), más cualquier objeto
  de la ruta con observación abierta o con hallazgo grave o aviso de la última validación;
  `--paradas todos` para todos los nodos. Cada parada lleva su abscisa a lo largo de la ruta.
- **Unidades de planta** sin tramo de red entre ellas (unidades unidas por canales internos que no
  son tramo) no forman ruta: entran como paradas de la ruta que llega a la planta, por cercanía en el
  orden del recorrido del agua si los tramos lo dicen; si no hay tramos, no se adivinan.

### 4.5 Vuelo

La pose de la cámara es una **función pura** de (ruta, abscisa, parámetros de vuelo); no depende
del reloj. La app avanza la abscisa con `velocidad × dt`, y una captura fija la abscisa.

- Se usa la cámara orbital que ya hay (`screen::Camera`: objetivo, azimut, elevación, distancia): el
  objetivo es el punto de la ruta a `adelanto` metros por delante; el azimut, el rumbo suavizado
  (media móvil por longitud, sin saltos en los vértices) visto desde atrás; la elevación y la
  distancia, las que dejan la cámara a `altura` metros sobre `máx(terreno, tubo)` en una ventana por
  delante (así no atraviesa una loma).
- Parámetros de vuelo (de vista, con valores de vista, no de diseño): altura 25 m, adelanto 40 m,
  velocidad 15 m/s (×0,25 a ×8 con `+`/`−`). A escala de km, la velocidad se puede subir y
  `siguiente` salta de parada en parada sin volar el tramo.
- En una **parada**, la cámara pasa a la vista de revisión del objeto (la de **Foco**, D69) con una
  transición corta, y se abre su tarjeta con Aprobar / Observar / Reabrir y la conexión con la red
  (los tramos que llegan y salen y sus cotas). El recorrido espera ahí hasta `siguiente` (o, con
  **Auto** encendido, la pausa que se elija).

### 4.6 Modo Recorrido en la app

- Cinta → **Revisión → Recorrido** (D84) o tecla `R`; `Esc` sale y deja la cámara donde está.
- Teclas mientras dura: `AvPág` siguiente parada, `RePág` anterior, `Espacio` pausa, `+`/`−`
  velocidad, `Inicio`/`Fin` principio y final de la ruta, `Tab` siguiente ruta. Las flechas siguen
  girando la vista (F18-05) y pausan el vuelo; `F` sigue siendo Foco.
- Barra del recorrido (abajo, sobre la vista): ruta (nombre y red), abscisa y longitud, parada n de
  m, velocidad y estado (volando, en parada, en pausa).
- **Minimapa** (esquina inferior izquierda): la planta de todas las rutas simplificada a píxeles,
  la ruta actual resaltada, las paradas con el color de su estado de revisión y la posición de la
  cámara con su rumbo; un clic en una parada salta a ella. Funciona con la red entera de varios km.
- El filtro de revisión (F18-01, F18-21) se respeta: lo oculto no es parada.

### 4.7 Capturas sin ventana

- `--recorrido <ruta>` (id o código de un tramo de la ruta) con `--recorrido-parada <n|código>` o
  `--recorrido-abscisa <m>`; con `--snap` captura esa pose; sin ruta, la primera.
- `--script` puede pulsar las teclas del recorrido (`AvPág`, `Espacio`…); `--keys` las superpone.
- Mismo proyecto y mismas opciones → la misma imagen (prueba de determinismo: dos capturas
  idénticas byte a byte en el pintor, y pose idéntica en la GPU).

## 5. CLI

### 5.1 `redes recorrido`

```
redes -p cadena.redes recorrido [--red agua|saneamiento] [--paradas estructuras|todos]
                                [--ruta <id|tramo>] [--puntos <paso_m>] [--pretty]
```

Solo lectura: no hace `commit`, no guarda (D50) y no pasa por `Comando`. Sobre:

```json
{ "ok": true, "data": { "rutas": [ {
    "id": "R-CD-001", "red": "agua", "familia": "agua.conduccion",
    "desde": "BT-001", "hasta": "DS-001",
    "longitud_planta_m": 1843.2, "longitud_3d_m": 1851.7,
    "tramos": ["CD-001", "CD-002", "…"],
    "paradas": [ { "codigo": "DS-001", "familia": "agua.desarenador", "abscisa_m": 412.5,
                   "estado": "pendiente", "motivo": "estructura" } ],
    "puntos": [ [757400.12, 9779512.40, 3302.15], "…" ]
} ] } }
```

- `puntos` solo con `--puntos <paso>` (eje de la ruta remuestreado; las cotas son las del tubo
  declarado; sin cota declarada, `null` y la ruta lo dice en `sin_dato`).
- `--ruta` que no existe → `E_STATE_NOT_FOUND` (salida 4); un proyecto sin tramos → `ok:true` con
  `rutas: []`.
- Fila en `redes esquema` y en docs/04.

### 5.2 Implantación

- `redes validar --solo implantacion [--reglas r.json]` con `implantacion_tolerancia_m`.
- `api::inspector` (la tarjeta de la app) da las filas de §4.2 y §4.3.
- `redes recorrido` y `validar` no cambian nada; importar el dato es la importación del plan que ya
  existe (`Comando::ImportarPlan`), sin `op` nuevo.

## 6. Salidas

| Salida | Propuesta | Estado |
|---|---|---|
| DXF de planta (`exportar planta`) | capa `EXPLANACION_DIBUJADA` (nombre R12, D94) con el contorno de la plataforma y la línea de pie del talud, y un rótulo «explanación dibujada (no es diseño)» con la cota y su fuente | decidido aquí |
| DXF de ida y vuelta | nada nuevo: la cota viaja en `REDES_INFO` como cualquier `datos`; la plataforma no se escribe (es derivable) | decidido aquí |
| Perfiles DXF | línea de la explanación en una capa propia y rotulada, como en el perfil de la app | decidido aquí |
| GeoJSON | un polígono por plataforma con `tipo: "explanacion_dibujada"`, cota y procedencia de margen y taludes | decidido aquí |
| Escena de Blender | objeto aparte «explanación dibujada SD-001 (no es diseño)» en una colección propia, con propiedades `redes_*` y la procedencia, y el terreno **recortado** en la huella con el recorte por triángulo del pintor (F21-09d) | **D101** |
| IFC | **no** por omisión (un `IfcEarthworksFill/Cut` se leería como diseño de tierras); con `--explanacion`, un `IfcGeographicElement` aparte con `Pset_Redes.explanacion_dibujada = true` y la procedencia | **D101** |
| glTF | igual que la vista, con un nodo con `extras.redes_explanacion_dibujada` | decidido aquí |
| `cantidades`, CSV, lista de materiales | nunca | límite duro |
| Acta | lista de estructuras con explanación dibujada y la fuente de su cota; las discrepancias de implantación salen como cualquier hallazgo | decidido aquí |

## 7. Criterios de aceptación

**Implantación**

1. DADO un plan con `datos.cota_implantacion` en `SD-001` con unidad `m` y fuente, CUANDO se importa,
   ENTONCES el nodo guarda el `Dato` tal cual, el DXF de ida y vuelta lo devuelve igual y `proyecto
   diff` no ve cambios.
2. DADO un plan con `cota_implantacion` en `ft` o con un `talud_corte` de 0, CUANDO se importa,
   ENTONCES se rechaza con `E_FMT_CAMPO`, que nombra el objeto, la clave y la unidad esperada, y
   el dato no entra al proyecto.
3. DADA `SD-001` con cota de implantación y sin margen ni taludes, CUANDO se abre la app, ENTONCES el
   terreno real no se ve dentro de la explanación, se ve la plataforma a esa cota con taludes 1:1 y
   1,5:1 hasta el terreno, y la leyenda y la tarjeta dicen «valor de dibujo de Redes, no de diseño»
   para margen y taludes y la fuente del plan para la cota.
4. DADA la misma estructura, CUANDO se pide `z_at`, el perfil o `validar` en un punto de la
   plataforma, ENTONCES leen el terreno real, no la plataforma.
5. DADA una estructura con explanación, CUANDO se corren `cantidades` y el acta, ENTONCES no aparece
   ningún volumen, área ni peso de tierras.
6. DADAS dos plataformas a cotas que se contradicen en sus taludes, CUANDO se dibujan, ENTONCES la
   zona en conflicto sale rayada y `validar` informa las dos estructuras, sin elegir.
7. DADA `SD-001` sin cota de implantación en una ladera, CUANDO se corre `validar --solo
   implantacion`, ENTONCES hay un hallazgo `informativo` con lo que sube y lo que baja el terreno en
   la huella respecto de la `cota_terreno` declarada, y el terreno de la vista no cambia.
8. DADA `implantacion_tolerancia_m = 0.5` y un desnivel de 0,8 m, CUANDO se valida, ENTONCES el
   hallazgo es `aviso` y rotula la fuente del umbral (D28).
9. DADA una `cota_implantacion` por encima de la corona declarada, CUANDO se valida, ENTONCES hay un
   `aviso` «cota de implantación sobre la corona» sin necesidad de tolerancia.
10. DADA la demo `cadena`, CUANDO se genera, ENTONCES cada unidad de planta y cada tanque apoyado
    traen `cota_implantacion` con fuente «demostración Redes (no es diseño)», y la captura iso de la
    planta no muestra ninguna estructura enterrada ni flotando.

**Recorrido**

11. DADA la demo `cadena`, CUANDO se corre `redes recorrido --pretty` dos veces, ENTONCES el sobre es
    idéntico byte a byte, cada tramo vivo que no es acometida está en exactamente una ruta y el
    `.redes` no cambia (misma revisión y mismos bytes).
12. DADO un proyecto, CUANDO se corre `redes recorrido --ruta X` con una ruta que no existe, ENTONCES
    `ok:false`, `E_STATE_NOT_FOUND` y salida ≠ 0.
13. DADA una ruta y una abscisa, CUANDO se pide la pose dos veces, ENTONCES es la misma; y en toda la
    ruta de la conducción de la cadena la cámara queda al menos a la altura pedida sobre el terreno
    y el tubo (prueba por muestreo cada 1 m).
14. DADA la app con la cadena, CUANDO se pulsa **Recorrido** y luego `AvPág`, ENTONCES la cámara
    está en la vista de revisión de la primera parada y su tarjeta deja aprobar y observar; aprobar
    entra en el journal como cualquier aprobación y **Deshacer** la devuelve.
15. DADO `--snap out.png --recorrido R-CD-001 --recorrido-parada 3`, CUANDO se corre dos veces,
    ENTONCES las dos capturas son iguales y muestran la tercera parada con su tarjeta, la barra del
    recorrido y el minimapa con la posición.
16. DADO un filtro de revisión «Observados», CUANDO se recorre, ENTONCES solo paran los objetos
    observados.
17. DADA una red sintética de 30 km sobre un terreno de 20 M de puntos, CUANDO se vuela a ×8,
    ENTONCES el cuadro p95 se queda en el umbral del banco (docs/21) y no hay teselas en blanco más
    de 0,5 s delante de la cámara.

## 8. Dimensiones de calidad

| Dimensión | Exigencia |
|---|---|
| **Arquitectura** | dos módulos nuevos del núcleo, en inglés: `implantation` (huella medida, rejilla `G`, conflictos, valores de dibujo) y `tour` (rutas, paradas, pose). Capas hacia abajo (D47, D60): `implantation` usa `terrain`, `works_footprints`, `model`; `tour` usa `model`, `perfil` y `screen::Camera`. `collectors` vive hoy en `export::profile_view`: **baja a `perfil`** (o a `topology`) en el primer ticket del recorrido, porque `tour` no puede depender de `export`; `tests/module_layers.rs` no admite aristas nuevas. La CLI y la app los ven solo por `api::implantacion` y `api::recorrido`, reexportados elemento a elemento (D48). **Ningún `Comando` nuevo**: el recorrido no cambia nada y la explanación es vista; el dato entra por la importación que ya existe. Familias por `Family` (F15-04); la marca de «estructura apoyada» es dato del registro (`familias.json`, D52), no una lista en código. Funciones ≤ 150 líneas |
| **Datos** | `datos.cota_implantacion` y compañía son `Dato` con fuente; nada se rellena; sin cambio de versión del `.redes`; los valores de dibujo nunca se guardan en el objeto |
| **Seguridad** | sin entradas nuevas de archivo: el dato llega por el plan, que ya pasa por `Fuentes` (D55) |
| **Rendimiento** | ningún cambio del TIN: la explanación es una malla local por estructura (rejilla de 0,5 m, decenas de miles de vértices en la planta entera) y una máscara más en `works_window`, calculadas una vez al abrir y al reimportar, fuera del hilo de la interfaz. Rutas: O(tramos); el muestreo de alturas usa el índice de `z_at` ya preparado (`prepare_height_index`) y se hace una vez por ruta (3 km a 1 m: 3 000 consultas; 100 km: 100 000, ms). Con 20 M de puntos el vuelo pide por adelantado las teselas (F21-06) de la ventana delante de la cámara. Banco nuevo en el CI y cifras en docs/21 |
| **Fiabilidad** | sin `unwrap`/`panic!` (F15-10b); una ruta sin cotas vuela sobre el terreno y lo dice; una estructura fuera del TIN no tiene explanación ni discrepancia (ya es `fuera_terreno`); un proyecto sin terreno no rompe el recorrido (vuela a altura fija sobre el tubo) |
| **Pruebas** | una prueba que falle sin el cambio por ticket; contrato de `redes recorrido` con el binario real (`ok:false` ⇔ salida ≠ 0, solo lectura vigilada por `tests/canal.rs`); determinismo de rutas y poses; `z_at` intacto bajo la plataforma; ningún volumen en `cantidades`; mutaciones `-Solo` del código tocado |
| **Ingeniería** | el rótulo «explanación dibujada (no es diseño)» en todo sitio donde se vea; procedencia de cada parámetro; ninguna cifra de tierras; el talud se escribe H:V como en los planos |
| **UX** | un botón y una tecla para entrar; teclas que no chocan con las de la vista; la tarjeta de una parada es la misma del inspector (D88); minimapa legible a 1280 × 800; leyenda que no tape (F21-14); capturas con la plantilla de docs/18 |

## 9. Riesgos

| Riesgo | Mitigación |
|---|---|
| La plataforma dibujada se confunde con diseño | rótulo fijo en vista, tarjeta, leyenda y salidas; valores de dibujo con su origen; nada de volúmenes; IFC fuera por omisión (D101) |
| «Recorrido» ya nombra los guiones `docs/demo/recorrido*.json` de `--script` | en la guía se llaman «guiones»; si confunde, se renombran en F23-09 con su prueba `versioned_scripts` (F18-25) |
| `collectors` en `export` crea una arista hacia arriba | bajarlo a `perfil` en F23-07 antes de usarlo |
| Ruta mareante a km (giros bruscos, saltos de altura) | rumbo y altura suavizados por longitud; velocidad ajustable; saltar de parada en parada |
| Teselas que no llegan a tiempo al volar | precarga a lo largo de la ruta (F23-11); se dibuja la antecesora residente como hoy (docs/16) |
| Unidades de planta unidas por canales que no son tramo no forman ruta | se dice en la barra («sin ruta entre X e Y») y la skill pide los canales como tramo si el origen los da; nunca se inventa la unión |
| Familias mal marcadas como apoyadas | lista en el registro aprobada por el usuario (D99), revisada con las fichas (F20) |

## 10. Preguntas que quedaron, ya decididas (docs/22)

El usuario aprobó el 09/12 las seis propuestas tal como estaban escritas:

- **D98** (era A11) Valores de dibujo cuando el plan no trae margen ni taludes: margen 1,0 m, talud
  de corte 1:1 y de relleno 1,5:1, rotulados como dibujo; sin plataforma de borde vertical.
- **D99** (era A12) Son «estructura apoyada» las unidades de planta de agua y saneamiento, tanques
  apoyados, casetas, bocatoma, desarenador y aforador; fuera pozos, cámaras enterradas, accesorios y
  válvulas (ya los mira `tapa_terreno`). Se marca en `familias.json`.
- **D100** (era A13) Sin tolerancia declarada, la regla `implantacion` informa siempre
  (`informativo` con la medida); `aviso` solo con la tolerancia del usuario.
- **D101** (era A14) La escena de Blender lleva la explanación y el terreno recortado por omisión;
  el IFC, solo con `--explanacion`, como `IfcGeographicElement`.
- **D102** (era A15) El recorrido para en las estructuras y en todo objeto con hallazgo grave o
  aviso u observación abierta; `--paradas todos` para en todos los nodos.
- **D103** (era A16) Las rutas van por el agua (de la captación a la descarga, agua antes que
  saneamiento), con empates por código.
