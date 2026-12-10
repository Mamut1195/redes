# 17 — Importar modelos de Blender (biblioteca de piezas)

> ⚠️ **Cifras corregidas.** Varios números de este documento se escribieron antes de que el
> código cambiara y ya no son ciertos. Las cifras vigentes, con cómo reproducirlas, están en
> [`21-cifras-medidas.md`](21-cifras-medidas.md). Este documento se conserva como historia.


> Qué hace falta para que una válvula, un pozo o una planta de tratamiento modelados en Blender
> sustituyan (o acompañen) a la pieza paramétrica. Qué ya está hecho y qué falta.

## 1. Decisión de formato: glTF 2.0 binario (`.glb`)

| Formato | Veredicto |
|---|---|
| **glTF 2.0 (.glb)** | **Sí.** Lo exporta Blender de serie, guarda jerarquía, materiales y colores por vértice, pesa poco y no tiene SDK propietario. Es el mismo formato que ya escribimos en `exportar gltf`. |
| OBJ + MTL | No. Sin jerarquía ni metadatos; los materiales se pierden con frecuencia. |
| FBX | No. SDK propietario de Autodesk y licencia incómoda para un producto propio. |
| STL | No. Solo triángulos: sin color, sin nombres, sin unidades. |
| USDZ | No por ahora. Excelente, pero pesado de integrar y sin ventaja para piezas. |

## 2. Lo que ya está hecho en el código (esta sesión)

- **Escritor** glTF: `crates/redes-core/src/gltf.rs` (`exportar_glb`), con una primitiva por familia,
  metros, origen restado, Y-arriba y `KHR_materials_unlit`. Verificado importándolo en Blender.
- **Lector y validador**: `crates/redes-core/src/biblioteca.rs` (`leer_glb`, `revisar`). Lee
  `POSITION`, `NORMAL`, `COLOR_0`, índices y la transformación de nodos (matriz o TRS con
  cuaternión), y comprueba escala, base en `z = 0`, centro en planta, presupuesto de triángulos y
  giro Y-arriba.
- **Normales al dibujar** (F20-07e): el visor (pase 3D, tramos de tubo horneados) y
  `normalizar_glb` usan el `NORMAL` de la primitiva cuando lo trae, llevado por la transformación
  del nodo con la inversa traspuesta (con signo, así que una escala negativa no las da la vuelta)
  y renormalizado; lo redondo que la receta sombrea suave (D92 c, d) se ve sin facetas. Solo una
  primitiva sin `NORMAL`, un nodo que aplana el espacio o una normal nula caen a la normal por
  cara. El nivel simple de detalle (`reduced_model`) y el pintor CPU siguen planos por cara.
- **CLI**:
  ```powershell
  .\target\release\redes.exe biblioteca revisar --glb pieza.glb --familia agua.valvula
  ```
  Devuelve un sobre con `primitivas`, `triangulos`, `materiales`, `dimensiones_m`, `base_z`,
  `errores` y `avisos`. Exit ≠ 0 si hay errores (escala imposible, sin mallas).

Prueba de ida y vuelta en la suite: se exporta el catálogo, se vuelve a leer y coinciden
triángulos y caja envolvente (`biblioteca::tests::ida_y_vuelta_del_exportador`).

## 2.1 Datos maestros: el modelo no es solo una cáscara

El modelo **es apariencia**, pero también **es la fuente de las cantidades**: de su geometría salen
los volúmenes y las áreas que después se usan para medición y presupuesto. Para eso hacen falta tres
cosas, y las tres ya funcionan al importar:

### a) Medidas sacadas de la geometría (calculadas, no declaradas)

`redes biblioteca cantidades --glb pieza.glb --densidad 2.4` devuelve:

| Dato | Cómo se obtiene |
|---|---|
| **volumen (m³)** | teorema de la divergencia: suma de tetraedros desde el origen |
| **área (m²)** | suma de las áreas de los triángulos |
| **por material** | el mismo volumen separado por material (hormigón, acero…) |
| **cerrada** | cuenta de aristas que pertenecen a un solo triángulo |
| **peso (t)** | volumen × densidad pedida (2,4 hormigón armado; 7,85 acero) |

Si `cerrada` es `false`, el volumen **no es fiable** como cantidad de material: la malla tiene
agujeros. El comando lo dice con `aristas_abiertas` en vez de dar un número engañoso.

Ejemplo real medido en esta sesión (un `.glb` de 7 032 triángulos):

```
volumen_m3 8494.75 · area_m2 7515.83 · cerrada false · aristas_abiertas 2688
```

### b) Datos declarados en Blender (`extras` de glTF)

Blender escribe las **propiedades personalizadas** de cada objeto en el campo `extras` de glTF si
se exporta con `export_extras=True`. El lector ya las extrae y las guarda en el manifiesto, con
prefijo según de dónde vengan (`nodo.*`, `malla.*`, `asset.*`).

Convención recomendada para que sirvan a todo (visor, medición, DXF):

| Propiedad en Blender | Para qué |
|---|---|
| `redes_familia`, `redes_subtipo` | mapeo automático al catálogo |
| `redes_dn_mm` | diámetro nominal |
| `redes_diametro_interior_m`, `redes_altura_m` | cotas principales de la pieza |
| `redes_material` | material estructural (hormigón, acero, PVC) |
| `redes_volumen_m3` | volumen **declarado** por el proyectista (se compara con el medido) |
| `redes_codigo` | código de la pieza en el proyecto (`PZ-014`) |

### c) Contraste declarado vs medido

Al importar se guardan **las dos cosas**: lo declarado en `extras` y lo medido de la malla. La app
puede avisar si no cuadran, por ejemplo un `redes_volumen_m3` de 1,2 cuando la geometría mide 3,4.
Ese contraste es lo que evita que un modelo "bonito" infle un presupuesto.

### d) La ficha maestra (manifiesto)

El manifiesto guarda, por pieza: familia, subtipo, DN, archivo, escala, triángulos, dimensiones,
**volumen**, **área**, **cerrada**, **extras** y bytes. Es la ficha que sirve al visor y a la
medición a la vez, sin volver a abrir el `.glb`.

> Regla: la geometría manda en las **cantidades** (volumen, área, peso); los parámetros mandan en
> las **cotas de red** (tapa, clave, pendiente) y en el **estado de revisión**. Si los dos
> discrepan, se avisa; no se elige uno en silencio.

## 3. Cómo entra un modelo hoy (importación guiada)

Como los modelos los va a poner **el usuario**, no se le puede exigir una convención de nombres ni
que prepare el archivo: el importador lo normaliza y lo anota.

```powershell
# 1) revisar (opcional, pero recomendable)
.\target\release\redes.exe biblioteca revisar --glb valvula.glb --familia agua.valvula

# 2) importar: normaliza y anota en biblioteca.json
.\target\release\redes.exe biblioteca importar `
    --glb valvula.glb --familia agua.valvula --subtipo compuerta --dn 200 `
    --carpeta .\mi-proyecto

# 3) ver qué hay en la biblioteca
.\target\release\redes.exe biblioteca lista --carpeta .\mi-proyecto
```

Lo que hace `importar`, automáticamente:

| Ajuste | Detalle |
|---|---|
| **Y-arriba → Z-arriba** | aplica la rotación del nodo raíz y convierte al marco de la app |
| **Centra en planta** | resta el centro de la caja envolvente en X e Y |
| **Apoya la base en z = 0** | resta la cota mínima |
| **Escala** | `--escala` (1.0 por defecto); el validador avisa si el tamaño no cuadra con la familia |
| **Color** | usa `COLOR_0` si existe; si no, el color de la familia |
| **Manifiesto** | escribe `biblioteca.json` con id, familia, subtipo, DN, archivo, escala, triángulos, medidas, bytes |
| **Aviso de peso** | si pasa de 60 000 triángulos, avisa de que use `--gpu3d` |

Resultado medido con un `.glb` de ejemplo de 7 032 triángulos: base `z = 0`, centro en planta
`(0, 0)`, manifiesto escrito y relectura sin errores.

## 4. Lo que falta para que se vea en el visor

1. **Referencia del objeto al modelo**: un `modelo: Option<String>` en `Node` (o un valor por
   defecto por familia+subtipo) que apunte a una entrada del manifiesto. Sin esto, la app no sabe
   qué modelo dibujar en cada pozo.
2. **Colocación e instanciación**: cargar el `.glb` una vez, cachear la malla y dibujar N
   instancias en las posiciones de los nodos (cota y giro incluidos).
3. **Camino de dibujo**: el renderer 2D (pintor) **no aguanta** mallas de decenas de miles de
   triángulos; el pase 3D (`--gpu3d`) sí. O se exige `--gpu3d` con modelos, o se genera un
   **proxy decimado** (≈300 triángulos) para el 2D.
   Hoy (F14-06): el manifiesto se comparte en un `Arc` (no se clona en cada reconstrucción) y el
   proxy se calcula una vez por pieza y paso de rejilla (`modelos::Cache::proxy`), no por
   instancia ni por reconstrucción.
4. **Anclas de conexión**: puntos con nombre y diámetro, para que la tubería sepa dónde llega.
5. **Regla de convivencia** (decidida con el cliente): el modelo cambia la apariencia; los datos
   siguen saliendo de los parámetros (ver §6).

## 5. Contrato para quien modela en Blender

Checklist que debe cumplir un `.glb` para entrar sin retoques:

| Regla | Por qué |
|---|---|
| **Unidades en metros** y transformaciones aplicadas (`Ctrl+A`) | el visor no adivina la escala |
| **Origen en el centro de la base** (`z = 0` apoya) | la pieza se coloca por su base, como la paramétrica |
| **+Z arriba en Blender** (exportación por defecto a +Y) | coincide con nuestro modelo; el lector ya detecta el giro |
| **Una pieza por objeto** (o una colección por pieza) | una malla = una primitiva en el manifiesto |
| **Nombre con convención**: `familia__subtipo__DN200` | mapeo automático al catálogo |
| **Materiales con nombre** (`hormigon`, `hierro`, `pvc`, `laton`…) | se reutiliza la paleta de la app |
| **≤ 60 000 triángulos** por pieza (≤ 300 000 una planta) | presupuesto del visor |
| **Sin cámaras, luces ni planos de referencia** | solo peso |
| **Triangulado** y sin modificadores sin aplicar | el lector no evalúa modificadores |
| **Anclas como *empties*** con nombre y `DN` en propiedad personalizada (`entrada__<tramo>`, `salida__<tramo>`: una por tubo) | conectividad de la red |
| *Empty* **`solera`** en la solera de la pieza (si la tiene) | el visor apoya ese punto en la cota de solera del objeto; sin él, la base va a la cota de tapa (§12.4) |
| **Colores en el material** (`baseColorFactor`) si no hay `COLOR_0` | el visor los toma tal cual |
| **Licencia anotada** en el manifiesto | trazabilidad legal |

