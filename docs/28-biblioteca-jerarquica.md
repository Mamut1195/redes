# 28 — Biblioteca jerárquica de piezas, equipos e instalaciones (spec, F25)

Estado: **spec; F25-01 a F25-04 y F25-12 hechos** (10/12: contrato y validador de un elemento, `redes biblioteca validar --elemento`, elemento hostil, capas, versiones e índice, ensambles con `resolver` y `arbol`, y las 36 recetas como base oficial en `biblioteca-oficial/`, §13.1). Decisiones de partida: P1–P22 de la entrevista del 10/12
(«sí a todo» en las tres rondas), registradas como **D127–D134** en [docs/22](22-decisiones.md). Lo que
quedó abierto (A38–A46) lo decidió el usuario el 10/12 con la recomendación: **D135–D143** (§17). ADR: [docs/adr/0001](adr/0001-biblioteca-jerarquica.md).
Tickets en [docs/18](18-backlog.md) §F25.

## 1. Problema

Hoy Redes tiene tres caminos para que una pieza llegue a la vista y a la lista de materiales, y
ninguno sirve para armar cosas grandes con piezas chicas:

1. **Recetas de Blender** (36 en `tools/blender/`, D14–D16): se hornean por parámetros en la caché
   del proyecto, o en la compartida (`REDES_BIBLIOTECA`, F20-13) si no leen nada del sitio.
2. **Piezas propias** (`redes biblioteca importar`, F20-15, D24): un `.glb` con su
   `<pieza>.despiece.json` (`redes.despiece/1`), que se asigna a nodos con `biblioteca aplicar`.
3. **SolidCraft** (D122–D126): el piloto de la válvula DN 150 PN 10 entra por el camino 2, con
   72 cuerpos copiados dentro de un `.glb` y sin `redes_parte` ni anclas (F24-31).

Los tres guardan **mallas planas**: una válvula trae dentro las mallas de sus 16 pernos; un
floculador armado traería copiadas cientos de piezas. No hay forma de decir «4 pernos M20 de tal
pieza en estas posiciones», de mejorar el perno una vez para todos, de fijar qué versión usa un
proyecto aprobado, ni de que una empresa comparta su biblioteca sin pisar la oficial. El usuario lo
llamó la **pieza central** del producto: una gran base de datos de todas las piezas posibles, de lo
que se forma con ellas y de dónde van; Redes la usa para el render, el detalle y el conteo de
materiales de toda la red, y los usuarios la amplían.

## 2. Alcance y fuera de alcance

**Dentro**

- Un contrato único por elemento (`redes.biblioteca/1`, §5): modelo `.glb` + ficha + componentes
  por referencia, venga de Blender o de SolidCraft (D127).
- Cinco niveles (§4): 0 pieza base, 1 equipo, 2 conjunto o sala, 3 instalación; el 4 (red) sale del
  plan.
- Tres capas (oficial, empresa, usuario) con versiones fijas y resolución por cercanía (§6, D130).
- Importación y validación en todos los niveles (§7, D131).
- Colocación desde el plan por nodo, con versión y parámetros (§8, D132), y respaldo cuando falta.
- Conteo jerárquico hasta las piezas base (§9, D133) y medición del modelo solo si la ficha lo pide.
- Versión simplificada (LOD) derivada al importar (§10).
- Órdenes de la CLI (§11) y guía en las skills (§12).
- Base oficial v1 (§13, D134): las 36 recetas, la válvula del piloto SolidCraft y las familias de P22.

**Fuera** (límites duros de CLAUDE.md y docs/01 §1)

- Redes **no crea ni edita** piezas, equipos ni ensambles (D127): no hay editor, ni «armar sala» en
  la app. Se arman en Blender o SolidCraft.
- No elige equipos ni diseña: el plan dice qué elemento va en cada nodo; Redes no busca la bomba
  «adecuada» ni propone uno (memoria «solo dibujo»).
- No calcula: ni hidráulica ni potencia de bombas (D4), ni deduce el encofrado de un sólido (§9.3).
- No valora (D3): la lista de materiales sigue sin precios.
- Sin servidor, nube ni tienda de piezas (D23); sin MCP en la versión gratuita.
- Sin importador STEP en el núcleo (D123) ni DWG (D1).
- Sin as-built ni estado operativo (D119).
- Sin firma criptográfica de bibliotecas en v1 (la huella BLAKE3 detecta cambios, no autoría).

## 3. Términos

GLOSSARY.md no existe en el repo; los términos de este frente viven aquí.

| Término | Qué es | Qué no es |
|---|---|---|
| **Elemento** | Lo que guarda la biblioteca: una carpeta con su manifiesto, su `.glb` y, si quiere, su fuente. Tiene identidad `<capa>/<familia>/<nombre>@<versión>` | No es un objeto del proyecto: el nodo **usa** un elemento |
| **Pieza base** (nivel 0) | Elemento que no referencia a otros: tubo, codo, brida, perno, tuerca, arandela, empaque, anillo | No es la «parte» de una pieza (cuerpo, bonete): eso es una fila del despiece |
| **Equipo** (nivel 1) | Elemento armado con partes propias y piezas base referenciadas: válvula, bomba, medidor, hidrante; también la obra civil de una unidad de planta horneada por receta | No es un nodo; un nodo lo usa |
| **Conjunto o sala** (nivel 2) | Ensamble de equipos y piezas con posición y orientación: cámara de válvulas, sala de bombas, batería de filtros | No es una instalación: no se coloca sola en la red sin un nodo |
| **Instalación** (nivel 3) | Ensamble de salas, equipos y obra civil que ocupa un nodo de la red: estación de bombeo, floculador completo, PTAP | No es la red: la red (nivel 4) sale del plan |
| **Capa** | Carpeta raíz de una biblioteca: **oficial** (de solo lectura, viene con Redes), **empresa** (compartida) o **usuario** (su perfil) | No es una familia de Redes (`agua.valvula`) |
| **Manifiesto** | `elemento.json` de un elemento, esquema `redes.biblioteca/1` (§5): ficha, parámetros, conexiones, despiece propio y componentes | No es el `biblioteca.json` del proyecto, que pasa a `redes.biblioteca.proyecto/1` (§5.6, D135) |
| **Componente** | Referencia de un elemento a otro, con cantidad, parámetros e instancias (posición y giro) | No es una copia de malla |
| **Huella** | BLAKE3 del manifiesto canónico y de cada archivo que nombra | No es una firma de autoría |
| **Fijar** | Que el proyecto guarde la referencia con versión y huella de cada elemento que usa | No es «actualizar a la última» |
| **Respaldo** | La pieza paramétrica de `parts.rs` cuando el elemento pedido no está (D14) | No es un elemento |

## 4. Modelo de niveles

```
nivel 4  red ─────────── sale del plan (redes.plan/1): nodos, tramos, topología
nivel 3  instalación ─── floculador completo          (oficial/plantas/floculador-hidraulico@1.0)
nivel 2  sala ────────── cámara de válvulas            (oficial/salas/camara-valvulas-floculador@1.0)
nivel 1  equipo ──────── válvula de compuerta bridada  (oficial/valvulas/compuerta-bridada@1.0)
nivel 0  pieza base ──── perno hexagonal ISO 4017      (oficial/pernos/hexagonal-iso4017@1.0)
```

Reglas:

1. **El nivel se declara**, no se deduce; el validador comprueba que cuadra: un nivel 0 no tiene
   `componentes`; un componente tiene nivel **menor o igual** que el elemento que lo usa (una bomba
   puede llevar su motor, también equipo); nunca hay ciclos.
2. **Referencia, no copia** (D129): un nivel ≥ 1 nombra sus componentes por identidad y versión; la
   malla de un componente vive en su propio elemento. Dentro de la biblioteca un componente se pide
   por **versión mayor** (`@1`: la menor más alta de esa mayor) o exacta (`@1.0`). Así, publicar el
   perno `1.1` (mejor malla, misma medida) mejora todo equipo que pide `@1` (P3); y el proyecto
   **fija el árbol entero** con la versión y la huella de cada nivel (§6.3), así que un proyecto
   aprobado no cambia solo (P4). La menor solo admite cambios que no alteran medidas, conexiones,
   parámetros ni despiece (mejor malla, materiales de dibujo, LOD); todo lo demás sube la mayor (D140).
3. **Profundidad máxima 6** y **tope de instancias resueltas** por elemento (10⁶): más es error
   `E_BIB_ENSAMBLE_GRANDE`, no un cuadro congelado.
4. Las **subpiezas** siguen con la identidad derivada de D114: `<código>/<parte>/<índice>`, con el
   índice corrido sobre el árbol aplanado y en el orden del manifiesto (determinista). La ruta de
   ensamble (`sala › válvula VC-2 › pernos_bonete`) es un dato derivado que muestra el inspector,
   no parte de la identidad.
5. **La tornillería de una unión sigue siendo de la unión** (D113): un equipo declara solo la
   tornillería **interna** (bonete-cuerpo); la de sus bridas a la red la cuenta la unión (F24-25b).
   Dentro de una sala, la unión entre dos equipos que el ensamble conecta por sus `conexiones` se
   cuenta igual: una vez, en la sala.

