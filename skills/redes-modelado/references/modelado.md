# Modelar la pieza en Blender

Cómo dejar una pieza lista para `redes biblioteca importar` con despiece. Las reglas generales del
`.glb` (triángulos, sin cámaras ni luces, licencia) están en `docs/17-biblioteca-modelos.md` §5;
aquí va lo que el despiece necesita.

## 1. Antes de modelar: la tabla de medidas

Escribe primero, fuera de Blender, una tabla con cada medida que vas a dibujar:

| Medida | Valor | Fuente |
|---|---|---|
| DN | 100 mm | diseño (atributo `dn` del objeto) |
| diámetro de brida | 220 mm | catálogo «Fabricante X, línea Y», tabla 3, p. 12 |
| espesor de brida | — | el catálogo no lo publica → se pregunta |

- **Diseño**: un atributo del objeto en el plan, o lo que el ingeniero te dio por escrito.
- **Catálogo del fabricante** (D22): el que eligió el ingeniero; tabla y página.
- **Ficha de la familia** (D20): `redes ficha <familia> [subtipo]` da la ruta; cita la fila.
- Una medida sin fuente **no se dibuja con un valor «típico»**. Pregunta. Si no hay respuesta, el
  componente que dependía de ella va como `sin_dato` con su motivo (`despiece.md` §2).

Las fuentes de esta tabla son las que escribes en la `fuente` de cada fila del despiece.

## 2. Unidades y ejes

- **Metros.** `Scene Properties → Units`: sistema métrico, escala 1,0, longitud en metros. La CLI
  mide el `.glb` en metros e importa con `--escala 1` (con otra escala el despiece no vale).
- **Z arriba en Blender.** El exportador escribe Y arriba (`+Y Up`, por defecto) y Redes lo vuelve a
  Z arriba al leerlo.
- **Paso del agua según X**: la entrada hacia −X y la salida hacia +X. no des por hecho que Redes
  gire la pieza según el tubo (docs/23), así que modela siempre en ese marco.
- **Origen**: da igual dónde quede; `importar` centra la pieza en planta y apoya su base en z = 0.
  Lo que fija la altura en la red es el ancla `solera` (§4).
- **Escala de los objetos en 1.** Aplica las transformaciones (`Ctrl+A → All Transforms`) antes de
  medir y de exportar: el volumen se mide con la malla tal como queda.

## 3. Un objeto con nombre por componente

Cada componente del despiece es **uno o varios objetos de malla** de Blender:

| En Blender | Qué poner | Para qué |
|---|---|---|
| Nombre del objeto | el componente y, si hay varios, un sufijo: `cuerpo`, `brida_entrada`, `brida_salida` | que se lea en el `.blend` y en el `.glb` |
| Propiedad personalizada `redes_parte` (texto) | el nombre del componente en el despiece: `cuerpo`, `bridas` | la CLI agrupa los objetos por ella |
| Propiedad personalizada `redes_material` (texto) | el material en minúsculas y sin tildes: `hierro_ductil`, `acero`, `hormigon`, `pvc` | debe ser igual al `material` de la fila |
| Material de Blender | uno por objeto, con el mismo nombre que `redes_material` y su color base | el color en el visor |
| `redes_piezas` (entero ≥ 1) | cuántas piezas representa el objeto; **obligatorio si representa más de una** (sin él cuenta 1) | componentes contados por `piezas` |
| `redes_dn_mm`, `redes_clase` (opcionales) | DN y clase del componente, si el diseño los da | para leerlos en el `.blend` |

Las propiedades personalizadas se ponen en `Object Properties → Custom Properties` (del **objeto**,
no de la malla). Son las mismas que usan las recetas (`tools/blender/redes_bake.py`).

- Varios objetos pueden tener el mismo `redes_parte` (dos bridas, seis escalones): la fila suma sus
  volúmenes o cuenta sus objetos.