Receta mínima en Blender (Scripting) para dejar un objeto listo:

```python
import bpy
obj = bpy.context.active_object
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
obj.name = "agua.valvula__compuerta__DN200"
bpy.ops.export_scene.gltf(
    filepath="valvula_compuerta_dn200.glb",
    export_format="GLB",
    use_selection=True,
    export_apply=True,
    export_yup=True,
    export_materials="EXPORT",
)
```

## 6. Manifiesto

El `biblioteca.json` del proyecto usa el esquema `redes.biblioteca.proyecto/1` (D135, F25-01): el
nombre `redes.biblioteca/1` es ahora el manifiesto de un elemento de la biblioteca jerárquica
([docs/28](28-biblioteca-jerarquica.md) §5). Un `biblioteca.json` con otro esquema da `E_BIB_SCHEMA`, sin conversión.

```json
{
  "schema": "redes.biblioteca.proyecto/1",
  "piezas": [
    {
      "id": "valvula_compuerta_dn200",
      "familia": "agua.valvula",
      "subtipo": "compuerta",
      "dn_mm": 200,
      "archivo": "piezas/valvula_compuerta_dn200.glb",
      "escala": 1.0,
      "lod": { "alto": "valvula_compuerta_dn200.glb", "bajo": "valvula_compuerta_dn200_lod1.glb" },
      "anclas": [
        { "nombre": "entrada", "pos": [0, -0.19, 0.1], "dn_mm": 200, "eje": [0, 1, 0] },
        { "nombre": "salida", "pos": [0, 0.19, 0.1], "dn_mm": 200, "eje": [0, 1, 0] }
      ],
      "licencia": "CC-BY-4.0",
      "autor": "…",
      "sha256": "…"
    }
  ]
}
```

## 7. Regla de convivencia (decidida)

Una pieza tiene **dos fuentes posibles**: parámetros (la paramétrica) y modelo (la de Blender).

- **El modelo cambia la apariencia, nunca los datos.** La cota de tapa, la clave, el DN y el estado
  siguen saliendo del modelo de datos; el `.glb` solo sustituye cómo se dibuja.
- Si hay modelo para esa combinación (`familia`, `subtipo`, `DN`), se usa; si no, se usa la
  paramétrica. La app avisa en el inspector qué fuente está usando.
- Un modelo **nunca** modifica el volumen de excavación ni la exportación DXF: eso sale de los
  parámetros.

## 8. Plan y esfuerzo

| Paso | Qué | Esfuerzo |
|---|---|---|
| Hecho | lector `.glb` + validador + `biblioteca revisar` | 1 día |
| Hecho | normalización (marco, centro, base, escala) + manifiesto + `biblioteca importar/lista` | 1 día |
| 1 | Campo `modelo` en el nodo y en el proyecto | 1–2 días |
| 2 | Colocación e instanciación en el pase 3D + caché por `(modelo, lod)` | 2–3 días |
| 3 | Proxy decimado para el renderer 2D (o exigir `--gpu3d`) | 2 días |
| 4 | Anclas y conexión automática de tuberías | 2 días |
| 5 | Inspector: origen del dibujo (modelo/paramétrica) y encuadre al modelo | 1 día |

Total realista: **8–12 días** para la integración completa, con el lector ya hecho.

## 9. Riesgos

1. **Dos fuentes de la verdad** si un modelo trae sus propias medidas: mitigado por §6 (el modelo
   no aporta datos, solo forma).
2. **Peso**: una planta de tratamiento con 300 000 triángulos por instancia repetida se dispara;
   hay que instanciar (no copiar) y usar LOD.
3. **Escala silenciosa**: un `.glb` en milímetros entra 1000× más grande; el validador lo detecta
   y debe ser bloqueante, no un aviso.
4. **Licencias**: sin campo de licencia en el manifiesto no se puede distribuir el producto.
5. **El pintor no perdona**: si se permite un modelo pesado sin `--gpu3d`, el visor se arrastra;
   hay que decidirlo explícitamente y avisar.

## 10. F17-01: MCP de Blender frente a bpy sin ventana

Evaluación del 28/11/2026 (decisión **D15** en docs/22). Pregunta: cómo deben modelar los agentes
las familias paramétricas de D14 (pozo, tubería, accesorios, captación, planta) con Blender 5.1.
Criterios de docs/18: fiabilidad con Geometry Nodes, uso sin intervención por subagentes y salida
reproducible en el CI.

### 10.1 Las dos vías

| | MCP de Blender | `bpy` sin ventana |
|---|---|---|
| Cómo funciona | Un complemento dentro de Blender abre un socket TCP (por defecto `localhost:9876`) y un servidor MCP aparte, lanzado por el cliente por stdio, le reenvía órdenes | `blender -b --factory-startup --python-exit-code 1 --python script.py -- params.json`: un proceso por pieza, sin ventana, que termina al exportar |
| Qué hace falta | Blender abierto con el complemento instalado y activo, el servidor MCP (Python 3.10+ y `uv` en el comunitario) y registrarlo en el cliente del agente | Solo `blender.exe` y el script del repo |
| Sin ventana | Comunitario (`ahujasid/blender-mcp`, ahora `mcp-for-blender`): no; su guía supone la interfaz. Oficial (Blender Lab, `projects.blender.org/lab/blender_mcp`): tiene herramientas `*_for_cli` que lanzan un Blender en segundo plano, pero entonces es `bpy` sin ventana con un intermediario | Sí, es su modo normal |
| Seguridad | Los dos exponen `execute_blender_code` (Python arbitrario) por un socket **sin autenticación**; el comunitario además envía telemetría anónima por defecto (`DISABLE_TELEMETRY`) y trae un «modo seguro» opcional | Ejecuta solo el script versionado; sin puertos abiertos |
| Estado de la sesión | El agente modifica una escena viva: lo que hizo antes (él o el usuario) queda dentro y cambia el resultado | `--factory-startup` y `read_factory_settings(use_empty=True)`: cada horneado empieza de cero |
| Reproducible | No por sí mismo: el código que manda el agente no queda en el repo | Sí: la receta es el script más el JSON de parámetros, los dos versionables |
| Madurez | Oficial: v1.0.x (abril–septiembre de 2026), experimental de Blender Lab, pensado para consultar la API, depurar y hacer capturas. Comunitario: muy usado, sin versión estable declarada; avisa de tiempos de espera y de fallos en la primera conexión | Es la línea de órdenes de Blender de siempre |

No se instaló ningún MCP: no aporta nada que el horneado sin ventana no haga y exigiría tocar la
configuración del cliente. La comparación sale de la documentación de los dos proyectos.

### 10.2 Prototipo medido

`tools/blender/build_manhole.py` hornea un pozo de inspección con todo como parámetro (diámetro
interior, profundidad, espesor de muro y losa, altura del cono, diámetro de la boca, espesor de la
tapa, material del cuerpo y de la tapa, segmentos). El cuerpo y el cono son un sólido de revolución
con vértices y caras explícitos; la tapa es un modificador de **Geometry Nodes** (Mesh Cylinder,
Transform, Triangulate, Set Material) cuyas entradas se fijan desde el JSON, y el exportador glTF lo
aplica (`export_apply`). Cada objeto lleva sus `redes_*` en `extras`.

```powershell
blender -b --factory-startup --python-exit-code 1 `
    --python tools\blender\build_manhole.py -- out\f17-01\params.json