## 5. Contrato `redes.biblioteca/1`

### 5.1 La carpeta de un elemento

```
<raíz de la capa>/
  indice.json                                   redes.biblioteca.indice/1 (§6.4)
  valvulas/compuerta-bridada/1.0/
    elemento.json                               redes.biblioteca/1 (este contrato)
    modelo.glb                                  malla completa, metros, Z arriba
    modelo.simple.glb                           opcional: LOD del autor (§10)
    LICENCIA.txt                                opcional: texto de la licencia si no es SPDX
    fuente/valvula_compuerta_dn150_pn10.json    opcional: guion SolidCraft, .blend o receta
```

`<familia>/<nombre>/<versión>/` es la identidad sin la capa (la capa la da la raíz). `familia` y
`nombre` en minúsculas, `[a-z0-9-]`, ≤ 40 caracteres; la versión es `MAYOR.MENOR` (D140). Una versión
publicada **no se toca**: corregirla es publicar otra.

### 5.2 Campos

| Campo | Obligatorio | Qué es |
|---|---|---|
| `schema` | sí | `"redes.biblioteca/1"` |
| `id` | sí | `<familia>/<nombre>`; debe coincidir con la carpeta |
| `version` | sí | `MAYOR.MENOR`; debe coincidir con la carpeta |
| `nivel` | sí | 0, 1, 2 o 3 |
| `nombre` | sí | nombre para personas |
| `familia_redes`, `subtipo` | si se coloca en un nodo | clave de la tabla `family_key` (validada con `Family::of`, sin literales en el código) |
| `unidades` | sí | `"m"` (único valor admitido) |
| `modelo` | sí, salvo nivel ≥ 2 sin malla propia | ruta relativa al `.glb` dentro de la carpeta |
| `modelo_simple` | no | LOD del autor (§10) |
| `origen` | sí | `{herramienta: blender\|solidcraft\|otro, version, fuente?}`; `fuente` es una ruta relativa opcional. Redes no distingue el origen al usarlo (D127) |
| `licencia`, `autor` | sí | SPDX (`CC-BY-4.0`, `MIT`…) o `"ver LICENCIA.txt"`; autor libre |
| `ficha` | sí | §5.3 |
| `parametros` | no | `{nombre: {unidad, valores: [...] \| rango: [min, max, paso]}}` para variantes (P12, §8.3) |
| `conexiones` | sí en nivel 0–1 que se une a tubos (el validador no puede saber si se une, así que no lo exige ni lo prohíbe en ningún nivel; F25-01) | `[{nombre, pos, eje, dn_mm, union: brida\|espiga\|campana\|rosca\|soldada\|pasamuro, taladrado?}]` (`pasamuro`: el tubo atraviesa un muro de obra civil, F25-12) en el marco del elemento; generaliza las anclas `entrada`/`salida`/`solera` (docs/17 §5) |
| `apoyo` | no | `{nombre: "solera", pos}`: el punto que va a la cota de solera si ninguna conexión se empareja con un tubo (D149) (hoy el *empty* `solera`) |
| `despiece` | sí si tiene partes propias | filas del contrato `redes.despiece/1` (componente, descripción, cantidad, unidad, material, DN, clase, fuente, motivo) más `medir_del_modelo` (§9.3) |
| `no_se_cuenta` | no | partes dibujadas que no son material, cada una con su motivo (igual que hoy) |
| `componentes` | no en nivel 0; sí en ≥ 1 si arma otros | §5.4 |
| `triangulos` | sí | número declarado; el validador lo mide (§7): distinto del medido es `E_BIB_ELEMENTO_INVALIDO` (F25-01) |

### 5.3 La ficha (P14)

```json
"ficha": {
  "material": "fundicion_gg25",
  "unidad_conteo": "u",
  "se_cuenta": true,
  "fuente": { "tipo": "fabricante", "cita": "R+A, ficha J013014, cara a cara EN 558-1 serie 14" }
}
```

- `unidad_conteo`: `u`, `m`, `m2`, `m3` o `kg`.
- `se_cuenta`: `false` para lo que es solo dibujo (una baranda genérica): sale «sin dato» (D107, D112).
- `fuente.tipo`: `fabricante`, `norma`, `catalogo` (un `redes.catalogo/1`), `dibujo` o
  `medido_del_modelo`. `dibujo` nunca da una cantidad que sume (D112 b).
- Una ficha sin `fuente` o sin `cita` es válida pero no se cuenta (`W_DESPIECE_INVALIDO`); una de
  `dibujo` con `se_cuenta: true`, `W_DESPIECE_CANTIDAD` (F25-01). Un `tipo` fuera de la lista es
  `E_BIB_ELEMENTO_INVALIDO`.

### 5.4 Componentes (P3, P10)

```json
"componentes": [
  {
    "parte": "pernos_bonete",
    "ref": "oficial/pernos/hexagonal-iso4017@1.0",
    "parametros": { "rosca": "M16", "largo_mm": 60 },
    "cantidad": 8,
    "instancias": [ { "pos": [0.0, 0.11, 0.21], "giro": [0, 0, 0, 1] } ]
  }
]
```

- `ref`: identidad con capa, familia, nombre y versión exacta (`@1.0`) o mayor (`@1`, §4 regla 2).
  Sin capa (`pernos/hexagonal-iso4017@1`) se resuelve por cercanía (§6.2).
- `cantidad`: lo que se cuenta. `instancias`: lo que se dibuja (posición en metros y giro en
  cuaternión, en el marco del elemento padre). Si hay instancias, su número debe ser igual a
  `cantidad`; si no las hay, se cuenta y no se dibuja (D119: contar no depende de dibujar).
- `parametros`: deben estar entre los que el componente declara; un valor fuera de `valores` o del
  `rango` es error, nunca se ajusta.
- Un ensamble (nivel 2–3) puede unir dos componentes por sus conexiones:
  `"uniones": [{"a": "VC-1.salida", "b": "TB-3.entrada"}]`; la unión cuenta su tornillería una vez
  (D113) con la fuente que tenga, o «—».

### 5.5 Ejemplos

**Nivel 0 — perno paramétrico (Blender).**

```json
{
  "schema": "redes.biblioteca/1",
  "id": "pernos/hexagonal-iso4017",
  "version": "1.0",
  "nivel": 0,
  "nombre": "Perno hexagonal de rosca completa ISO 4017",
  "unidades": "m",
  "modelo": "modelo.glb",
  "origen": { "herramienta": "blender", "version": "5.1", "fuente": "fuente/build_bolt.receta.json" },
  "licencia": "CC-BY-4.0",
  "autor": "Redes",
  "ficha": {
    "material": "acero_8_8_galvanizado",
    "unidad_conteo": "u",
    "se_cuenta": true,
    "fuente": { "tipo": "norma", "cita": "ISO 4017:2022, tabla 1 (s, k, e por rosca)" }
  },
  "parametros": {
    "rosca": { "unidad": "-", "valores": ["M12", "M16", "M20", "M24", "M27"] },
    "largo_mm": { "unidad": "mm", "rango": [30, 200, 5] }
  },
  "despiece": [
    { "componente": "perno", "descripcion": "perno hexagonal", "cantidad": 1, "unidad": "u",
      "material": "acero_8_8_galvanizado", "fuente": "ISO 4017:2022" }
  ],
  "triangulos": 412
}
```

**Nivel 1 — válvula de compuerta del piloto (SolidCraft).**

```json
{
  "schema": "redes.biblioteca/1",
  "id": "valvulas/compuerta-bridada",
  "version": "1.0",
  "nivel": 1,
  "nombre": "Válvula de compuerta bridada DN 150 PN 10",
  "familia_redes": "agua.valvula",
  "subtipo": "compuerta",
  "unidades": "m",
  "modelo": "modelo.glb",
  "origen": { "herramienta": "solidcraft", "version": "0.60.0",
              "fuente": "fuente/valvula_compuerta_dn150_pn10.json" },
  "licencia": "CC-BY-4.0",
  "autor": "Redes",
  "ficha": {
    "material": "fundicion_gg25", "unidad_conteo": "u", "se_cuenta": true,
    "fuente": { "tipo": "norma", "cita": "EN 558-1 serie 14 (cara a cara 210 mm); EN 1092-1 PN 10 (taladrado)" }
  },
  "parametros": { "dn_mm": { "unidad": "mm", "valores": [150] }, "pn": { "unidad": "bar", "valores": [10] } },
  "conexiones": [
    { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida", "taladrado": "EN 1092-1 PN 10" },
    { "nombre": "salida",  "pos": [ 0.105, 0, 0], "eje": [ 1, 0, 0], "dn_mm": 150, "union": "brida", "taladrado": "EN 1092-1 PN 10" }
  ],
  "despiece": [
    { "componente": "cuerpo", "descripcion": "cuerpo", "cantidad": 1, "unidad": "u", "material": "fundicion_gg25", "fuente": "dibujo" },
    { "componente": "bonete", "descripcion": "bonete", "cantidad": 1, "unidad": "u", "material": "fundicion_gg25", "fuente": "dibujo" },
    { "componente": "vastago", "descripcion": "vástago", "cantidad": 1, "unidad": "u", "material": "acero_inoxidable", "fuente": "dibujo" }
  ],
  "componentes": [
    { "parte": "pernos_bonete", "ref": "oficial/pernos/hexagonal-iso4017@1.0",
      "parametros": { "rosca": "M16", "largo_mm": 60 }, "cantidad": 8,
      "instancias": [ { "pos": [0.0, 0.11, 0.21], "giro": [0, 0, 0, 1] } ] }
  ],
  "triangulos": 9840
}
```

