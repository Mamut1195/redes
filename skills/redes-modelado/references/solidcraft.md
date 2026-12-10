# Modelar la pieza en SolidCraft (segunda vía, D122–D126)

SolidCraft es un CAD paramétrico en Rust (MIT/Apache) que se maneja sin ventana con guiones JSON.
Es la **segunda vía** para una pieza propia, al lado de Blender (`modelado.md`): sirve sobre todo
para **ensamblajes con tornillería normalizada** (válvulas, llaves, accesorios bridados), porque
trae biblioteca de pernos, tuercas y arandelas ISO y un BOM por número de parte. No reemplaza las
recetas de Blender (`tools/blender/`, D125). No hay importador STEP en Redes (D123).

Piloto: `out/piloto-solidcraft/LEEME.md` (F24-30); guion de ejemplo en
`references/solidcraft/valvula_compuerta_dn150_pn10.json`.

## 1. Versión y `chord` fijados (D126)

| Qué | Valor |
|---|---|
| SolidCraft | **0.60.0**, portable (`solidcraft-cli.exe`). Otra versión: repetir el piloto antes de usarla |
| `--chord` del `.glb` | **0,5 mm** (válvula DN 150: 20 006 triángulos, 720 KB). `0,2` solo para una vista de primer plano (35 266). No uses `0,1` ni menos: el número de triángulos no baja de forma monótona (las tuercas pasan de 6 910 a 8 214) |
| Nombre del archivo de salida | fijo (`<pieza>.glb`): el nodo raíz del `.glb` lleva ese nombre, y cambiarlo cambia los bytes |

Lee antes las guías que trae el programa: `solidcraft-cli skill`, `solidcraft-cli skill
solidcraft-modeling` y su `reference.md` (sección «Command scripts»), y `solidcraft-mechanisms`
para componentes. `solidcraft-cli commands --id <comando>` da los parámetros de uno.

## 2. Flujo

1. **Tabla de medidas con fuente** (`modelado.md` §1). Lo que no tiene fuente se dibuja y se dice
   «dibujo» en la `fuente` de la fila, o la fila va `sin_dato`.
2. **Guion** `<pieza>.json` (`{"commands":[…]}`), en mm, **Z arriba y el paso del agua según X**,
   el eje del paso en el origen. Un cuerpo por componente con `body_name` (`solid.cylinder`,
   `solid.box`, `operation: new|join|cut` con `targets`), sin solapes entre cuerpos de distinto
   material (`despiece.md`).
3. **Componentes con nombre** para cada cuerpo propio: `component.create` → `component.move_bodies`
   → `component.metadata.set` con `part_number`, `description` y `properties.redes_parte`.
4. **Tornillería de la biblioteca**: `parts.insert` con `family`, `size`, `length`, `point` y
   `direction` (de la punta hacia la cabeza), un `name` por pieza (`perno_salida_3`), y luego
   `component.metadata.set {component, properties: {redes_parte: "pernos"}}`.
5. **Apariencia con nombre = material de Redes**: `appearance.assign {bodies|components, color,
   name: "fundicion_gg25", pbr}`. El `.glb` nombra el material como la apariencia, y Redes toma ese
   nombre cuando falta `redes_material`.
6. **Construir y medir**: `solidcraft-cli eval <pieza>.json` da volumen, caja y caras de cada
   cuerpo; compáralos con lo que calculaste.
7. **Exportar**: `solidcraft-cli run <pieza>.json --save <pieza>.sc --out <pieza>.step --out
   <pieza>.glb --chord 0.5` y el BOM con un guion de un paso sobre el `.sc`:
   `{"commands":[{"command":"assembly.bom","params":{"path":"<pieza>_bom.csv"}}]}` →
   `solidcraft-cli run bom.json --in <pieza>.sc`.
8. **Despiece**: una fila por fila del BOM (abajo §4) en `<pieza>.despiece.json`.
9. **Importar, aplicar y contar** como en `SKILL.md` (pasos 6 y 7).

## 3. Lo que da el `.glb` de SolidCraft