- Un componente de dos materiales lleva una fila por material (`despiece.md` §2).
- **Mallas cerradas** en todo componente que se mide por volumen: sin agujeros, sin caras sueltas,
  normales hacia fuera. Un sólido abierto no tiene volumen y la CLI lo rechaza. Compruébalo con
  `3D-Print Toolbox → Checks → Non Manifold` o con `redes biblioteca cantidades --glb` (`cerrada`).
  La CLI suelda los vértices a menos de 0,1 mm y rechaza toda arista que no compartan exactamente
  dos caras (suelta, o de tres o más caras: dos cajas que se tocan por una arista son un solo objeto
  no múltiple; sepáralas en dos objetos).
- **Sin sólidos solapados**: la CLI no detecta un objeto metido dentro de otro y su volumen se
  contaría dos veces. Modela cada material sin solaparse con los demás (el disco de la compuerta en
  el hueco del cuerpo, no dentro de un cuerpo macizo) y pon en `no_se_cuenta` lo que se dibuja dentro
  solo para leer la sección (el agua).
- Nada de modificadores sin aplicar: se exporta con `Apply Modifiers`, pero mide después de
  aplicarlos.
- Lo que no es material (agua, envolventes, ejes de referencia) también lleva `redes_parte`, y ese
  nombre va en `no_se_cuenta` del despiece.

## 4. Anclas para conectar los tubos

Las anclas son *empties* (`Add → Empty → Plain Axes`), sin malla. Redes las reconoce por el nombre:

| Nombre del *empty* | Dónde va | Qué hace |
|---|---|---|
| `entrada` | en la cara de entrada (−X), en el eje en planta y **a la cota de la solera del tubo** (el fondo interior) | el tramo que sale del nodo entra por aquí (`biblioteca fijar`) |
| `salida` | igual en la cara de salida (+X) | el tramo que llega al nodo entra por aquí |
| `entrada__TB-12`, `salida__TB-13` | como arriba, con el código del tramo | si la pieza es para un objeto concreto |
| `solera` | en el fondo interior del paso, en el eje | la pieza se apoya con este punto en la cota de solera del objeto; sin él, la base va a la cota de tapa |

Los tramos de Redes van por su **solera** (cota del fondo interior), por eso las anclas van ahí y no
en el eje del tubo. Las anclas solo cambian el dibujo: los vértices del diseño no se mueven (D46 P1).

## 5. Exportar

`File → Export → glTF 2.0`:

- **Format**: glTF Binary (`.glb`).
- **Include → Custom Properties**: activado (sin esto no hay `redes_parte` y la pieza queda sin
  despiece).
- **Transform → +Y Up**: activado (por defecto).
- **Data → Mesh → Apply Modifiers**: activado.
- **Material → Materials**: Export.
- Sin cámaras ni luces.

Desde la consola de Blender, lo mismo:

```python
bpy.ops.export_scene.gltf(
    filepath="valvula_compuerta_ejemplo.glb",
    export_format="GLB",
    export_extras=True,
    export_yup=True,
    export_apply=True,
    export_materials="EXPORT",
)
```

Guarda el despiece **junto al `.glb` y con el mismo nombre**: `valvula_compuerta_ejemplo.glb` →
`valvula_compuerta_ejemplo.despiece.json`. `biblioteca importar` lo busca ahí.

## 6. Medir en Blender

El volumen de un objeto es el de su malla cerrada en coordenadas del mundo (con las transformaciones
aplicadas, la malla ya lo está). Mídelo con `3D-Print Toolbox → Statistics → Volume`, o en la consola:

```python
import bmesh
def volumen(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.transform(obj.matrix_world)
    v = bm.calc_volume(signed=False)
    bm.free()
    return v
```

`calc_volume` solo lee: no fusiona ni reordena la malla. Redondea a 6 decimales (1 cm³) al
escribir la fila. Si el número que mides y el que mide la CLI no cuadran, casi siempre es una malla
abierta, una escala sin aplicar o un objeto con el `redes_parte` equivocado.