(Las instancias se acortan en el ejemplo; en el archivo hay 8. Las filas «dibujo» salen «—» en la
lista de materiales, D112 b.)

**Nivel 3 — floculador completo (vitrina, P22).**

```json
{
  "schema": "redes.biblioteca/1",
  "id": "plantas/floculador-hidraulico",
  "version": "1.0",
  "nivel": 3,
  "nombre": "Floculador hidráulico de flujo horizontal con cámara de válvulas",
  "familia_redes": "agua.floculador",
  "subtipo": "pantallas_horizontales",
  "unidades": "m",
  "origen": { "herramienta": "blender", "version": "5.1" },
  "licencia": "CC-BY-4.0",
  "autor": "Redes",
  "ficha": { "material": "mixto", "unidad_conteo": "u", "se_cuenta": false,
             "fuente": { "tipo": "dibujo", "cita": "vitrina F25-21, no es diseño" } },
  "componentes": [
    { "parte": "obra_civil", "ref": "oficial/plantas/floculador-obra-civil@1.0",
      "parametros": { "largo_m": 12.0, "ancho_m": 6.0 }, "cantidad": 1,
      "instancias": [ { "pos": [0, 0, 0], "giro": [0, 0, 0, 1] } ] },
    { "parte": "camara_valvulas", "ref": "oficial/salas/camara-valvulas-floculador@1.0", "cantidad": 1,
      "instancias": [ { "pos": [7.2, 0, -0.4], "giro": [0, 0, 0, 1] } ] },
    { "parte": "compuertas", "ref": "oficial/compuertas/deslizante-manual@1.0",
      "parametros": { "ancho_m": 0.4 }, "cantidad": 2,
      "instancias": [ { "pos": [0.5, 1.5, 0], "giro": [0, 0, 0, 1] },
                      { "pos": [11.5, 1.5, 0], "giro": [0, 0, 1, 0] } ] }
  ],
  "uniones": [ { "a": "camara_valvulas.salida", "b": "obra_civil.entrada" } ],
  "triangulos": 0
}
```

La obra civil de nivel 1 es la receta `build_plant_flocculator` publicada como elemento (§13); la sala
de nivel 2 referencia válvulas, tubería bridada y pernería.

### 5.6 El manifiesto del proyecto

El `biblioteca.json` del proyecto (docs/17 §6) usa hoy el esquema `redes.biblioteca/1` para otra cosa
(la lista plana de piezas que el proyecto usa). Con F25 pasa a **`redes.biblioteca.proyecto/1`** y
guarda, además de las piezas horneadas, los **elementos fijados** del proyecto (§6.3). Sin conversión:
nada está en producción (D10, memoria «sin legacy»); los demos y pilotos se regeneran. Los nombres los ratificó el usuario
el 10/12 (D135).

## 6. Capas y versiones (D130)

### 6.1 Dónde vive cada capa (P8)

| Capa | Dónde | Quién escribe | Cómo la encuentra Redes |
|---|---|---|---|
| **oficial** | `biblioteca/` junto a `redes.exe` en el paquete (D23); en el repo, `biblioteca-oficial/` | solo el equipo de Redes, con revisión (P9) | la CLI y la app pasan la ruta al núcleo; `--sin-oficial` o la preferencia de la app la apagan, nunca el `.redes` (D142) |
| **empresa** | carpeta compartida: unidad de red o repo git | la empresa (Redes solo la lee; `importar --capa empresa` copia un elemento validado) | `REDES_BIBLIOTECA` (la misma variable de F20-13: la caché compartida de horneado sigue en `biblioteca/horneado/`, los elementos van en `elementos/`) |
| **usuario** | perfil del usuario: `%APPDATA%\Redes\biblioteca` | el usuario | `REDES_BIBLIOTECA_USUARIO` o la ruta por omisión (D142) |

El núcleo **no lee el entorno** (F15-08): la CLI y la app arman `LibraryRoots {oficial, empresa,
usuario}` y lo pasan. Todo acceso a disco va por `storage::Storage` y `sources::Fuentes`
(`MemoryStorage` y `FuentesMemoria` en las pruebas).

### 6.2 Resolución

1. Una referencia **con capa** (`empresa/valvulas/compuerta-bridada@2.1`) se busca solo en esa capa.
2. Una referencia **sin capa** se busca en usuario → empresa → oficial; gana la **más cercana**
   (P5). Si la encuentra en más de una, avisa `W_ELEMENTO_SOMBREADO` nombrando las capas, y el
   proyecto fija la capa que ganó (§6.3): abrir el proyecto en otra máquina no la cambia.
3. En el plan y en el proyecto la versión es **exacta** (`@1.0`): no hay «la última». Solo un
   componente dentro de un manifiesto puede pedir la mayor (`@1`), y al fijar se guarda la menor que
   resolvió. `redes biblioteca lista --versiones` dice qué versiones hay para elegir.
4. Una capa apagada no participa. Un elemento de la oficial apagado o sombreado sigue siendo
   legible por su referencia con capa si el proyecto ya lo fijó (se usa su copia, §6.3).

### 6.3 Fijar (P4)

Cuando un elemento entra al proyecto (por el plan o por el `Comando` `asignar_elemento`, D136), el proyecto guarda:

- en el nodo, el atributo `elemento` = referencia completa con capa y versión, y sus parámetros;
- en el `.redes` (campo `elementos`, F25-05; no en `biblioteca.json`, para que `validar`, que es
  puro, y la apertura sin bibliotecas lo lean del proyecto), por referencia, el **árbol
  resuelto**: cada elemento de cada nivel con su capa, su versión exacta y su huella BLAKE3, y la
  lista de archivos con tamaño y BLAKE3;
- en `biblioteca/elementos/<huella>/` del proyecto (los 16 primeros hexadecimales de la huella),
  la **copia** de los `.glb` y manifiestos del árbol resuelto (como la compartida copia a la caché
  del proyecto, D17, F20-13).

El proyecto se abre solo, en otra máquina, sin las bibliotecas. Si la biblioteca trae la misma
referencia con otra huella (alguien tocó una versión publicada), el proyecto sigue con su copia y
avisa `W_ELEMENTO_ALTERADO`; `redes biblioteca validar --capa` lo marca como error de la capa. El
aviso lo da toda orden de la CLI al abrir el proyecto, comparando con el índice de cada capa (§6.4)
sin abrir manifiestos: unos bytes cambiados sin rehacer el índice solo los ve `validar --capa`. La app
no lo comprueba al abrir (F25-06, D-1 (a)).
Cambiar de versión es un acto explícito (`asignar_elemento`, `redes biblioteca fijar`; D136) que
entra en el journal.

### 6.4 Índice por capa (datos: miles de elementos)

`indice.json` (`redes.biblioteca.indice/1`) por capa: por elemento, `id`, `version`, `nivel`,
`familia_redes`, `subtipo`, `huella` y ruta. Lo escribe `redes biblioteca validar --capa <raíz>
--indexar` (la oficial lo trae hecho en el paquete). Redes lo carga en un `BTreeMap` por
`(id, version)` y otro por `(familia_redes, subtipo)`: buscar es logarítmico y no abre ningún
`elemento.json` hasta que se usa. Un índice que no cuadra con las carpetas (falta, sobra o cambió la
huella de un manifiesto) avisa `W_BIB_INDICE_DESACTUALIZADO` y Redes recorre la capa (más lento,
igual de correcto). Meta medida en F25-23: 5 000 elementos, `lista` < 200 ms con índice, resolver un
nivel 3 de 10⁵ instancias < 300 ms.

### 6.5 Lo que fija F25-03 (`library_layers`)

- `LibraryRoots` lo arma la CLI (`crates/redes-cli/src/layers.rs`): usuario de
  `REDES_BIBLIOTECA_USUARIO` o `%APPDATA%\Redes\biblioteca`; empresa en `elementos/` de
  `REDES_BIBLIOTECA`; oficial de `REDES_BIBLIOTECA_OFICIAL` o `biblioteca/` junto al programa.
  `--sin-oficial` la deja fuera. Decisión menor: `REDES_BIBLIOTECA_OFICIAL` existe porque en el repo
  la oficial vive en `biblioteca-oficial/`, donde no hay programa (F25-12 y su CI la usan). Una capa
  cuya carpeta no existe está vacía.
- La versión `MAYOR.MENOR` se lee sin ceros a la izquierda (`01.0` no es versión) y se compara como
  número. `@1` da la menor más alta de la mayor 1 en la capa que gana.
- Referencia: `[capa/]familia/nombre@versión`. `ElementRef::parse` da `None` si está mal formada; el
  código `E_BIB_REFERENCIA` con su campo llegó con F25-04 (§6.6).