- Metros, Y arriba (nodo raíz con escala 0,001 y giro), un nodo por ocurrencia (`perno_salida_3:1`)
  con su matriz y, debajo, un nodo de malla por cuerpo (los cuerpos propios con su `body_name`; las
  piezas normalizadas, `BodyN`).
- Materiales con el nombre de la apariencia, color, metálico y rugosidad.
- Determinista: el mismo guion da los mismos bytes en `.glb`, STEP y BOM (el `.sc` no: lleva hora).
- **No trae** `extras` (ni `redes_parte` ni `redes_piezas`) **ni anclas** (nodos vacíos), y repite
  la malla de cada perno (sin instancias).

Por eso, **hoy** `biblioteca importar` responde `W_DESPIECE_NO_DECLARADO` y la pieza se dibuja pero
no se cuenta, y sin ancla `solera` se apoya en la cota de tapa. Lo resuelve F24-31 (Redes toma el
`redes_parte` del componente y las anclas sin editar el `.glb`); hasta entonces dilo en el informe
y no edites el `.glb` a mano con un guion propio.

## 4. Del BOM al despiece, sin reglas inventadas (D124)

| BOM de SolidCraft | Fila de `redes.despiece/1` |
|---|---|
| `properties.redes_parte` (JSON) | `componente` |
| `description` | `descripcion` |
| `count` | `cantidad` en `u` |
| nombre de la apariencia | `material` |
| `part_number` y `count` | primera parte de la `fuente` («cantidad: BOM de SolidCraft (ISO 4017 M20x80, 16)») |

El BOM es fuente de **cantidad**, no de especificación: la clase, el largo y el material del perno
salen del catálogo del fabricante o de la norma de bridas que trae el usuario (D106, D116). Lo que
el modelo dibuja sin fuente (dos arandelas por perno, un largo «que cabe») se dice en la `fuente`
como dibujo, o la fila va `sin_dato` con su motivo y sale «—» en la lista de materiales.

**Tornillería de la unión (D113).** Una válvula aislada lleva sus dos juegos de pernos, tuercas,
arandelas y empaques porque así se compra y se modela. En una red los pernos son de la **unión**
(dos bocas bridadas), y F24-25b los contará una vez por unión desde el catálogo: entonces la pieza
los dibuja pero los declara en `no_se_cuenta` («los cuenta la unión, D113»), o no los dibuja.

## 5. Bibliotecas y lo que falta

- **Piezas normalizadas** (`parts.library`, `parts.insert`): ISO 4762, 7380-1, 10642, 4014/4017
  (perno hexagonal hasta 120 mm), 4032 (tuerca), 7089 y 7092 (arandela), DIN 127, ISO 4026–4028,
  8734, 15 (rodamientos), GOST y ASME/ANSI en pulgadas. M20 incluido. Sin espárragos ni pernos de más
  de 120 mm: una unión PN 16 grande pide modelarlos aparte, con su fuente.
- **Biblioteca propia**: cada pieza de red es un diseño `.sc` paramétrico guardado en una carpeta
  (válvula, llave de paso, codo bridado…). Se reutiliza con `component.insert_design {path,
  structure: true, reuse: true, translate}` y, si declara parámetros, `parameters: {DN: "150 mm"}`;
  el BOM `levels: flat` cuenta lo que hay dentro (probado en el piloto: dos válvulas → 32 pernos).
  `library.export` y `library.apply` guardan solo apariencias y materiales, no piezas.
- **Modelar lo que falta**: primitivas (`solid.cylinder`, `solid.box`, `solid.cone`), bocetos con
  extrusión, revolución y barrido, agujeros (`solid.hole`) y patrones circulares sobre el círculo de
  pernos. Cada medida, con su fuente; si no la hay, dibujo y dicho.

## 6. Límites

- Sin GUI: todo por `solidcraft-cli run|eval`. No abras la ventana.
- La pieza no gira con el tubo en Redes (`SKILL.md`, «Informe»).
- Un `.glb` de 70 cuerpos pesa ~0,7 MB a `chord 0,5`; una planta completa puede crecer mucho (lo
  mide F24-32).
- Sin scripts de Python ni de Rust para convertir: el guion JSON es el único artefacto.