# params.json: {"inner_diameter_m":1.5,"depth_m":4.0,"wall_thickness_m":0.2, ..., "output":"...\\pozo.glb"}
```

Medido en Windows 11 con Blender 5.1.0, tres horneados por juego de parámetros:

| Juego | DI / prof. / espesor (m) | Segmentos | Triángulos | Bytes | Volumen medido (m³) | Cerrada | 3 horneados idénticos | Tiempo por horneado |
|---|---|---:|---:|---:|---:|---|---|---:|
| a | 1,2 / 2,5 / 0,15 | 48 | 764 | 37 164 | 1,7022 | sí | **sí** | 2,04–2,16 s |
| b | 1,5 / 4,0 / 0,20 | 64 | 1 020 | 49 272 | 4,4937 | sí | **sí** | 2,02–2,03 s |
| c | 0,9 / 1,6 / 0,10 | 32 | 508 | 25 464 | 0,5689 | sí | **sí** | 2,02–2,06 s |

- **Tiempo**: ~2,0 s por pieza, de los que ~1,55 s son el arranque de Blender
  (`--python-expr "pass"`) y el resto construir y exportar (el exportador tarda 0,05 s). Hornear
  muchas piezas en un mismo proceso amortiza el arranque; eso es de F17-02.
- **Determinismo**: los `.glb` de los mismos parámetros salen idénticos byte a byte. La primera
  versión, con `bmesh.ops.spin` + `remove_doubles` + `triangulate`, **no** lo era: mismos
  vértices y mismos triángulos, pero en otro orden en cada ejecución (cambiaba el búfer de índices
  del cuerpo). Se sustituyó por listas explícitas de vértices y caras (`from_pydata`). La parte de
  Geometry Nodes salió idéntica desde el principio. Regla para F17: en la receta, nada de
  operadores `bmesh` que fusionan o reordenan; vértices y caras explícitos o Geometry Nodes.
- **Errores**: sin `--python-exit-code 1`, una excepción de Python deja a Blender salir con código
  **0** y sin `.glb` (pasó con un tipo de árbol de nodos mal escrito). Con la opción sale con 1.
  Los parámetros inválidos (`sys.exit` con mensaje) salen con 1 en los dos casos.
- **Comprobación del volumen** (juego b): a mano, losa 0,567 + fuste 3,204 + cono 0,654 =
  4,425 m³ con círculos perfectos; con 64 segmentos el polígono da ≈ 4,418, y la CLI mide 4,4178
  de hormigón más 0,0759 de tapa (π·0,55²·0,08 = 0,0760).

### 10.3 Entra en la biblioteca sin cambios

- `redes biblioteca revisar --glb pozo_b_1.glb --familia saneamiento.pozo`: 2 primitivas,
  1 020 triángulos, materiales `hormigon_armado` y `fundicion`, base en `z = 0`, dimensiones
  1,9 × 1,9 × 4,08 m, 0 errores y 0 avisos.
- `redes biblioteca cantidades`: `cerrada: true`, 0 aristas abiertas, volumen por material y los
  `extras` `nodo.redes_*`.
- `redes biblioteca importar` + `lista`: se importa y se anota en el manifiesto sin errores.

Huecos vistos (no se arreglan aquí; pasan a F17-02/F17-03; cerrados en F17-03, §12.5):

- `cantidades` guarda los `extras` de **un** nodo (el cuerpo); los de la tapa se pierden.
- `importar` deja `extras` vacío en el manifiesto (el `.glb` normalizado no los conserva).
- `dn_mm` queda nulo: el pozo no tiene DN; su cota principal es el diámetro interior.

### 10.4 Recomendación

**`bpy` sin ventana con scripts versionados en `tools/blender/`** como única vía para hornear
piezas, en local y en el CI. Es la única que cumple los tres criterios: Geometry Nodes funciona
igual sin ventana, un subagente lo lanza con una orden y lee el código de salida, y la misma
receta con los mismos parámetros da los mismos bytes.

El MCP oficial de Blender Lab puede servir, **opcional y fuera del flujo**, al usuario o a un
agente para consultar la API de Python o mirar una escena mientras escribe una receta; nunca para
producir piezas, porque lo que hace no queda en el repo ni se puede repetir. El comunitario se
descarta (sin modo sin ventana, telemetría por defecto, socket sin autenticación).

Las preguntas que quedaban (hornear bajo demanda o reconstruir en el núcleo, cuántas piezas por
proceso, Blender en el CI) las resuelve F17-02 (§11, D16).

## 11. F17-02: cómo llegan los parámetros a la geometría

Evaluación del 28/11/2026 (decisión **D16** en docs/22). Pregunta: cómo pasan los datos de un
objeto del proyecto (diámetro, cotas, espesor, material…) a la pieza de Blender que lo dibuja, sin
que la app dependa de Blender para abrir y sin inventar ningún número.

### 11.1 Las tres vías

| | A. Hornear bajo demanda con caché | B. Reconstruir la receta en el núcleo | C. Plantilla con regiones estirables |
|---|---|---|---|
| Cómo | La CLI resuelve los parámetros de cada objeto, calcula una clave y solo llama a Blender (un proceso para todas) con las piezas que no están en la caché | La receta se escribe en un formato propio que leen Blender **y** Rust; el núcleo genera la malla | Blender hornea una plantilla por familia con regiones con nombre (el fuste del pozo, el cuerpo del tubo) y el núcleo las estira según el parámetro |
| Blender en ejecución | No: la app solo lee `.glb`; Blender solo hace falta para hornear lo que falta | No | No |
| Fidelidad | Total: es lo que dibuja Blender | Solo lo que el formato propio sepa expresar | Exacta solo en tramos prismáticos (estirar en Z un fuste recto); falla con diámetros (estirar un anillo engorda la pared), conos, número de segmentos, ángulos de accesorios |
| Mantenimiento | Una receta por familia | **Dos implementaciones** por familia (Blender y Rust) que pueden divergir, más un intérprete de un subconjunto de Geometry Nodes (cientos de tipos de nodo; booleanas y biselados exigen una biblioteca de geometría) | Una receta más, por familia, la lista de regiones y qué parámetro estira cada una (lógica repartida) |
| Encaje con D14 | Directo | Contradice D14: es volver a `parts.rs` con otro nombre | Compatible, como optimización |
| Coste | Prototipo hecho (este ticket) | Semanas, y otra vez por cada familia nueva | ~2 días por familia prismática |

**B se descarta**: duplicar cada receta en Rust es exactamente lo que D14 quiere dejar atrás, y
para comprobar que las dos coinciden haría falta Blender en el CI de todos modos. **C** queda como
optimización posible para parámetros longitudinales (profundidad del pozo, largo del tubo) si el
número de piezas distintas pesa en redes reales (§11.5); hoy no hace falta.

### 11.2 Prototipo: `redes biblioteca hornear`

- **Contrato de la receta** `tools/blender/build_manhole.receta.json` (`redes.receta/1`), junto a su
  guion `build_manhole.py` (mismo nombre) y al conductor común `tools/blender/redes_bake.py`. Dice de
  dónde sale cada parámetro:
  - `"desde": "atributo"`: un atributo del objeto (`diametro_interior`, `espesor_pared`, `material`);
  - `"desde": "tapa_menos_solera"`: cota de tapa menos cota de solera, las dos del origen;
  - `"desde": "tapa_menos_solera_si"` con `clave` (F20-04): lo mismo, pero solo para un objeto que
    declara el atributo `clave` (la caja de una válvula, `caja_valvula`); sin él o sin cota de tapa
    es `null` y `origenes` dice «sin dato del diseño»; con ella, «tapa − solera (dato del diseño)»
    (consejo del 01/12). Así una válvula enterrada sin caja sigue siendo la misma pieza a cualquier
    profundidad;
  - `"desde": "forma"`: un detalle de dibujo fijado por la receta (altura del cono, diámetro de la
    boca, espesor y material de la tapa, segmentos). Es parte de la receta versionada, entra en la
    clave y en el manifiesto (`horneado.*`), y **nunca** se convierte en `Dato` ni alimenta cantidades.
  - `"desde": "catalogo"` (F20-00c, D22): un campo de la fila del catálogo del fabricante que le toca
    al objeto (`campo`: `diametro_exterior_mm`, `diametro_interior_mm`, `espesor_mm`, `longitud_m`,
    `junta`, `angulo_grados`, `insercion_mm`; `unidad` de la receta, mm → m se convierte; `valores`
    opcional: lo que la receta sabe dibujar). Lleva dos respaldos obligatorios, que son fuentes como
    las demás: `sin_catalogo` (sin fila) y `si_no_publica` (la fila lo declara `no_publicado`,
    `no_aplica`, varias juntas o una que no está en `valores`). `"desde": "sin_dato"` es `null`: la
    receta dibuja sin ese valor. `"desde": "especificacion"` junta la fuente de la pieza (`fuente`:
    «catálogo fabricante · línea; documento (edición); referencia» o «sin especificación de
    fabricante») y la de cada valor de catálogo; entra en la clave, en el `.blend` y en el manifiesto
    (`horneado.especificacion`, `horneado.especificacion.<parámetro>`), y el inspector la muestra.
    Con `--parametros` a mano no hay fila: los valores de catálogo cuyo `sin_catalogo` es dato se
    dan a mano y la pieza sale «sin especificación de fabricante».
  - `"desde": "atributo_opcional"` (F20-02, D20): una medida adaptable al sitio (sistema
    constructivo, tipo de cono, tapa, material de los escalones). Si el objeto trae el atributo
    `clave`, se usa; si no, su respaldo `si_falta`, que solo puede ser `forma` o `sin_dato`. La
    receta que tiene alguno lleva un parámetro `"desde": "origenes"` que dice, por parámetro, si
    salió del «diseño», de la «forma de la receta» o quedó «sin dato del diseño»; entra en la clave,
    en el manifiesto (`horneado.origenes`) y el inspector lo muestra en «Pieza horneada» (lo que no
    es del diseño, en ámbar). A mano (`--parametros`) se pueden omitir. Una `forma` puede llevar
    `"sin_fuente": true` (consejo del 30/11 sobre F20-02, ratificado por el usuario el 09/12): ninguna fuente
    respalda el valor, entra en `origenes` como «forma de la receta, sin fuente» y el inspector la
    muestra en ámbar; una receta con alguna también necesita su parámetro `origenes`. Una `forma`
    en tabla (la longitud de tubo por material) dice con `"tabla_por": "<atributo>"` cómo la busca
    la receta (la clave del objeto o `otro`) y con `"sin_fuente_en": [claves]` qué claves no tienen
    fuente: solo los objetos que caen en ellas van a `origenes` en ámbar (consejo del 30/11 sobre
    F20-03). Una `forma` con fuente puede citarla con `"fuente": "<documento, artículo o página>"`
    (consejo del 01/12 sobre F20-04): entra en `origenes` como «forma de la receta, según
    <documento>» y el inspector la cita sin ámbar; `sin_fuente` y `fuente` a la vez son un error del
    contrato. Desde el consejo del 01/12 sobre F20-05 **toda** `forma` dice de dónde sale, o la
    receta no carga (`E_RECETA_INVALIDA`): `fuente`, `sin_fuente` o `"dibujo": true` (resolución de la
    malla, lámina de agua: no es obra y no entra en `origenes`); una tabla por atributo lo dice clave a
    clave con `sin_fuente_en` y `"fuente_en": {clave: documento}` (la longitud de tubo de PVC, hierro
    dúctil, acero, PRFV y hormigón), y el objeto que cae en una clave citada va a `origenes` como
    «forma de la receta, según <documento>». El respaldo `si_falta` de un atributo opcional sigue la
    misma regla. Un componente opcional que el diseño declara y la receta no dibuja por norma (la caja
    de una retención, que va en cámara) se marca con `undeclared_by_design` y el despiece lo lista
    `—` con el `motivo` del contrato. Un material `sin_dato` de una receta de planta (F20-06) lo
    dibuja `plant_units.py` en gris con el nombre `sin_dato` y sin `redes_material`, así que el
    despiece lo deja `—`. Un componente que el diseño declara y cuya forma ninguna fuente da se cuenta sin
    dibujarse: la receta llama a `counted_without_shape(componente, piezas, material)` del guion
    común y el despiece lo lista en unidades (la junta tubo–pozo).
  Una prueba comprueba que las unidades de la receta coinciden con las del registro de familias.
- **Núcleo** (`redes_core::bake`): resuelve los parámetros de un objeto, calcula la clave y arma la
  entrada del manifiesto. No ejecuta Blender.
- **Clave** = BLAKE3 (32 hex) de `redes_bake.py` + guion de la receta + JSON canónico de los
  parámetros (claves ordenadas). Los finales de línea se normalizan (CRLF y LF dan la misma clave).
  La versión de Blender **no** entra: la caché tiene que poder leerse sin Blender; las recetas se
  fijan a Blender 5.1. La profundidad derivada se redondea al micrómetro, porque `2491,63 − 2490,0`
  en `f64` es `1,6300000000001091` y daba otra clave y otros bytes que un `1,63` escrito a mano.
- **Caché** en la carpeta de la biblioteca del proyecto: `biblioteca/horneado/<clave>.glb`, junto a
  `biblioteca.json`. Viaja con el proyecto: otro equipo sin Blender ve las mismas piezas. Cada pieza
  se escribe aparte (`<clave>.tmp.<pid>.glb`, con el id del proceso para que dos horneados a la vez en la misma carpeta compartida no se pisen) y se renombra al terminar Blender: la caché nunca tiene
  archivos a medias; si Blender falla, se borran todas las del lote.
- **Lote**: todas las piezas que faltan van a **un** proceso de Blender (`{"jobs": [...]}`); el
  conductor valida todos los juegos antes de hornear el primero y vacía la escena entre pieza y pieza
  (`read_factory_settings(use_empty=True)`).
- **`.blend` de revisión**: junto a cada `<clave>.glb` se guarda `<clave>.blend` (sin comprimir,
  `save_as_mainfile` **después** de exportar el glTF, para que no cambie sus bytes), salvo con
  `--sin-blend`. Al abrirlo en Blender se ve cómo se construyó la pieza: la escena lleva
  `redes_receta`, `redes_parametros` (el JSON) y un `redes_<parámetro>` por cada uno; cada objeto,
  sus `redes_*`; la tapa conserva su modificador de Geometry Nodes con las entradas a la vista
  (radio, espesor, elevación, segmentos) para tocarlas, y el texto `redes_receta.txt` explica cómo
  rehornear el cuerpo, que es geometría explícita. El `.blend` **no entra en el determinismo** (Blender
  guarda marcas de tiempo): no forma parte de la clave ni de las comparaciones byte a byte; si falta,
  la pieza se rehornea (el `.glb` sale idéntico). Pesa ~585 kB por pieza frente a ~37 kB del `.glb`.
  Muestra: los tres juegos de F17-01 (con la forma de la receta) en `out/f17-02/revision/`
  (`pozo_a_DI1200_H2500`, `pozo_b_DI1500_H4000`, `pozo_c_DI900_H1600`, `.glb` y `.blend`), hechos con
  `redes biblioteca hornear --receta tools/blender/build_manhole.receta.json --parametros out/f17-02/revision/juegos.json --carpeta out/f17-02/revision`.
- **Con proyecto** (`redes -p x.redes biblioteca hornear --receta tools/blender/build_manhole.receta.json`):
  hornea los objetos de la familia y subtipo de la receta, anota una pieza por clave en el manifiesto
  (con todos los parámetros en `extras` `horneado.*`), apunta `modelo` de cada objeto a su pieza,
  quita del manifiesto las piezas de esa receta que ya no usa nadie y guarda el proyecto. Sin
  proyecto, `--parametros juegos.json` hornea juegos dados a mano (solo los parámetros de dato).

### 11.3 Cuando falta un parámetro (D16)

- Un parámetro de dato que el objeto no trae (atributo ausente o vacío, o la cota en `sin_dato`)
  **no se rellena**: el objeto no se hornea, el sobre lo lista en `sin_hornear` con `faltan` y avisa
  `W_PARAMETRO_FALTANTE`; si el objeto tenía una pieza horneada de esa receta, se le quita (sería una
  forma que los datos ya no respaldan). El visor sigue con la pieza de respaldo de `parts.rs` y el
  inspector muestra `—` en el dato.
- Con `--parametros`, un juego incompleto o con un parámetro de forma falla entero:
  `E_PARAMETRO_FALTANTE`.
- El conductor de Blender no tiene valores por defecto (el prototipo de F17-01 sí los tenía y se
  quitaron): un juego incompleto sale con `missing params: [...]` y código 1.
- En el proyecto de demostración (`redes proyecto demo`) **ningún** pozo se hornea: ninguno declara
  `espesor_pared`. Es el comportamiento esperado, y la pregunta para el usuario (§11.6).

### 11.4 Sin Blender instalado

- **La app abre siempre**: nunca ejecuta Blender; dibuja las piezas de la caché y, para el resto, la
  geometría de `parts.rs`. Si falta el archivo de la caché, `modelos::Cache` lo da por fallido y se
  ve la paramétrica.
- **La CLI**: si todo está en la caché, `hornear` funciona sin Blender (`blender: null`). Si falta
  alguna pieza, falla con `E_BLENDER_NO_ENCONTRADO` y **no toca** ni el proyecto ni el manifiesto.
  Blender se busca en `--blender`, `$REDES_BLENDER`, la instalación estándar más reciente
  (`%ProgramFiles%\Blender Foundation\Blender *\blender.exe`) y el `PATH`.

### 11.5 Medido

Windows 11, Blender 5.1.0, CLI en release, 28/11/2026. Pozos distintos (diámetro y profundidad
distintos en cada uno), 764 triángulos y ~37 kB por pieza.

| Caso | Tiempo |
|---|---:|
| Arranque de Blender (`--python-expr "pass"`) | 1,50 s |
| 1 pieza, un proceso | 2,04–2,24 s |
| 10 piezas en 10 procesos (como F17-01) | 20,8 s (2,08 s/pieza) |
| 10 piezas en **un** proceso | **2,51 s** |
| 100 piezas en **un** proceso | **7,18–7,22 s** (0,072 s/pieza; ~0,053 s por pieza añadida) |
| `hornear` con proyecto, 1 / 10 / 100 pozos sin caché (`--sin-blend`) | 2,28 / 2,55 / 7,35 s |
| ídem, 10 / 100 pozos **con** `.blend` de revisión (por defecto) | 2,60 / 9,03 s |
| `hornear` con proyecto, 1 / 10 / 100 pozos **todos en caché** (sin Blender) | **26 / 31 / 86 ms** |

- Hornear 100 piezas en lote es ~29 veces más rápido que en 100 procesos (7,2 s frente a ~208 s).
- **Determinismo**: el `.glb` de un juego horneado en un lote de 1, 10 o 100 es idéntico byte a byte
  al de un horneado suelto, y el que escribe la CLI es idéntico al horneado a mano con el mismo JSON.
- Proyección a una red grande (sin medir): 10 000 pozos todos distintos ≈ 9 min la primera vez y
  ~370 MB de caché; después, milisegundos. Si eso pesa, la vía C (estirar el fuste en Z, como ya hace
  `scene3d` con los prototipos de F14-05) reduce las piezas a una por diámetro, espesor y material.

### 11.6 Recomendación y lo que queda

**Vía A**: hornear bajo demanda desde la CLI, en lote, con caché por clave en la carpeta del
proyecto. La app nunca depende de Blender; un dato que falta no se inventa: deja la pieza de respaldo.

**CI**: no instala Blender. Corre las pruebas de contrato con una caché sembrada (sin Blender) y la
de Blender se salta con aviso; comprueba las recetas contra el registro y las claves. Cuando F17-03
versione el `.glb` de la pieza piloto, el CI comprobará que su nombre es la clave que da la receta
actual y que la malla es válida (cerrada, triángulos), sin rehornear. Un trabajo manual opcional con
Blender podría rehornear y comparar bytes más adelante.

Para el usuario:

1. Qué parámetros del pozo son **dato** (vienen del origen; si faltan, no se hornea) y cuáles son
   **forma** de la receta. Hoy: dato = diámetro interior, profundidad (tapa − solera), espesor de
   pared y material; forma = cono, boca, tapa y segmentos. Con esa partición el demo no hornea ningún
   pozo (no declara espesor).
2. Si una red grande justifica la vía C para la profundidad (§11.5).

Para F17-03 (no hacen falta para este prototipo; los parámetros del horneado ya quedan en `horneado.*`).
Los cuatro primeros quedaron resueltos en F17-03 (§12); la limpieza de la caché sigue abierta:

- `biblioteca cantidades` guarda los `extras` de un solo nodo: el `nodo.redes_material` de la tapa
  pisa al del cuerpo (claves sin nombre de nodo).
- `biblioteca importar` deja `extras` vacío en el manifiesto (el `.glb` normalizado no los conserva).
- El visor coloca el modelo con su base en la **cota de tapa** (`modelos::instancias`) y además dibuja
  la paramétrica: un pozo horneado (base = fondo de la losa) tiene que apoyarse en la solera menos el
  espesor de la losa y sustituir a la paramétrica.
- Las piezas que ya no usa nadie salen del manifiesto, pero sus `.glb` y `.blend` siguen en la caché
  (falta una limpieza). Con `.blend` la caché pesa ~16 veces más: decidir si el `.blend` va siempre o
  solo bajo petición en redes grandes.

## 12. F17-03: pozo de inspección piloto, colocado en la red

Hecho el 28/11/2026 con Blender 5.1.0. La receta `tools/blender/build_manhole.py` dibuja el pozo
completo y la pieza sustituye a la de `parts.rs` en el visor, con y sin `--gpu3d`.

### 12.1 Qué es dato y qué es forma (D17)

| Parámetro de la receta | Desde | Valor |
|---|---|---|
| `inner_diameter_m` | atributo `diametro_interior` | dato |
| `depth_m` | `tapa_menos_solera` | dato |
| `wall_thickness_m` | atributo `espesor_pared` (o un `Dato` `espesor_pared` en m, con su fuente) | dato |
| `body_material` | atributo `material` | dato |
| `connections` | `conexiones`: los tramos que llegan al pozo | dato (ver §12.3) |
| `construction_system`, `cone_type`, `cover_diameter_mm`, `cover_class`, `step_material` | `atributo_opcional` (`sistema_constructivo`, `tipo_cono`, `diametro_tapa`, `tipo_tapa`, `material_escalones`) | del diseño; sin él, sin dato del sistema (cuerpo de una pieza), cono excéntrico (sin fuente), paso libre de 600 mm, sin clase y escalones sin material (`—`, consejo del 30/11) |
| `precast_base_height_m`, `channel_depth_ratio`, `bench_slope` | `atributo_opcional` (`altura_base`, `relacion_canal`, `pendiente_banqueta`) | del diseño; sin él, la base toma lo que dejan los anillos enteros (sin fuente), cañuela hasta 3/4 del DN de la salida y banqueta al 5 % (ESSMAR) |
| `connection_seal` | `atributo_opcional` (`junta_conexion`) | junta tubo–pozo: solo si el diseño la declara, una por tubo con DN, contada en el despiece y no dibujada (`counted_without_shape` de `redes_bake.py`; consejo del 30/11 sobre F20-03) |
| `origins` | `origenes` | de dónde salió cada atributo opcional y qué formas no tienen fuente |
| `base_thickness_m`, `base_projection_m` | forma | losa de 0,20 m, Ø = DI + 0,60 m |
| `cone_min_depth_m`, `cast_cone_height_m`, `precast_cone_height_m` | forma | cono solo si el pozo mide más de 1,45 m; 0,80 m vaciado en sitio, 1,20 m prefabricado |
| `precast_ring_height_m`, `adjusting_ring_height_m` | forma | anillos de 1,00 m y módulo de ajuste de 0,10 m (prefabricado) |
| `top_slab_thickness_m`, `top_slab_projection_m` | forma | losa superior de 0,20 m; con cono vuela 0,15 m (sin fuente) sobre la cara exterior del fuste, centrada en él: nunca menor que el cuerpo |
| `frame_height_m`, `frame_width_m`, `frame_seat_m` | forma, sin fuente | marco de 0,10 × 0,08 m con asiento de 0,03 m, empotrado en la losa superior |
| `cover_thickness_m`, `cover_clearance_m`, `cover_material` | forma (las dos primeras sin fuente) | tapa de fundición de 0,05 m, holgura 5 mm |
| `step_first_height_m`, `step_spacing_m`, `step_top_clearance_m` | forma (la última sin fuente) | primer escalón a 0,25 m sobre la solera, cada 0,25 m, hasta 0,25 m bajo el cono |
| `step_width_m`, `step_projection_m`, `step_embed_m`, `step_bar_m` | forma, sin fuente | escalón en U de 0,30 m, a 0,15 m de la pared, empotrado 0,05 m, barra de 25 mm |
| `segments` | forma | 48 |

Las recetas de accesorios, válvulas e hidrante tienen su tabla de parámetros, con clase y fuente, en
las fichas de F20-04: [`comun.accesorio`](familias/fichas/comun.accesorio.md),
[`agua.valvula`](familias/fichas/agua.valvula.md), [`agua.hidrante`](familias/fichas/agua.hidrante.md)
y [`agua.arqueta`](familias/fichas/agua.arqueta.md) §7.

Desde F20-02 las medidas salen de la ficha aprobada
[`saneamiento.pozo.inspeccion.md`](familias/fichas/saneamiento.pozo.inspeccion.md) §7, con su
fuente; lo de abajo (§12.2) describe la pieza de F17-03 y se mantiene por historia, salvo lo que
cambió: losa superior siempre, cono solo en pozos de más de 1,45 m, cuerpo por sistema
constructivo y banqueta con una cañuela semicircular por tubo.

Todos los espesores son entradas. La forma va en el contrato versionado y entra en la clave; nunca es
`Dato` ni alimenta cantidades del proyecto.

**Fuente en el despiece (D31, D40, RD-M7).** Cada componente del `despiece` del pozo nombra en
`forma` las formas que fijan su medida (la tapa: `cover_diameter_mm`, `cover_thickness_m`,
`cover_material`). Al guardar la pieza en el manifiesto su fila dice «receta según <documento>» por
las que tienen `fuente` y «fuente: receta» si alguna no la tiene: la tapa del piloto, «diseño + receta
según CONAGUA, MAPAS…; ESSMAR…; MAPAS… + fuente: receta»; la banqueta, «diseño + fuente: receta». Las
medidas no cambian; la norma de cada usuario se conectará con `redes.norma/1` (docs/24, RD-M7b).

**Todas las recetas (RD-M7c).** Las demás recetas nombran también sus formas, componente por
componente, sin cambiar medidas ni claves (la clave de horneado no lee el `despiece`): el escalón del
tanque nombra `rung_spacing_m` y `rung_bar_m` (OPS/CEPIS) y su fila dice «diseño + receta según
OPS/CEPIS/04.108… + fuente: receta»; la tapa de la cámara rompe presión, `opening_size_mm`,
`cover_thickness_m` y `cover_clearance_m`. Un componente cuya medida es todo dato del diseño deja
de citar la receta: la losa de fondo y los muros de las cámaras rompe presión y de carga y los muros
del desarenador dicen «diseño». Una receta con parámetro `origenes` que mide un componente con
`receta` entre sus fuentes y no nombra su `forma` no se carga (`E_RECETA_INVALIDA`: «fuente receta
sin forma»); 46 componentes de 17 recetas nombran sus formas. Las recetas sin `origenes` (descarga,
laguna, caseta) no miden nada con `receta`.

**Losas y componentes de planta (RD-M7e).** Las losas de fondo de las unidades de planta (tanque de
contacto, desarenador, floculador, filtro, mezcla, reja, sedimentador, UASB y lecho de secado) son
una caja de `floor_thickness_m` de espesor, forma de la receta: su fila dice «diseño + receta» y
nombra la forma (la del sedimentador, también `hopper_length_m`, porque se recorta alrededor de la
tolva). Igual los componentes cuyo volumen o número fija una forma: la tolva del sedimentador y
sus canaletas (`launder_count`), los separadores del UASB (`hoods_per_chamber`), el falso fondo y
las canaletas del filtro (`false_floor_thickness_m`, `troughs_per_cell`), los vertederos del
desarenador (`weir_thickness_m`) y la rampa de la mezcla (`drop_run_m`). Lo que tiene una sola pieza
o se cuenta por un atributo del diseño (las pantallas del floculador, `numero_pantallas`) sigue
diciendo «diseño». 62 componentes de 22 recetas nombran sus formas.

**Séptico, FAFA e Imhoff (F20-07b, D87).** Tres recetas de planta de `saneamiento.sedimentador`: `build_plant_septic_tank` (`septico`), `build_plant_septic_filter` (`septico_con_filtro`: el séptico y, tras un muro, el filtro de `largo_filtro` con bajante, difusor y medio hasta el 85 % de `altura_filtro`) y `build_plant_imhoff_tank` (`imhoff`: sedimentador en V con ranura y traslape, zona de espumas, digestor en tolva con la losa en un solo bloque, `tolva`, y tubería de lodos). Las tres usan `plant_units.py` y tienen piloto en `tools/blender/piloto/plant/`; las cifras citadas (OPS/CEPIS/05.163, OS.090, RAS 2000) y lo que va en ámbar, en la [ficha](familias/fichas/saneamiento.sedimentador.md) §7. Desde F20-13b cada una tiene su caserío en la cadena demo.

**Filtro percolador (F20-07b paso 4, D87 e, D90).** `build_plant_trickling_filter` hornea un `saneamiento.filtro_percolador` redondo, de cualquiera de sus seis subtipos (las clases de carga de la tabla E.4.20 del RAS 2000, que no cambian el dibujo): losa, muro, falso fondo de bloques con ranuras y un canal central a lo largo de X, el medio en dos capas (`medio_a_mano`, los primeros 0,30 m sobre los desagües, citados del RAS 2000 E.4.6.3.3.2, y `medio_filtrante` hasta `profundidad_lecho`), la columna central y los brazos. `altura_falso_fondo` y `numero_brazos` son atributos opcionales en ámbar; falso fondo, medio y distribuidor `sin_dato`. Usa `plant_units.py`, tiene piloto en `tools/blender/piloto/plant/` y su caserío FP-001 en la cadena demo; el resto, en la [ficha](familias/fichas/saneamiento.filtro_percolador.md) §7.

**Junta de desmontaje, adaptador brida–espiga y alcantarilla vial (RD-M9, D81).** Tres recetas nuevas: `build_dismantling_joint` y `build_flange_adapter` (`comun.accesorio`, por `puertos`, rectas de dos bocas: el adaptador lleva su única brida en el puerto de referencia, convención de dibujo) toman `longitud_cara_a_cara` y `diametro_brida` del diseño y `espesor_brida` si lo declara (si no, 25 mm de forma sin fuente, en ámbar); el cuerpo, el anillo prensaestopas y la espiga son formas sin fuente; tirantes, pernos y empaques quedan `sin_dato`. `build_road_culvert` (`comun.cruce`, por objeto) dibuja el barril de `diametro_alcantarilla` + 2 `espesor_pared` (0,10 m de forma sin fuente si no la declara) a lo largo de `longitud_cruce` girado por `azimut_eje`, y los dos cabezales solo si declara su ancho, altura y espesor (si no, `undeclared_by_design`); los aleros quedan `sin_dato`. Sin Blender, el respaldo dibuja lo mismo con lo declarado y dice en el inspector lo que es de presentación (`piece_inputs::flanged_fitting`, `road_culvert`). La prueba `crates/redes-cli/tests/familias_rd_m9.rs` importa un plan con las tres y las hornea si hay Blender.

### 12.2 Partes y marco de la pieza

- Marco: Z arriba, metros, origen en el centro de la **cara inferior de la losa**. La solera (fondo del
  canal, cara superior de la losa) queda en `z = base_thickness_m` y la tapa en `z = base_thickness_m + depth_m`.
- **Losa de fondo, cuerpo y cono** (`losa_fondo`, `cuerpo`, `cono` o `losa_superior`): tres sólidos
  de anillos apilados con vértices y caras explícitos (`loft`) que se tocan sin solaparse, un objeto
  por componente del despiece (D24, F20-10; antes eran un solo sólido `cuerpo`). Excéntrico: la boca se desplaza hacia −X y esa pared sube vertical hasta el marco
  (como la paramétrica). Si el pozo es tan somero que el cono no cabe sobre el fuste mínimo, el cono
  cede altura; si le queda menos que el espesor de pared, se cierra con una **losa superior plana** del
  espesor de pared. Es una regla de forma (para aprobar).
- **Marco** (`marco`): anillo en L (collar más asiento de la tapa), explícito.
- **Tapa** (`tapa`): modificador de Geometry Nodes (radio, espesor, elevación de la cara superior,
  desplazamiento en X, segmentos): se edita en el `.blend` de revisión.
- **Escalones** (`escalones`): en U (huella y dos patas empotradas), cajas explícitas, en la pared −X;
  en un cono concéntrico siguen la pared inclinada.
- **Banqueta** (`banqueta`): sobre la losa, partida por un canal recto en la dirección de la primera
  salida con DN; el canal es tan ancho como ese DN y la banqueta sube medio DN (altura de media caña).
  Sin salida con DN no hay canal que dibujar y no hay banqueta. Simplificación: el fondo del canal es
  plano (no semicircular) y las entradas no tienen canal propio.
- Cada parte es un sólido cerrado y lleva su material con color (`baseColorFactor`): `hormigon`,
  `fundicion`, `polipropileno`. El lector toma ese color cuando el `.glb` no trae `COLOR_0`.

### 12.3 Anclas por entrada y salida

- `bake::node_connections` saca de cada tramo que toca el pozo: nombre `salida__<código>` (el tramo
  empieza en el pozo) o `entrada__<código>` (termina en él), acimut desde el pozo hacia el siguiente
  vértice del trazado (grados desde +X en sentido antihorario, menos el `giro` del pozo si lo declara),
  la solera del tramo en ese extremo menos la solera del pozo, y el DN si es dato.
- La solera del tramo es la declarada (`cota_solera_inicio`/`cota_solera_fin`) o la del trazado si es
  dato. **Sin ella no hay ancla**: el sobre de `hornear` la lista en `sin_ancla` (`codigo`, `tramo`,
  `motivo`) y avisa `W_SIN_ANCLA`; un pozo sin tramos sale con «sin tramos conectados». El pozo se
  hornea igual: faltar un ancla no es faltar un dato del pozo.
- En el `.glb`, cada ancla es un *empty* con ese nombre en la cara exterior del fuste, a la cota de la
  solera del tramo, con `redes_tramo`, `redes_azimut_deg`, `redes_sobre_solera_m`, `redes_eje` y
  `redes_dn_mm`. El *empty* `solera` marca la solera del pozo.
- `biblioteca::anclas_de_glb` ahora lee las anclas por **nombre completo** (tres entradas dan tres
  anclas, antes una), en el marco de la malla y aplicando las transformaciones de los padres (antes
  restaba el centro en planta a la altura). `importar` las normaliza igual que los vértices
  (`anclas_normalizadas`). El dibujo usa primero el ancla con el código del tramo.
- Desde F15-14e (D46 P1, D57) las anclas **solo cambian el dibujo**: `pipe_layout::wall_offset` hace
  nacer el tubo a la distancia en planta del ancla con su código, de la boca de su puerto o, en una
  pieza propia, del ancla de su tipo, con los nombres del nodo como en el marco de puertos (`salida` el que sale del nodo, `entrada` el que llega, o la
  única); ningún vértice del diseño se mueve. Antes `anclar_conexiones` reescribía en el `.redes` el
  extremo de cada tramo (hasta 5 m, también en cota) y eso salía en el DXF; con ella se fue
  `conexiones_ancladas` del sobre de `biblioteca aplicar`.

### 12.4 Colocación en el visor

- `biblioteca::cota_base_modelo`: una pieza con ancla `solera` se coloca con su `z = 0` en
  **solera − altura del ancla** (la solera del objeto menos la losa); una sin ella, como antes, con la
  base en la cota de tapa. Lo usan el pase 3D, el pintor y el foco.
- **Sustituye** a la paramétrica: en `--gpu3d`, `PlacedModel::replaces` quita la pieza de `parts.rs`
  del objeto; sin `--gpu3d`, `view::build_with_models` dibuja el modelo en su lugar por el mismo camino
  que las piezas (corte, tinte de selección, recorte y niebla). Antes el pintor dibujaba la paramétrica
  y además el proxy encima. El pintor usa la malla entera hasta 20 000 triángulos y el proxy por encima
  (aviso en la barra de estado). Sin modelo o sin `.glb`, se ve la paramétrica.
- La resta del origen sigue en `f64` antes de bajar a `f32` (docs/15).
- Corregido de paso: la app volvía a girar los ejes de una malla que el lector ya da en Z arriba, así
  que toda pieza de Blender se habría visto tumbada; ahora cada triángulo lleva su normal (antes
  `[0, 0, 1]`, sin sombreado en el pase 3D).

### 12.5 Huecos de §11.6 cerrados

- `biblioteca cantidades` (y el manifiesto) guardan los `extras` **por nodo**:
  `nodo.<nombre del nodo>.<clave>` (y `malla.<nombre>.<clave>`). El material de la tapa ya no pisa al del
  cuerpo.
- `biblioteca importar` lee los `extras` y las anclas del `.glb` de origen (el normalizado es una sola
  malla sin ellos).
- `dn_mm` es nulo en las piezas de pozo: el pozo no tiene DN; su medida principal es
  `horneado.inner_diameter_m` (y el DN de cada tubo va en su ancla).
- Inspector (MAM-1155): sin `diametro_interior`, el diámetro se muestra `—`; la pieza de respaldo se
  dibuja con la constante de dibujo `FALLBACK_DRAWING_DIAMETER_M` (1,20 m), que nunca se presenta como
  dato (`Node::inner_diameter_m` frente a `Node::drawing_diameter_m`).

### 12.6 Demo y pruebas

- `redes proyecto cadena`: los 18 pozos declaran `espesor_pared` = 0,15 m y `material` = `hormigon`
  como atributos de su familia (F18-03f; los tramos y las unidades de planta, también, F18-03g), así
  que se hornean todos. Los
  12 pozos de la zona de agua no tienen tramos (sin anclas, avisado); los 6 del colector llevan su
  entrada y su salida.
- Pieza piloto versionada: `tools/blender/piloto/piloto.json` (tres tramos: dos entradas DN 200 y 160 y
  una salida DN 250) y su `<clave>.glb` (1 940 triángulos, 93 kB, cerrada, 1,7 × 1,7 × 2,6 m).
  `crates/redes-core/tests/pozo_horneado.rs` comprueba **sin Blender** que el nombre es la clave de la
  receta actual (si se toca la receta hay que rehornear el piloto; el mensaje dice cómo), las cinco
  partes, malla cerrada con volumen positivo por material, `extras` por nodo, base en 0 y tapa en
  losa + profundidad, y un ancla por tubo a su cota. Con Blender, `tests/hornear.rs` lo rehornea y exige
  los mismos bytes; sin Blender se salta con aviso.
- Capturas y `.blend` de revisión para aprobar: `out/f17-03/` (§12.7).

### 12.7 Para aprobar y medido

Capturas (`out/f17-03/`, carpeta ignorada; se rehacen con los mismos pasos):

```powershell
redes proyecto cadena --salida out\f17-03\cadena\cadena.redes
redes -p out\f17-03\cadena\cadena.redes biblioteca hornear --receta tools\blender\build_manhole.receta.json
$env:REDES_PROJECT = "out\f17-03\cadena\cadena.redes"
redes-app --snap out\f17-03\iso.png --scene iso            # y --gpu3d
redes-app --snap out\f17-03\foco.png --scene foco          # y --gpu3d
redes-app --snap out\f17-03\corte.png --scene corte        # corte vertical (solo pintor)
redes-app --snap out\f17-03\pozo-modelo.png --scene pozo-modelo   # y --gpu3d
```

- Las escenas `foco`, `corte` y `explosion` eligen ahora el primer pozo con modelo y al menos dos
  tramos (PZ-302 en la cadena); la nueva `pozo-modelo` lo encuadra sin terreno ni selección, para ver
  la pieza con sus materiales también en `--gpu3d` (con terreno, el pase 3D solo deja ver la tapa).
- El corte vertical solo existe en el pintor: el pase 3D no corta (como antes de F17-03).
- `.blend` de revisión de cuatro pozos distintos en `out/f17-03/revision/`: PZ-201 (sin tramos: sin
  anclas ni banqueta), PZ-301 (solo salida), PZ-302 y PZ-306 (entrada y salida).

Medido (Windows 11, Blender 5.1.0, CLI en release): la cadena tiene 18 pozos que dan **7 piezas
distintas** (los 12 sin tramos comparten una; cada pozo con tubos es la suya, porque sus anclas
son parte de la clave), horneadas en un proceso en **2,49 s** con `.blend`. Pieza con dos tubos:
1 868 triángulos; sin tubos: 1 676; piloto con tres: 1 940 (≈ 93 kB). El proyecto entero con modelos:
6 134 triángulos en el pintor en la escena `foco`.

Para el usuario: aprobar la forma de §12.1 (sobre todo el cono excéntrico hacia −X, la losa superior
plana de los pozos someros, la banqueta de medio DN con fondo plano y que la banqueta solo exista
con una salida con DN) y las capturas.

## 13. Familias de F17-04…F17-07, F20-08b y topografía

Los informes de cada familia horneada están en `docs/familias/`: tubería ([F17-04](familias/F17-04-tuberia.md)), accesorios ([F17-05](familias/F17-05-accesorios.md)), captación ([F17-06](familias/F17-06-captacion.md)), planta ([F17-07](familias/F17-07-planta.md)), los nueve objetos de la cadena que faltaban ([F20-08b](familias/F20-08b-cadena.md): reja manual, purga, Parshall, desinfección, casetas, reservorio, laguna y descarga; pilotos en `tools/blender/piloto/chain/`) y topografía ([F17-11](familias/F17-11-topografia.md)). Cada uno trae la partición dato/forma, los pilotos versionados en `tools/blender/piloto/`, las cifras y las decisiones pendientes.

## 14. F20-13: biblioteca compartida de piezas comerciales

Hasta F20-13 cada proyecto horneaba sus propios codos, tees y válvulas en `biblioteca/horneado/`
aunque fueran idénticos a los de otro proyecto. Ahora una **pieza en línea que no lee nada de su
sitio** se guarda también en una biblioteca del usuario y otro proyecto la toma sin Blender
(D17, precisión de F20-13).

**Qué pieza se comparte.** `Recipe::is_shared`: receta con `colocacion: puertos` y ningún
parámetro del sitio con valor (`tapa_menos_solera`, `tapa_menos_solera_si`, `menos_solera`,
`conexiones`). Codos, tees, reducciones y válvulas (compuerta, mariposa, retención, aire, purga)
sí; una válvula con `caja_valvula` (lee su profundidad), los pozos, las estructuras y la tubería, no.

**Clave sin conexiones.** La clave de D16 no cambia de forma (BLAKE3 de `redes_bake.py`, guion,
módulos y parámetros); lo que cambia es que los parámetros de una pieza en línea ya no traen nada del
proyecto:

- los puertos van en el marco de la pieza, con el ángulo dibujado al paso de la receta y el DN de
  cada boca (F17-05); nunca la cota, la posición ni los códigos;
- un codo o una tee (piezas dobladas, `PortFrameRule::HandFree`) nombra sus bocas por su lugar
  (`boca__1`, `boca__2`…) y toma como referencia el extremo del recorrido desde el que las demás
  bocas quedan más a la izquierda: un codo de 45° a la izquierda y otro a la derecha, o una tee con
  el ramal a un lado o al otro, entrando o saliendo, son la misma pieza girada en Z. El ángulo sigue
  en la clave y una pieza nunca se dobla para encajar;
- válvulas y reducciones (piezas rectas) siguen con el marco por flujo (`entrada__1`, `salida__2`):
  la retención dibuja su flecha y la reducción su entrada con él. Por eso una pieza recta montada
  con el flujo al revés puede dar una segunda clave de la misma pieza (consejo, Q2, aceptado);
- el material y los números del diseño se escriben como cualquier proyecto: «PVC» es `pvc` y DN 110
  es `110.0`.

**Dónde vive.** Solo en la carpeta que se indique con `$REDES_BIBLIOTECA` o `--compartida`: no hay
carpeta por defecto mientras el consejo de F20-13 no se ratifique (Q1; antes era
`%LOCALAPPDATA%\redes`). Sin ninguna de las dos, `hornear` usa solo la caché del proyecto
(`"compartida": null`) y `--catalogo` sale con `E_BIBLIOTECA_COMPARTIDA`. Tiene la misma forma que la
biblioteca de un proyecto: `biblioteca.json` y `biblioteca/horneado/<clave>.glb` con su
`.despiece.json` (y el `.blend` si se horneó con él). `--sin-compartida` la apaga aunque
`$REDES_BIBLIOTECA` la indique.

**Manifiesto atómico y con cerrojo (consejo, B1/B3).** Varios proyectos pueden publicar a la vez en
la misma compartida. Cada uno mide sus piezas, toma `biblioteca.json.lock` (creado con
`create_new`: quien lo crea lo tiene y escribe en él su ficha, `<proceso>.<n>`, una por toma; los
demás reintentan cada 20 ms y salen con `E_IO_BLOQUEADO`, que nombra el `.lock` para borrarlo si
ningún `redes` está horneando, solo cuando **la misma ficha** lleva 10 s en él: esperar mientras el
cerrojo pasa de mano no cuenta, F18-02d), **relee**
el manifiesto bajo el cerrojo, fusiona sus entradas, lo escribe en un temporal de la misma carpeta y
lo renombra encima (`atomic_file::write_atomic`), y suelta el cerrojo. Un lector sin cerrojo ve el
manifiesto viejo o el nuevo, nunca medio. El manifiesto de cada proyecto (`Biblioteca::guardar`) se
escribe igual. Un `biblioteca.json` compartido truncado o dañado nunca rompe un proyecto: `hornear`
avisa `W_BIBLIOTECA_COMPARTIDA`, deja la compartida de lado en esa pasada, hornea con la biblioteca
del proyecto y no sobrescribe el archivo dañado; `--catalogo`, que escribe en ella, sale con
`E_BIBLIOTECA_COMPARTIDA`. Si publicar en la compartida falla (cerrojo, permisos), también es un
aviso: el proyecto ya tiene su copia. La app no lee la compartida: abrir un proyecto no depende de
ella.

**Cómo se usa.** `redes biblioteca hornear` con proyecto: para cada pieza compartida que el proyecto
no tiene, la copia de la biblioteca compartida a la caché del proyecto (aunque falte el `.blend`) y
la cuenta en `horneado.de_compartida`; solo hornea con Blender lo que no está en ninguna; al
terminar deja en la compartida lo nuevo y lo anota en su manifiesto. El proyecto sigue guardando su
copia: se abre solo, en otra máquina, sin la carpeta del usuario, y la app no cambió. Cada archivo se
escribe aparte y se renombra, como la caché de D16.

```powershell
$env:REDES_BIBLIOTECA = "D:\redes-compartida"
# El juego de un catálogo, sin proyecto: codos, tees y reducciones con receta, y las válvulas de
# cada DN de sus tubos en el material que se dé (el catálogo de tubos no dice de qué son)
redes biblioteca hornear --catalogo demo\catalogos\pvc-plastigama-presion-ec.catalogo.json --recetas tools\blender --material-valvulas hierro_ductil
# Qué hay en la biblioteca compartida
redes biblioteca lista --compartida
```

**Qué catálogo da la clave de una pieza compartida (F20-13d).** Un codo, una tee o una reducción
toma su fila con la misma precedencia que un tramo (F20-00e, `catalogue::assigned_catalogue`), pero
mirando **al accesorio**, no a sus tubos:

1. el catálogo cuya asignación por tramos (`--tramos` o `catalogo` del objeto en el plan) nombra el
   **código del accesorio**; nombrar los tubos a los que se une no basta, porque comparten un solo
   espacio de códigos (D11) y cada código es un objeto;
2. si no, el de la **zona** que contiene al accesorio (por su código en `codigos` o por su posición en
   planta dentro del `poligono`); dos zonas con catálogo del mismo material son un error, no una
   elección;
3. si no, el de la **red de sus tubos** (todos de una sola red) para el `material` que declara el
   **accesorio**.

En ese catálogo, la fila es la del tipo (`codo`, `tee`…), los DN de sus bocas y, en un codo, el ángulo
dibujado al paso de la receta. La clave sale de lo que esa fila escribe en los parámetros: la línea de
fuente (`catálogo <fabricante> · <línea>; <documento> (<edición>); <referencia de la fila>`) y los
valores (cota de inserción por boca, ángulo). Por eso **dos catálogos distintos dan dos piezas aunque
la fila sea igual**: otro fabricante, otra línea, otra edición del documento u otra referencia de la
tabla cambian la clave (`another_catalogue_gives_its_elbow_another_key`). En cambio, el nivel que
asignó el catálogo (tramo, zona o red) y el nombre del archivo no entran: el mismo catálogo asignado a
una zona en un proyecto y a toda la red en otro da la misma pieza compartida. Sin catálogo que aplique,
la pieza se hornea «sin especificación de fabricante» y el inspector lo dice (consejo, B2).

`--red` es `agua` por defecto (consejo, Q3): solo cambia la red de los tubos de prueba, no la pieza.
Si el catálogo declara su `red` (campo opcional de `redes.catalogo/1`, declarado y nunca deducido) y
no es la de `--red`, sale `E_CATALOGO_RED`; `redes importar catalogo` hace la misma comprobación.

La salida de `--catalogo` da, por receta, cada pieza con su clave, las filas que no se pudieron
resolver con su motivo y, en `sin_receta`, los tipos del catálogo que ninguna receta dibuja (la
unión, hoy). El catálogo de PVC del demo da 8 codos (45° y 90° en DN 63, 90, 110 y 160) y 4 tees:
2,6 s de Blender para los 8 codos.

**Colocación.** El manifiesto anota `horneado.marco: bocas_sin_mano` en una pieza doblada y
`horneado.biblioteca: compartida` en una compartida. `model_placement` arma el marco con la misma
regla y gira la pieza a sus tubos; `piece_anchors` renombra cada boca por el tubo que llega
(`boca__<tramo>`), así el tubo nace en la boca de su puerto aunque la pieza se haya enmarcado desde
el otro extremo. El inspector dice «biblioteca compartida (catálogo, DN y ángulo; sin datos del
sitio) · clave …» o «biblioteca del proyecto · clave …». Una compartida sin fila de catálogo (su
`especificacion` es «sin especificación de fabricante», o una válvula, que no lee catálogo) dice
«biblioteca compartida (sin catálogo: material, DN y ángulo; …)» (consejo, B2); `biblioteca lista`
da la misma línea en `origen` de cada pieza.

**Cerrojo con cola (F18-02d).** Antes, los 10 s contaban desde que el que espera llegaba: con ocho
publicadores en cola y el disco cargado (cada toma relee, escribe y hace `fsync`; se midieron tomas
de hasta 1,2 s con la suite corriendo), el último de la cola podía salir con `E_IO_BLOQUEADO`
aunque el cerrojo nunca estuvo atascado, y el mensaje le pedía borrar un `.lock` vivo. Además el que
suelta lo vuelve a tomar enseguida (los demás duermen 20 ms entre intentos), así que la cola no es
justa. Ahora cada toma escribe una ficha distinta y el que espera reinicia la cuenta cuando la ficha
cambia o el `.lock` desaparece; solo un dueño que no suelta en 10 s es un cerrojo atascado. La prueba
`a_lock_that_keeps_changing_hands_is_waited_on_past_the_timeout` lo fija con un plazo de 300 ms y un
cerrojo que cambia de mano durante 1,2 s.

**Limpieza de la compartida (F20-13c).** La compartida solo crece. `redes biblioteca limpiar
--compartida` (la de `$REDES_BIBLIOTECA`, no hay otra) lista sin borrar:

- `piezas_huerfanas`: archivos de pieza (`<clave>.glb`, `.despiece.json`, `.blend`) de
  `biblioteca/horneado/` cuya clave ya no está en `biblioteca.json`;
- `temporales`: los temporales y el cerrojo de procesos que ya terminaron: `<clave>.tmp.<proceso>.<ext>`
  de un horneado o de una copia, `lote-<proceso>.json` de Blender, `biblioteca.json.<proceso>.<n>.tmp`
  de una escritura atómica y `biblioteca.json.lock` con la ficha de su dueño. Los nombres salen de
  `bake::staged_piece`, `bake::bake_jobs_file` y `atomic_file`, los mismos que usa `hornear`;
- `en_uso`: lo mismo de un proceso que sigue vivo o de un cerrojo sin dueño legible: se conserva y
  sale `W_COMPARTIDA_EN_USO`;
- `sin_uso`, solo con `--proyectos a.redes,b.redes`: las piezas del manifiesto que ningún objeto de
  esos proyectos dibuja (su `modelo`).

Con `--borrar` quita lo listado: primero los temporales y el cerrojo de procesos muertos (un cerrojo se
relee y solo se borra si sigue con la ficha del mismo dueño muerto), luego saca del manifiesto, bajo
su cerrojo, las piezas sin uso, y por último borra sus archivos y los huérfanos. Si hay algo `en_uso`,
solo quita lo de procesos muertos: un horneado copia la pieza a la compartida antes de anotarla y la
limpieza la tomaría por huérfana. Qué procesos viven lo pregunta la CLI al sistema (`tasklist`); si
no puede preguntar, los da por vivos. `--dry-run` no borra nada. Nunca toca la caché de un proyecto:
cada proyecto guarda su copia de las piezas que tomó (D17). Límite: un `redes` que empiece a hornear
entre la lista y el borrado puede ver desaparecer una pieza recién copiada sin anotar; su publicación
avisa `W_BIBLIOTECA_COMPARTIDA` y el proyecto ya tiene su copia. Pruebas: `shared_cleanup::tests` y
`crates/redes-cli/tests/biblioteca_limpiar.rs`.

**Despiece.** Viaja con la pieza: la compartida guarda el `.despiece.json` junto al `.glb` y el
manifiesto del proyecto lo lee igual (D24, F20-10).

**Pilotos y pruebas.** `tools/blender/piloto/compartida/` versiona el codo DN 110 de 90° del
catálogo de PVC del demo; `plastigama.json` nombra el catálogo y la prueba de pilotos resuelve sus
filas como un proyecto. La aceptación (`crates/redes-cli/tests/biblioteca_compartida.rs`): dos
proyectos distintos (otro sitio, 2 400 m más arriba, otros códigos, el codo girado al otro lado y el
material y el DN escritos de otra forma) toman el mismo `.glb` de la compartida sin Blender; con
Blender instalado, el primero lo hornea y el segundo lo toma, byte a byte igual al piloto. El piloto
de la tee se rehorneó con sus bocas neutras. Las cachés anteriores no se migran (D10). Tras el
consejo: ocho hilos publicando a la vez conservan todas sus piezas
(`concurrent_publishers_keep_each_others_pieces`), un lector nunca ve medio archivo
(`a_reader_never_sees_half_a_file`), un manifiesto truncado avisa y no rompe el horneado, sin
`$REDES_BIBLIOTECA` ni `--compartida` no se usa ninguna ni se escribe en la carpeta del usuario, otro
catálogo da otra clave al mismo codo y un catálogo que declara otra red sale con `E_CATALOGO_RED`.
## 15. F20-15: piezas propias del usuario con despiece

Una pieza que **no tiene receta** (la que el usuario ya modeló o la que un agente modela por él) entra
con `redes biblioteca importar` y, si trae su despiece, cuenta en la lista de materiales igual que una
horneada (D14, D24). La skill guiada `skills/redes-modelado` (D5, sin guiones) enseña a modelarla:
metros y Z arriba, un objeto con nombre por componente con `redes_parte` y `redes_material` en sus
propiedades personalizadas, anclas `entrada`, `salida` y `solera`, medidas solo del diseño, del
catálogo (D22) o de la ficha (D20) con su fuente, y `<pieza>.despiece.json` junto al `.glb`.

**El archivo.** `redes.despiece/1`, con las mismas filas que escribe `redes_bake.py` (componente,
descripción, cantidad, unidad, material, DN, clase, fuente, motivo) y, en lugar de `receta`, lo que
en una receta dice su contrato: `pieza`, `unidades: "m"` y `no_se_cuenta` (las partes dibujadas que no
son material, cada una con su motivo). La medida de cada fila es la del contrato de las recetas:
`m3` con cantidad es `volumen`, `u` con cantidad es `piezas`, sin cantidad es `sin_dato` (con motivo).
Un campo fuera del contrato lo invalida.

**Qué comprueba `importar`** (`redes_core::user_piece`), sobre el `.glb` de origen antes de
normalizarlo (`biblioteca::mesh_objects`: cada nodo con malla, su `redes_parte`, su material, sus
`redes_piezas`, su volumen en el marco del mundo y sus aristas que no comparten exactamente dos caras):

| Comprobación | Aviso |
|---|---|
| no hay `<pieza>.despiece.json` junto al `.glb` | `W_DESPIECE_AUSENTE` |
| esquema, `unidades: "m"`, `pieza`, campos del contrato; fila medida sin fuente o sin material, `sin_dato` o `no_se_cuenta` sin motivo, unidad que no es `m3` ni `u`, cantidad negativa; `--escala` distinto de 1 | `W_DESPIECE_INVALIDO` |
| un objeto con malla sin `redes_parte`, o con uno que no es componente ni `no_se_cuenta` | `W_DESPIECE_NO_DECLARADO` |
| un componente medido o `no_se_cuenta` sin ningún objeto | `W_DESPIECE_SIN_OBJETO` |
| volumen (por componente y material) fuera de tolerancia, malla abierta o no múltiple en un componente de volumen, número de piezas distinto, `redes_piezas` que no es un entero ≥ 1 | `W_DESPIECE_CANTIDAD` |

**Tolerancia del volumen** (D24, consejo del 01/12): `|declarado − medido| ≤ máx(0,5 % del medido;
1 cm³ = 0,000001 m³)`. Las filas de volumen se escriben con 6 decimales. El piso anterior, 0,0001 m³,
era tan grande como el vástago entero de la válvula de ejemplo y ocultaba una declaración errónea
(la fixture declaraba 0,0001 m³ para un vástago de 0,000076 m³ y 0,0062 m³ para un cuerpo de
0,00616 m³). El 0,5 % cubre medir en Blender en doble precisión frente al `.glb` en simple. Las
piezas se comparan exactas: un objeto sin `redes_piezas` cuenta 1 solo en una fila en `u` (en una
fila en `m3` cuenta su volumen); el que representa más de una pieza debe declararlo.

**Malla cerrada.** Antes de contar aristas, los vértices a menos de 0,1 mm se sueldan por distancia
(no por una clave de redondeo, que separaba dos copias de un vértice a ambos lados del límite y daba
una malla «abierta» falsa). Una arista usada por un número de caras distinto de 2 (suelta, o
compartida por tres o más) hace la malla abierta o no múltiple y su volumen no se cuenta.

**Límite: sólidos solapados.** `importar` no detecta un objeto dentro de otro (el volumen se contaría
dos veces). Una caja envolvente daría falsos avisos en piezas huecas (el disco de una válvula dentro
de su cuerpo), así que no se comprueba; la skill pide modelar los sólidos sin solaparse y poner lo
que va dentro (el agua) en `no_se_cuenta`.

**Cifras pequeñas.** El inspector y el CSV muestran un volumen menor de 0,1 m³ con tres cifras
significativas (`0.000076 m³`, no `0.000 m³`) y `cantidades --grupo despiece` redondea a 6 decimales.

**Resultado.** Los avisos no cambian `ok` (la pieza se importó y se dibuja). `data.despiece` dice
`estado` (`valido`, `ausente`, `invalido`), `componentes`, `archivo` y `motivo`. Con despiece válido,
el manifiesto guarda sus filas en `despiece` y `cantidades --grupo despiece` las cuenta en cada objeto
que use la pieza; si no, guarda el motivo en `sin_despiece` y el objeto sale en `sin_despiece` con
ese motivo (nunca se cuenta a medias). El inspector muestra «Despiece» con sus filas, o «sin
despiece: <motivo>» en ámbar.

**Prueba de aceptación.** `crates/redes-cli/tests/fixtures/pieza_propia/` versiona una válvula de compuerta de
ejemplo (medidas inventadas para la prueba, citadas como tales) modelada como dice la skill:
`modelar_valvula_ejemplo.py` es solo el guion de la fixture, no una receta. `crates/redes-cli/tests/
pieza_propia.rs` la importa con el binario real, la aplica a la válvula del proyecto demo y comprueba
que sus filas suman en `cantidades --grupo despiece`; sin despiece, con un componente sin declarar,
con un volumen un 10 % mayor, con el vástago declarado a 4 decimales (0,0001 m³), con un componente sin objeto o con una fila sin fuente, la válvula sale
en `sin_despiece` con el motivo del aviso.

## 16. F21-12: niveles de detalle de un modelo

El formato `.glb`, el despiece y la clave de la caché no cambian. La vista GPU dibuja cada modelo
en tres niveles: su caja propia girada como él, una versión simple y la malla completa. La simple
la deriva la app al cargar la pieza, una vez por id, agrupando los vértices en una rejilla
(`redes_core::scene_lod::reduced_model`, determinista). Una pieza de 64 triángulos o menos se queda
con su malla. Las cantidades, el despiece y las exportaciones leen siempre la malla completa. Los
niveles horneados en Blender por receta quedan para F21-12b (docs/16 §F21-12, D21).

## 17. F19-01: las piezas en la escena de Blender

`redes exportar blender` (D75, docs/16 §F19-01) devuelve las piezas horneadas a Blender tal como el
visor las coloca: cada `.glb` de la biblioteca se importa una vez (colección `plantillas`, excluida)
y cada objeto que lo usa recibe copias de sus mallas con malla compartida, con su `redes_parte` y
el `redes_codigo` del objeto. Los materiales de la receta se unen por nombre con los de la escena
(un `hormigon` para todo el proyecto). Un objeto sin pieza, o con el `.glb` ausente, sale con su
respaldo paramétrico y lo dice en `redes_respaldo`; el `.blend` de revisión de cada pieza
(`<clave>.blend`, D16) no se usa. El formato `.glb`, las anclas, el despiece y la clave de la caché
no cambian.

## 18. F25-12: las recetas como base oficial

Las 36 recetas de `tools/blender/` se publican como elementos `redes.biblioteca/1` de la capa
oficial (`biblioteca-oficial/` en el repo, `biblioteca/` en el paquete; D128, D141, docs/28 §13.1):
cada uno con su receta en `fuente/` (copia byte a byte de `tools/blender`), un piloto versionado
como modelo de muestra, ficha de dibujo, despiece sin cantidades y conexiones donde la receta dibuja
la unión. `tools/blender` sigue siendo donde se escriben las recetas: cambiar una es publicar otra
versión de su elemento (la prueba `biblioteca_oficial` lo exige).

`redes biblioteca hornear --receta X` toma la receta de la capa oficial cuando no está en la ruta
dada ni en `--recetas`, y Blender la corre desde una copia en `horneado/lote-<pid>/`: la clave y las
piezas son las mismas que con `tools/blender`. `biblioteca importar --glb X --capa usuario
--licencia L` deja la pieza propia de §15 como elemento de la capa de usuario en vez de en la
biblioteca del proyecto.