- La huella del índice es BLAKE3 de los bytes de `elemento.json` (decisión menor: los bytes y no una
  forma canónica, para que cualquier edición de una versión publicada se vea). La del árbol fijado
  es de F25-06.
- El índice se usa solo si nombra exactamente las carpetas de elementos de la capa; la `ruta` de una
  entrada debe ser `id/versión`, y la carpeta se arma siempre desde la identidad, nunca desde lo que
  diga el índice. Con el índice al día, la huella de un manifiesto se comprueba al usarlo (resolver):
  si cambió, avisa `W_BIB_INDICE_DESACTUALIZADO` y la entrada toma la huella leída. `validar --capa`
  lee todos los manifiestos y compara el índice entero.
- `importar --elemento` valida con `check_element` antes de tocar la capa. Luego, con el cerrojo de
  `indice.json` (el de F20-13), comprueba que la versión no esté publicada, copia (el
  `elemento.json` el último: una copia cortada no es un elemento) y anota el índice. Si la capa no
  tenía índice, lo crea recorriéndola. Decisión menor: reimportar la misma versión con los mismos
  archivos no es error (`ya_estaba`); con otro contenido es `E_BIB_VERSION_PUBLICADA`. Solo se
  comparan los archivos que trae la entrega.
- `lista` lista elementos solo con `--capa`, `--nivel`, `--versiones` o `--sin-oficial`; sin ellas
  sigue listando las piezas del proyecto o de la compartida (decisión menor, para no cambiar lo que
  ya usan los agentes). `--familia` de §11 no entra en F25-03.
- Queda para después: comparar una menor con la anterior (D140: la menor no altera medidas,
  conexiones, parámetros ni despiece). `--estricto` llegó con F25-12 (§13.1).

### 6.6 Lo que fija F25-04 (`library_assembly`)

- Módulo nuevo `library_ref`, debajo de `library_element` y `library_layers`, con `Layer`,
  `Version`, `VersionRequest`, `ElementRef` e `is_identity_part`. Así el validador comprueba las
  referencias de un manifiesto sin que `library_element` dependa de `library_layers`, lo que sería
  un ciclo de capas. `library_layers` los reexporta.
- **Lo que se ve sin abrir otro elemento** lo comprueba ya `check_element` (`validar --elemento`,
  `validar --capa`, `importar --elemento`) con `E_BIB_REFERENCIA`:
  - una referencia mal formada;
  - `cantidad` 0, o distinta del número de instancias cuando las hay;
  - una instancia con posición no finita o un giro que no es un cuaternión unitario
    (tolerancia 10⁻³);
  - una unión que no es `<parte>.<conexión>` o cuya parte no es exactamente un componente.
- **Lo que pide abrir otros** lo comprueba la resolución (`resolver`, `arbol`). `validar` e
  `importar` no lo hacen: las referencias pueden apuntar a capas que no son la que se valida.
  - Elemento o versión que no está, y componente de nivel mayor: `E_BIB_REFERENCIA`.
  - Conexión de una unión que no existe en el componente: `E_BIB_REFERENCIA`.
  - Parámetro no declarado, fuera de `valores` o fuera de `rango` (también fuera de su paso, con
    tolerancia 10⁻⁹ de paso): `E_BIB_REFERENCIA`. Los números se comparan por valor (`150` es
    `150.0`). Un parámetro declarado que no se pide no es error: queda sin dato.
  - Un ciclo: `E_BIB_CICLO`, con la cadena de elementos.
  - Profundidad o instancias de más: `E_BIB_ENSAMBLE_GRANDE`.
  - Un manifiesto que no parsea o cuya identidad no es la de su carpeta: `E_BIB_ELEMENTO_INVALIDO`.
- **Dos pasos.** El primero lee cada elemento una vez, en profundidad. Resuelve sus referencias,
  detecta ciclos por la pila de elementos y mide la altura y las instancias de debajo. Nada de eso
  depende de los parámetros. El segundo arma los nodos con sus parámetros, uno por `(elemento,
  parámetros)` y compartido (`Arc`), así que un árbol de 10⁶ instancias ocupa lo que sus elementos
  distintos.
- **Profundidad.** Son los saltos de referencia desde el elemento pedido hasta su pieza base más
  honda, como máximo 6. Se corta al entrar en el séptimo nivel. Un elemento ya leído más arriba se
  vuelve a medir donde cuelga, por su altura. Un ciclo de más de 7 elementos da
  `E_BIB_ENSAMBLE_GRANDE` antes que `E_BIB_CICLO` (decisión menor).
- **Instancias resueltas.** Cada componente suma su `cantidad × (1 + instancias de debajo)`, con
  aritmética saturada. Cuentan también los componentes que no se dibujan. Más de 10⁶ se rechaza
  antes de armar nada. El elemento pedido no cuenta.
- **Subpieza y ruta.** El aplanado (`Assembly::placed`) recorre el árbol en preorden, en el orden de
  los manifiestos y de sus instancias, y solo baja por lo que se dibuja. La subpieza es
  `<parte>/<índice>`, con el índice corrido por parte sobre todo el árbol y empezando en 1
  (decisión menor). El código del nodo se le antepone al colocar (F25-05). La ruta es
  `parte índice › …`, con el índice de la instancia dentro de su componente.
- **Transformaciones.** `Transform {pos, rotation}`, cuaternión `[x, y, z, w]` como en glTF,
  normalizado al leerlo. Se compone en `f64` desde la raíz: `padre ∘ local`.
- La huella de cada elemento es BLAKE3 de los bytes de su `elemento.json` tal como se leyó, la
  misma regla que el índice.
- Las uniones se comprueban y se publican en `arbol`. Contar su tornillería es de F25-07 (D113).

## 7. Importación y validación (D131)

`redes biblioteca validar --elemento <carpeta>` y `--capa <raíz>` comprueban sin escribir nada;
`redes biblioteca importar --elemento <carpeta> --capa usuario|empresa` valida y, si pasa, **copia**
la carpeta a la capa (escribir en una capa es copiar un elemento validado, no crearlo ni editarlo,
P6). La oficial no admite `importar`: solo crece por aportación revisada (P9, F25-22).

| Comprobación | Resultado |
|---|---|
| esquema, campos obligatorios, campo ajeno, `id`/`version` distintos de la carpeta | `E_BIB_ELEMENTO_INVALIDO` con archivo y campo |
| **ruta fuera de la carpeta**: absoluta, con `..`, con unidad, UNC, o que tras resolver enlaces sale de la carpeta del elemento | `E_BIB_RUTA_FUERA` |
| **archivo ejecutable o ajeno**: solo se admiten `.json`, `.glb`, `.txt`, `.md` y, en `fuente/`, `.blend`, `.sc`, `.py` de una receta y `.json`; nada se ejecuta al importar ni al validar | `E_BIB_ARCHIVO_NO_ADMITIDO` |
| tamaño: `.glb` > 64 MB o carpeta > 256 MB | `E_BIB_ELEMENTO_GRANDE` |
| licencia ausente | `E_BIB_ELEMENTO_INVALIDO` (campo `licencia`) |
| `unidades` ≠ `m`; caja del `.glb` incompatible con sus conexiones (una conexión a más de 1 cm fuera de la caja) | `E_BIB_UNIDADES` |
| conexiones: nombre repetido, eje no unitario, DN ausente en una conexión a tubo | `E_BIB_CONEXION` |
| partes: cada objeto con malla tiene `redes_parte` declarado en `despiece`, `no_se_cuenta` o como `parte` de un componente; cada parte declarada tiene objetos (reutiliza `user_piece`) | `W_DESPIECE_NO_DECLARADO`, `W_DESPIECE_SIN_OBJETO` (como hoy) |
| ficha y filas sin fuente; `dibujo` con cantidad que suma; volumen fuera de tolerancia (docs/17 §15) | `W_DESPIECE_INVALIDO`, `W_DESPIECE_CANTIDAD` |
| triángulos medidos > tope del nivel (0 → 20 000; 1 → 60 000; 2–3 → 300 000 propios, sin contar componentes; D143) | `W_BIB_TRIANGULOS` (se importa; el LOD lo alivia) |
| componente: referencia mal formada, versión que no existe, nivel mayor que el padre, parámetros fuera de lo declarado, cantidad ≠ instancias | `E_BIB_REFERENCIA` |
| ciclo en el árbol, profundidad > 6, > 10⁶ instancias resueltas (al resolver: `resolver`, `arbol`; §6.6) | `E_BIB_CICLO`, `E_BIB_ENSAMBLE_GRANDE` |

Los `E_*` rechazan el elemento (no entra en la capa); los `W_*` lo dejan entrar con `despiece.estado`
`invalido` o el aviso, y el elemento sale en `sin_despiece` en la lista de materiales (nunca a
medias, como hoy). Cada código es una fila nueva de `ErrorCode` (D41).

Seguridad: una biblioteca de terceros es **solo datos**. Redes nunca ejecuta lo que hay en `fuente/`
al importar, validar, resolver o dibujar. Generar una variante (§8.3) sí ejecuta Blender o SolidCraft
con un guion: solo con guiones de la capa oficial, salvo que el usuario confíe en otra capa de forma
explícita (`--confiar-capa empresa`, anotada en el sobre con la huella del guion), nunca desde la
app (D138). El `.glb` se lee con el lector actual, que ya rechaza archivos truncados, ciclos y
cuentas imposibles (`E_GLB_*`).

Lo que fija F25-02 (`library_element/folder.rs`):
- La carpeta se recorre por el puerto `Fuentes` (`list_files`), sin seguir enlaces ni uniones.
  Un enlace que lleva fuera es `E_BIB_RUTA_FUERA`, y no da además el aviso de extensión.
  Un enlace que queda dentro se admite. Un enlace a carpeta cuenta como archivo sin extensión.
- Cada ruta nombrada (`elemento.json`, `modelo`, `modelo_simple`, `origen.fuente`) se confina dos
  veces: por su forma (vacía, absoluta, UNC, con unidad o `:`, con `..`) y por su ruta canónica
  (`canonical`). Lo que sale no se lee.
- Topes de lectura: `elemento.json` 8 MB (decisión menor de F25-02: un nivel 3 con miles de
  instancias cabe de sobra), `.glb` 64 MB y carpeta 256 MB. Los archivos se leen con `take`, así
  que un archivo mayor nunca se lee entero.
- Medir el `.glb` tiene sus propios topes: 2 millones de triángulos y 128 MB de accesores leídos,
  contando cada nodo o primitiva que repite una malla (`MeshReadLimits`). La cola de nodos tampoco
  pasa de 10 000.
- El JSON anidado sin fin se corta en la recursión de `serde_json`. Los vértices que una matriz
  lleva al infinito no se miden.
- Ningún archivo del módulo nombra `std::process`, y una prueba lo vigila.

## 8. Colocación desde el plan (D132)

### 8.1 El plan

`redes.plan/1` admite por nodo:

```json
"elemento": {
  "ref": "oficial/valvulas/compuerta-bridada@1.0",
  "parametros": { "dn_mm": 150, "pn": 10 },
  "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150"
}
```

- `ref` sin capa se resuelve por cercanía (§6.2) y se fija con la capa que ganó.
- Los parámetros vienen del plan con su fuente. Si el nodo ya declara el mismo dato (`dn` del nodo)
  y no coincide, es una **discrepancia** que `validar` muestra (no se corrige; mismo criterio que
  D117).
- `elemento` generaliza el `modelo` de hoy (`biblioteca aplicar`): un modelo propio importado con
  F20-15 se vuelve un elemento de la capa usuario (F25-12 migra el camino).

### 8.2 Colocar y conectar

Redes coloca el elemento en el nodo (posición, bocas en el eje de sus tubos o, sin tubos, cota de
solera con `apoyo` (D149), giro hacia sus tubos) y
une cada tramo a la `conexion` cuyo DN y rumbo le corresponden, como hoy con las anclas
(`pipe_layout::wall_offset`, `piece_anchors`): **solo dibujo**, ningún vértice del diseño se mueve
(D46 P1). Una conexión sin tubo o un tubo sin conexión libre se dibuja igual y `validar` lo dice
(regla `elemento_conexion`, `aviso`).

### 8.3 Variantes paramétricas (P12)

Un elemento con `parametros` y `origen.fuente` genera la variante pedida con su herramienta, como
`hornear` (D16): clave = BLAKE3(huella del elemento + parámetros canónicos), salida en la caché del
proyecto (y en la de empresa si la pieza no lee nada del sitio, F20-13). Determinista: los mismos
parámetros dan los mismos bytes. La app nunca ejecuta la herramienta; sin Blender o SolidCraft, la
CLI sirve lo que hay en caché y, si falta, `E_BLENDER_NO_ENCONTRADO` o `E_SOLIDCRAFT_NO_ENCONTRADO`
sin tocar nada.

### 8.4 Si no está (P19)

Elemento que no existe en ninguna capa encendida, versión que no existe o parámetros fuera de rango:

- el nodo se dibuja con su **pieza de respaldo** (D14) y el rótulo «elemento no encontrado»;
- la CLI devuelve `W_ELEMENTO_NO_ENCONTRADO` con la referencia y el nodo (la importación sigue: `ok`);
- `validar` da el hallazgo `elemento_sin_biblioteca` (`aviso`), con la referencia pedida;
- la lista de materiales pone una línea «sin dato» para ese nodo, sin sumar (D112 b).

### 8.5 Lo que fija F25-05 (`pinned_element`, `library_pin`, `library_placement`)

- `redes.plan/1` admite `elemento: {ref, parametros, fuente}` en un nodo, sin otros campos. El nodo
  guarda `elemento: {pedida, referencia, parametros, fuente, motivo}`: `pedida` es lo que escribió
  el plan; `referencia`, la completa con capa y versión cuando se fijó; `motivo`, por qué no.
- `importar plan` (y `aplicar` con un lote) busca en las capas que arma la CLI (`--sin-oficial`
  apaga la oficial). Fija el árbol con `resolve_assembly` y pasa **cada** elemento por
  `check_element`: uno que no lo pasa cuenta como no encontrado (decisión menor). Una versión
  `@MAYOR` se rechaza en el plan: ahí va exacta (decisión menor). Sin capas, solo se reutiliza
  una referencia ya fijada en el proyecto.
- La importación no falla por un elemento: avisa `W_ELEMENTO_NO_ENCONTRADO` (y los avisos de las
  capas, como `W_ELEMENTO_SOMBREADO`) y el sobre trae `elementos_fijados` y
  `elementos_no_encontrados`. Las copias se escriben al guardar, junto al `.redes`; guardar en otra
  carpeta copia desde la de origen.
- Colocación (`library_placement`): una rotación candidata por cada par tubo y conexión de DN igual
  (un tubo sin DN casa con cualquiera); se queda con la que asigna más tubos, luego la que hace
  entrar el agua por la `entrada`, luego la de menor error angular (tolerancia 45°). La base deja
  las bocas emparejadas en el eje dibujado de sus tubos: el eje menos la Z de cada conexión, en
  promedio si son varias (un tubo sin cota dibujada en el nodo no entra). Solo si ninguna conexión
  se empareja va el `apoyo` a la solera del nodo; sin apoyo ni tubos, el origen a la solera (D149,
  VR-01). La colocación dice cómo quedó (`placed_by`: en el eje de qué tramos, sobre su apoyo o en
  la solera) y, con apoyo y tubos, la diferencia entre la altura que daría el apoyo y la de las
  bocas (`support_offset_m`), que no se aplica ni corrige nada. Las anclas
  `<conexion>__<tramo>` alimentan `pipe_layout::wall_offset` como las de un `modelo`: solo
  dibujo (D46 P1). Sin malla (`modelo` ausente) se dibuja el respaldo.
- `validar` gana tres reglas de aviso: `elemento_sin_biblioteca`, `elemento_conexion` (conexión
  libre o tubo sin conexión) y `elemento_parametro` (decisión menor: la discrepancia de §8.1 tiene
  su propia regla; hoy compara `dn_mm` con `attrs.diametro_nominal`).
- La ida y vuelta por DXF y `reimportar` no traen el `elemento` (pendiente: F25-24).

### 8.6 Lo que fija F25-06 (`asignar_elemento`, `redes biblioteca fijar`, D136)

Decisiones menores de la spec (`docs/changes/archive/2026-12-15-fijar-elemento/spec.md`) y de su puerta 2:

- La versión va exacta, como en el plan (`@MAYOR` sin menor se rechaza).
- Un elemento no encontrado o rechazado **rechaza el `Comando`** (es un acto explícito), a diferencia
  de la importación, que avisa y dibuja el respaldo. Todo o nada: el `.redes`, sus copias y su
  journal quedan idénticos.
- Códigos (puerta 2, duda 2), sin código nuevo: referencia mal formada, `@MAYOR`, fuera de las capas
  encendidas o parámetros del nodo fuera de lo que declara el elemento → `E_BIB_REFERENCIA`; un
  elemento que no pasa `validar` → su `E_BIB_*`; familia del elemento distinta de la del nodo, código
  y familia a la vez o ninguno → `E_ARG_INVALID`; código inexistente o familia sin nodos →
  `E_STATE_NOT_FOUND`; huella de la petición distinta de la de la capa →
  `E_BIB_VERSION_PUBLICADA`. Las descripciones de `E_BIB_REFERENCIA` y `E_BIB_VERSION_PUBLICADA`
  nombran `fijar`.
- La petición que no cambia ningún nodo no entra en el journal ni sube la revisión (CA-11); un
  código repetido cuenta una vez.
- El campo `pedida` del nodo pasa a ser la referencia que pidió `fijar`; un nodo que no tenía
  elemento queda sin parámetros y con fuente vacía (el inspector dice «—»).
- Un árbol que ningún nodo usa sale del proyecto en el mismo paso (CA-12); guardar borra, después de
  escribir el `.redes`, las carpetas de `biblioteca/elementos/` que el `.redes` en disco citaba y
  el proyecto ya no cita, salvo las que cita un rescate u otro `.redes` de la carpeta (sin
  distinguir mayúsculas: `b.REDES` cuenta) o (en la app) un paso del historial de deshacer; si
  alguno no se puede leer, no se borra nada. Una copia que el proyecto nunca citó no la borra
  nadie más que quien la deja de citar (puede estar en el historial de otra ventana); queda en la
  carpeta. La carpeta de copias es de la carpeta del proyecto: guardados y rescates la retienen
  (`biblioteca/elementos.cerrojo`) desde escribir copias hasta borrarlas (revisar, ronda 2, B1).
- Si una copia que el proyecto cita ya no está junto al `.redes` y el proyecto no trae sus bytes
  (un `Ctrl Z` tras que otro proyecto de la carpeta la quitara), guardar se rechaza con
  `E_PROJ_COPIA_DANADA` antes de escribir nada y dice qué hacer (B1).
- Una copia que no se pudo borrar tras escribir el `.redes` no deshace el guardado: la orden sale
  `ok:true` con `data.copias_sin_borrar` (`copia`, la carpeta junto al proyecto, y `motivo`) y la
  app lo dice en la barra y avanza su base (B2).
- La familia del elemento debe ser la del nodo cuando el elemento la declara.
- Sin capas encendidas, `fijar` solo acepta una referencia con capa que el proyecto ya fijó (como
  F25-05). `aplicar --comandos` arma las capas como antes, sin `--sin-oficial` (F25-25).
- `W_ELEMENTO_ALTERADO` (D-1 (a)): lo da la CLI al abrir un `.redes` con árboles fijados, comparando
  la huella de cada elemento con la que anota el `indice.json` de su capa, sin abrir manifiestos ni
  recorrer la capa; unos bytes cambiados sin reindexar los marca `validar --capa`. La app no lo
  comprueba (lo gana con el panel Bibliotecas, F25-14).
- La pieza propia (D-2 (a)) entra con `biblioteca importar --glb … --capa usuario` y, fijada, el nodo
  cuenta las filas del despiece de su elemento raíz con su fuente y su densidad (D51), guardadas en
  la `ficha` del árbol fijado (`despiece` o `sin_despiece`); un despiece que no está en metros o no
  es `redes.despiece/1` no se copia (`W_DESPIECE_INVALIDO`). Niveles, pernería y bridas: F25-07.
- El `.redes` sube a `redes.project/11` sin migración (D-3 (a), D10).

## 9. Conteo jerárquico (D133)

### 9.1 Cómo se cuenta

`cantidades` recorre el árbol resuelto de cada nodo y multiplica: `cantidad del componente ×
cantidad en el padre × …` hasta las piezas base y las filas de despiece propias de cada nivel. La
lista sale del **árbol de referencias**, nunca de la GPU (D118). Reglas que no cambian:

- solo cuenta lo que tiene fuente; `dibujo` y `sin_dato` salen «—» con cuántas veces aparecen (D112);
- la tornillería de una unión se cuenta una vez, en la unión (D113, F24-25b);
- caras con DN o taladrado distinto en una unión → discrepancia y «—» (D117);
- sin precios (D3).

### 9.2 Agrupar por nivel (P20)

`redes cantidades --grupo nivel [--nivel 0|1|2|3|4]` agrupa por red, instalación, sala o equipo y
cada grupo suma hasta las piezas base:

```
red agua ......................................................
  instalación PTAP-FL1  oficial/plantas/floculador-hidraulico@1.0
    sala  camara_valvulas  oficial/salas/camara-valvulas-floculador@1.0
      equipo  VC-1  oficial/valvulas/compuerta-bridada@1.0 (DN 150, PN 10)
        perno hexagonal M16 × 60 ISO 4017 ........ 8 u  (ISO 4017:2022)
        cuerpo fundición GG25 ..................... —   (dibujo)
    ...
  total piezas base: perno hexagonal M16 × 60 .... 32 u
```

`--grupo despiece` sigue igual (lista plana). El CSV lleva una columna `ruta` con la ruta de ensamble.

### 9.3 Medido del modelo (P21)

Una fila de despiece con `"medir_del_modelo": true` toma su cantidad de la malla del `.glb`:

- `m3`: volumen de los objetos de esa parte (malla cerrada y múltiple, la misma medida de
  `user_piece`); si no es cerrada, «—» con motivo;
- `m2`: área de los objetos de esa parte. El autor modela la superficie que quiere medir (por
  ejemplo, la cara de encofrado como objeto propio): Redes **no deduce** el encofrado de un sólido.

La fuente de la fila es «medido del modelo `<capa>/<id>@<versión>/modelo.glb`». Sin la marca, una
fila sin cantidad sigue «—»: medir el modelo es una decisión del autor, no un relleno de Redes.

## 10. LOD derivado

- Al importar o fijar un elemento, Redes genera la versión simple con `scene_lod::reduced_model`
  (determinista) y la guarda en la caché del proyecto (`biblioteca/elementos/<huella>/simple.glb`),
  nunca dentro de la capa (la oficial es de solo lectura). Es un derivado, no una edición (P15).
- Si el manifiesto trae `modelo_simple`, se usa esa; el validador comprueba que tenga a lo sumo un
  tercio de los triángulos y quepa en la caja del completo.
- La caja sigue siendo el tercer nivel (F21-12). Cantidades, despiece y exportaciones leen siempre la
  malla completa.
- En un ensamble, cada componente usa su propio LOD por distancia; los pernos siguen la regla de
  D118 (solo < 15 m).

## 11. CLI

Órdenes nuevas o ampliadas de `redes biblioteca` (en español, sobre `redes.envelope/1`; `ok:false`
⇔ salida ≠ 0):

| Orden | Qué hace | Opciones |
|---|---|---|
| `biblioteca lista` (ya existe) | elementos de las capas encendidas, con nivel, versión, capa y si están sombreados | `--capa oficial\|empresa\|usuario`, `--nivel`, `--familia`, `--versiones`, `--compartida` (la de hoy) |
| `biblioteca validar` | valida un elemento o una capa entera sin escribir; `--indexar` escribe `indice.json` en una capa empresa o usuario | **`--elemento <carpeta>`** o **`--capa <raíz>`**, `--estricto` (los `W_` fallan; lo usa el CI de la oficial) |
| `biblioteca importar` (ya existe) | además del `.glb` suelto de hoy: valida y copia un elemento a una capa | `--elemento <carpeta>`, `--capa usuario\|empresa` |
| `biblioteca resolver` | árbol aplanado de una referencia con parámetros: instancias, versiones y huellas de cada nivel; solo lectura | **`<ref>`**, `--parametros p.json`, `--sin-oficial` |
| `biblioteca arbol` | árbol por niveles con cantidades y fuentes (lo que `--grupo nivel` haría con un solo elemento) | **`<ref>`**, `--parametros` |
| `biblioteca fijar` | cambia el elemento o la versión de unos nodos con el `op` `asignar_elemento` (D136) | `--elemento <ref> (--codigo C… \| --familia F)` |
| `cantidades --grupo nivel` | conteo jerárquico (§9.2) | `--nivel` |

Las órdenes que no cambian el proyecto no lo guardan (la CLI guarda en un solo sitio, D50). `redes
esquema` publica las órdenes y los códigos nuevos.

## 12. Relación con las skills

- **`redes-modelado`** (D5, sin guiones): se amplía con `references/elemento.md`: cómo publicar un
  elemento (carpeta, manifiesto, niveles, componentes por referencia, conexiones, licencia, versión),
  cuándo usar Blender y cuándo SolidCraft (D128) y cómo armar una sala o instalación como ensamble que
  referencia elementos. El flujo termina con `redes biblioteca validar --elemento` en verde y
  `importar --capa usuario`. La regla de siempre: medidas con fuente o «dibujo».
- **`redes-catalogo`**: no cambia de contrato. El catálogo del fabricante (D22, D106) sigue siendo la
  fuente de especificación; un elemento paramétrico toma sus parámetros (DN, PN, taladrado) de la fila
  del catálogo cuando el proyecto lo tiene, y su ficha cita el catálogo.
- **`redes-ingesta`**: `references/plan.md` documenta el campo `elemento` del nodo. El agente mapea la
  parte del programa de origen (Civil 3D, EPANET) a una referencia de la biblioteca con
  `redes biblioteca lista`; si no hay una que corresponda, **no inventa**: deja el nodo sin `elemento`
  y Redes usa el respaldo.

## 13. Base oficial v1 (D134)

| Grupo | Nivel | Herramienta | De dónde sale |
|---|---|---|---|
| Las 36 recetas actuales (tubo, codo, tee, reducción, pozo, válvulas, hidrante, ventosa, purga, captación, unidades de planta, tanques…) | 0–1 | Blender | `tools/blender/*.receta.json`, publicadas como elementos con `origen.fuente` = la receta (F25-12) |
| Válvula de compuerta DN 150 PN 10 del piloto | 1 | SolidCraft | F24-30 (F25-13) |
| Bridas y pernería PN 10/16 (brida, perno, tuerca, arandela, empaque) | 0 | SolidCraft o Blender | F25-16; absorbe la parte de pernería de F24-33 |
| Válvulas y llaves de paso bridadas | 1 | SolidCraft | F25-17; absorbe F24-33 |
| Bombas | 1 | Blender | publica la receta de F24-21 (F25-18) |
| Medidor y acometida | 1 | Blender | publica F24-22 y F24-23 (F25-19) |
| Sumidero | 1 | Blender | publica F24-26 (F25-20) |
| Floculador completo (vitrina) | 3 | Blender + SolidCraft | F25-21; absorbe F24-32 |

La base oficial es una **biblioteca visible**, no una norma incrustada (D116, A28, memoria «normas del
usuario»): cada ficha cita su fuente (norma o fabricante con edición y tabla), el usuario puede
sombrearla con su capa o apagarla, y la especificación que da el catálogo del proyecto manda sobre la
de la oficial en el conteo: catálogo o norma del usuario → plan → base oficial (con su cita
visible); sin ninguna, «—» (D139). El resto de familias lo amplían los usuarios.

### 13.1 Lo que fija F25-12 (las 36 recetas)

- **Dónde.** `biblioteca-oficial/` en el repo, con su `indice.json` hecho; `empaquetar.ps1` la copia
  como `biblioteca/` junto a `redes.exe`. Un elemento por receta, `<familia>/<nombre>/1.0/`:
  `tuberias/tubo`, `accesorios/{codo,tee,reduccion,adaptador-brida-espiga,junta-desmontaje}` (nivel 0),
  y de nivel 1 las válvulas (`valvulas/valvula-bridada`, `purga`, `ventosa`), el hidrante, el pozo,
  la captación, las cámaras, la descarga, el Parshall, la alcantarilla vial, la caseta, el tanque,
  la desinfección, la laguna y las catorce unidades de planta como `plantas/<unidad>-obra-civil`
  (la del floculador es `plantas/floculador-obra-civil`, la que nombra §5.5).
- **Qué trae cada uno.** `elemento.json` con `licencia: CC-BY-4.0` y `autor: Redes` (D141);
  `familia_redes` y, si la receta lo fija, `subtipo` de su `.receta.json`; `origen` Blender 5.1 con
  `fuente: fuente/X.receta.json`; y en `fuente/` la receta, su guion, `redes_bake.py` y sus módulos,
  **byte a byte iguales** a `tools/blender` (la prueba `redes-core/tests/biblioteca_oficial.rs`
  falla si una receta cambia sin publicar otra versión del elemento, D140).
- **El modelo.** `modelo.glb` es una **variante de muestra**: un piloto versionado de
  `tools/blender/piloto/` horneado por esa receta (git guarda el mismo blob una vez; no hay `.glb`
  nuevos salvo los cinco pilotos de `piloto/oficial/` para las recetas que no tenían: reducción,
  ventosa, adaptador, junta de desmontaje y alcantarilla vial). Decisión menor: no se versionan
  variantes por DN ni por medida; las da la receta al hornear (§8.3).
- **La ficha es de dibujo.** `material: segun_plan`, `se_cuenta: false`, `fuente.tipo: dibujo` con la
  cita de la receta y del piloto: la muestra no es una pieza que se cuente; en un proyecto, medidas,
  material y cantidades salen del plan y del catálogo al hornear (D16, D22). Decisión menor: sin
  `parametros` en el manifiesto; los declara el contrato de la receta.
- **Despiece sin cantidades.** Una fila por partida `m3` o `u` del despiece de la receta, con
  `cantidad` vacía y el motivo (la da la receta al hornear); lo que la receta dibuja y no cuenta va
  en `no_se_cuenta` (las embocaduras, el agua dibujada). Las partidas en `m` o `m2` (sin dato en la
  receta) quedan en el despiece que escribe el horneado: el contrato de filas solo admite `m3` y `u`.
- **Conexiones.** Las anclas `entrada`/`salida`/`boca`/`desague` del piloto, en el marco del
  elemento, con el DN del piloto y el eje horizontal desde el centro de la caja hacia el ancla. La
  unión es la que la receta dibuja: espiga y campana en el tubo, campana en codo, tee y reducción,
  brida en válvulas y junta de desmontaje, brida y espiga en el adaptador, y `pasamuro` (valor
  nuevo) en la obra civil. La purga, la ventosa y el hidrante no traen conexiones: su receta no
  dibuja la unión con la línea, y no se inventa (decisión menor). Un ancla que cae fuera de la
  caja del modelo (la tubería llega bajo la losa: la entrada y la salida de la desinfección, la
  salida del tanque) tampoco es conexión, porque una conexión toca el modelo (`E_BIB_UNIDADES`).
  `apoyo` es el ancla `solera`.
- **`hornear` toma sus recetas de la oficial.** `--receta X` (por nombre) se busca en `--recetas`,
  luego en la capa oficial (`library_layers::layer_recipes`: el `origen.fuente` de la versión más
  alta de cada elemento, solo si es `fuente/X.receta.json`) y por último en `tools/blender` junto al
  programa; `--catalogo` sin `--receta` usa las de la oficial. Blender corre una **copia** de los
  archivos de la receta (`LoadedRecipe::run_files`, en `horneado/lote-<pid>/`, que se borra), así que
  la capa oficial nunca gana un `__pycache__`. La clave no cambia: la cadena demo dibuja y cuenta lo
  mismo (`cantidades` sin diferencias).
- **`--estricto`.** `biblioteca validar --elemento|--capa … --estricto`: si no hay errores pero sí
  avisos, sale `E_BIB_ESTRICTO` (salida ≠ 0) y `--indexar` no escribe. El CI corre
  `redes biblioteca validar --capa biblioteca-oficial --estricto` tras el release.
- **El `.glb` suelto entra a una capa.** `biblioteca importar --glb X --familia F --capa
  usuario|empresa --licencia L [--nivel 0|1]` escribe el elemento al lado del `.glb`
  (`.X.elemento-<pid>/`, que se borra), lo valida e importa como `--elemento`: el modelo tal cual
  (sin normalizar, con sus partes y anclas), el despiece de `X.despiece.json`, el `apoyo` de su
  `solera`, la ficha de dibujo hasta que el autor cite fuente y sin conexiones (la pieza no dice sus
  uniones). Identidad `<familia sin puntos>/<nombre>@1.0`. Sin `--licencia`, `E_ARG_MISSING`; con
  `--escala` ≠ 1, `E_ARG_INVALID`. Sin `--capa` sigue el camino de F20-15 a la biblioteca del
  proyecto, que ninguna orden asigna ya a mano: `biblioteca aplicar` se retiró con `asignar_modelo`
  en F25-06 (D136, D-2 (a)); la pista hacia `--capa usuario` y `fijar` es F25-26.

## 14. Criterios de aceptación

1. **DADO** un elemento nivel 0 válido **CUANDO** se corre `biblioteca validar --elemento` **ENTONCES**
   `ok:true`, `estado: valido`, triángulos medidos iguales a los declarados y nada escrito en disco.
2. **DADO** un `elemento.json` con `"modelo": "../../otro/x.glb"` (o una ruta absoluta, UNC o un enlace
   que sale de la carpeta) **CUANDO** se valida o importa **ENTONCES** `E_BIB_RUTA_FUERA`, salida ≠ 0 y
   la capa intacta.
3. **DADO** una carpeta con un `.exe` o un `.bat` **CUANDO** se importa **ENTONCES**
   `E_BIB_ARCHIVO_NO_ADMITIDO`; **y DADO** un `.py` en `fuente/` **ENTONCES** se acepta y ninguna
   orden distinta de la generación (§8.3, D138) lo ejecuta.
4. **DADO** el mismo `valvulas/compuerta-bridada@1.0` en la capa usuario y en la oficial **CUANDO** el
   plan lo pide sin capa **ENTONCES** se usa el de usuario, sale `W_ELEMENTO_SOMBREADO` y el proyecto
   fija `usuario/…@1.0` con su huella.
5. **DADO** un proyecto que fijó `oficial/…@1.0` **CUANDO** se publica `@1.1` **ENTONCES** al abrirlo
   sigue con `@1.0`, la lista de materiales no cambia y `proyecto diff` no ve cambios.
6. **DADO** que alguien alteró los bytes de una versión publicada **CUANDO** se abre el proyecto
   **ENTONCES** usa su copia, avisa `W_ELEMENTO_ALTERADO` y `validar --capa` da error en esa capa.
7. **DADO** un equipo con 8 referencias a un perno **CUANDO** se resuelve **ENTONCES** hay una sola
   malla del perno en la caché de la GPU y 8 instancias; la lista de materiales da 8 u con la fuente
   del perno.
8. **DADO** el floculador nivel 3 **CUANDO** se corre `cantidades --grupo nivel` **ENTONCES** cada
   grupo suma hasta las piezas base, el total de la instalación es igual a la suma de `--grupo
   despiece` de sus piezas, y la tornillería de cada unión bridada sale una vez (falla con la suma
   por objeto).
9. **DADO** un ciclo (A usa B, B usa A) o un componente de nivel mayor que su padre **CUANDO** se
   valida **ENTONCES** `E_BIB_CICLO` o `E_BIB_REFERENCIA` nombrando los dos elementos.
10. **DADO** un plan que pide `oficial/bombas/inexistente@1.0` **CUANDO** se importa **ENTONCES**
    `ok:true` con `W_ELEMENTO_NO_ENCONTRADO`, el nodo con su respaldo, el hallazgo
    `elemento_sin_biblioteca` en `validar` y «sin dato» en la lista de materiales.
11. **DADO** una fila `m3` con `medir_del_modelo` y malla cerrada **CUANDO** se cuenta **ENTONCES** la
    cantidad es el volumen medido con fuente «medido del modelo …»; sin la marca, «—».
12. **DADO** el mismo elemento y los mismos parámetros **CUANDO** se resuelve dos veces, en dos
    máquinas **ENTONCES** el árbol, las huellas, la variante generada y el LOD son idénticos byte a
    byte.
13. **DADO** una capa con 5 000 elementos e índice **CUANDO** se corre `biblioteca lista` **ENTONCES**
    responde en < 200 ms (cifra en docs/21); sin índice, el mismo resultado con
    `W_BIB_INDICE_DESACTUALIZADO`.
14. **DADO** la app sin ninguna biblioteca disponible **CUANDO** se abre un proyecto con elementos
    fijados **ENTONCES** se dibuja igual desde la copia del proyecto.
15. **DADO** un perno dentro de una válvula dentro de una sala **CUANDO** se selecciona en la vista
    **ENTONCES** el inspector muestra su identidad `<código>/<parte>/<índice>` (D114), su ruta de
    ensamble, su elemento con versión y su fuente.

## 15. Dimensiones de calidad

**Arquitectura.** Módulos nuevos en `redes-core`, en inglés: `library_element` (contrato y validación
de un elemento; sobre `glb`, `breakdown` y `user_piece`), `library_layers` (capas, índice,
resolución y fijado; lee por `Storage` y `Fuentes`), `library_assembly` (árbol resuelto e instancias)
y `library_count` (conteo jerárquico, que usa `cantidades`). Todos debajo de `cantidades`, `scene3d`,
`view` y `api`: `tests/module_layers.rs` sin aristas nuevas hacia arriba. La CLI y la app solo
importan de `api` (reexportado elemento a elemento, D48). El núcleo no lee el entorno: `LibraryRoots`
lo da quien llama. Ningún `Comando` nuevo salvo el de cambiar el elemento o la versión de un nodo,
`asignar_elemento`, que reemplaza a `asignar_modelo` (misma cantidad de `op`), por `aplicar_con`
con sus `Fuentes`, una entrada del journal con la huella (**D136**). Importar el plan con `elemento` no pide
`Comando` nuevo (`importar_plan`). Funciones ≤ 150 líneas, sin `unwrap`, errores con `ErrorCode`.

**Seguridad.** Bibliotecas de terceros = solo datos: lista blanca de extensiones, nada se ejecuta al
importar, validar, resolver ni dibujar; rutas confinadas a la carpeta del elemento (sin absolutas,
`..`, unidades, UNC ni enlaces que salgan; se comprueba la ruta canónica); topes de tamaño, de
profundidad y de instancias contra árboles que agotan memoria; JSON con tope de bytes antes de
parsear; licencia obligatoria y visible en el inspector y en `lista`; generar variantes con guiones
de capas que no son la oficial solo con confianza explícita (`--confiar-capa`, nunca desde la app;
D138). La huella detecta cambios, no
autoría (sin firma en v1).

**Datos y base de datos.** Índice por capa (`indice.json`) con mapas por `(id, versión)` y por
`(familia_redes, subtipo)`; los manifiestos se leen al usarse; el árbol resuelto se memoriza por
`(huella, parámetros)`. El `.redes` sube de versión (`redes.project/10`) por el atributo `elemento`
y el `biblioteca.json` del proyecto pasa a `redes.biblioteca.proyecto/1` (sin conversión, D10). Las
escrituras a una capa (importar, `--indexar`) son atómicas y con el cerrojo de la compartida
(F20-13, F18-02d).

**Rendimiento.** Una malla por `(huella, parámetros, LOD)` y transformaciones por instancia
(`scene3d` ya parte en prototipos); pernos solo < 15 m (D118); conteo desde el árbol, no desde la
GPU. Metas en F25-23 y F25-10: 5 000 elementos en `lista` < 200 ms; resolver 10⁵ instancias
< 300 ms; floculador nivel 3 a 15 m dentro de D108 (60 fps en integrada sin sombras).

**Fiabilidad.** Un proyecto se abre sin bibliotecas (copia fijada); una capa dañada o un índice viejo
avisan y no rompen; una versión publicada alterada no cambia un proyecto; dos `importar` a la misma
capa a la vez no se pisan (cerrojo).

**Pruebas.** Unidad con `MemoryStorage`/`FuentesMemoria`: contrato, cada código de §7, capas,
sombreado, huella alterada, ciclos, profundidad, determinismo. Fixtures hostiles versionadas (ruta
fuera, `.exe`, JSON enorme, árbol profundo). Contrato de la CLI con el binario real
(`redes-cli/tests/biblioteca_jerarquica.rs`). La prueba de D113 (unión contada una vez dentro de una
sala). Banco de 5 000 elementos y de 10⁵ instancias. `validar --capa biblioteca-oficial --estricto`
en el CI. Mutaciones `-Solo` por ticket.

**Ingeniería.** Cada número con unidad y fuente; «dibujo» y «sin dato» nunca suman; discrepancias
marcadas, no corregidas (D117); la base oficial cita norma y edición o fabricante y ficha; no hay
norma nacional incrustada (D116).

**UX.** Inspector: «Elemento: `oficial/valvulas/compuerta-bridada@1.0` · capa oficial · CC-BY-4.0 ·
fuente …», el árbol de ensamble plegable (solo lectura), «elemento no encontrado» en ámbar con la
referencia pedida, y «sombreado por usuario» cuando aplique. Panel **Bibliotecas** con las tres
capas, su ruta, cuántos elementos y un interruptor para la oficial (preferencia de la app, no del
proyecto; D142). Mensajes que nombran archivo, campo y qué hacer. La CLI devuelve el árbol en JSON
para agentes.

## 16. Riesgos

| Riesgo | Mitigación |
|---|---|
| Una menor nueva de un componente cambia lo que se dibuja en proyectos nuevos sin que el autor del equipo lo note | la menor solo admite cambios que no alteran medidas, conexiones ni despiece (D140; el validador compara con la menor anterior); los proyectos fijan el árbol entero (§6.3) |
| Conteo doble de tornillería entre equipo, sala y unión | D113 como regla del validador y prueba de aceptación 8 |
| Tensión con D116 (la oficial trae dimensiones de bridas EN 1092-1) | visible, citada, apagable; el catálogo del proyecto manda (D139) |
| Rutas largas en Windows (`MAX_PATH` 260) con capa/familia/nombre/versión anidadas | nombres ≤ 40 caracteres y la huella corta en la caché; prueba con una ruta de 240 caracteres |
| Una carpeta de empresa en red lenta | índice; la app no lee la capa al abrir (usa la copia del proyecto) |
| SolidCraft cambia de versión (D126) | `origen.version` en el manifiesto; la variante en caché no se regenera sola |
| Licencias de modelos de fabricantes que no permiten redistribuir | licencia obligatoria y visible; la oficial solo admite licencias abiertas: modelos y manifiestos CC-BY-4.0 (D141) |
| El ensamble grande no cabe en una integrada | LOD por componente, pernos < 15 m, topes de instancias; medido en F25-10 y F25-21 |
| Duplicar F24 (pernos, selección de parte, SolidCraft) | F25 enlaza F24-25b, F24-25c y F24-27 y absorbe F24-31, F24-32 y F24-33 (docs/18 §F25) |

## 17. Lo que quedó abierto, ya decidido

Las A38–A46 las decidió el usuario el 10/12 con la recomendación; detalle en
[docs/22](22-decisiones.md).

| # | Decisión |
|---|---|
| D135 (era A38) | `redes.biblioteca/1` para el elemento y `redes.biblioteca.proyecto/1` para el manifiesto del proyecto, sin conversión |
| D136 (era A39) | el `op` `asignar_elemento`, que reemplaza a `asignar_modelo`, cambia el elemento o la versión de un nodo; en la CLI, `redes biblioteca fijar` |
| D137 (era A40) | condición de la v1 de Redes (F16): F25-01…F25-07, F25-12 y F25-21; el resto puede seguir tras la v1 |
| D138 (era A41) | guiones de generación solo de la oficial por omisión; de otra capa con `--confiar-capa` (anotada en el sobre con la huella del guion); nunca desde la app |
| D139 (era A42) | en el conteo de pernería manda: catálogo o norma del usuario → plan → base oficial (citada); sin ninguna, «—» |
| D140 (era A43) | versión `MAYOR.MENOR`; la menor solo admite cambios que no alteran medidas, conexiones, parámetros ni despiece |
| D141 (era A44) | modelos y manifiestos oficiales CC-BY-4.0 (el código sigue MIT); en empresa y usuario, cualquier SPDX o un `LICENCIA.txt` |
| D142 (era A45) | capa de usuario en `%APPDATA%\Redes\biblioteca` o `REDES_BIBLIOTECA_USUARIO`; la oficial se apaga con `--sin-oficial` o la preferencia de la app, nunca en el `.redes` |
| D143 (era A46) | topes de triángulos propios: nivel 0 → 20 000, nivel 1 → 60 000, niveles 2–3 → 300 000; por encima, aviso |
