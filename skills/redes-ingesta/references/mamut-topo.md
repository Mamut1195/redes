# Salida de MAMUT Topo → topografía de Redes (RD-T15)

MAMUT Topo (`topo`, la CLI; `mamut-topo`, la ventana) procesa nubes de puntos: importa CSV y
LAS/LAZ/COPC a un almacén, clasifica el suelo, rasteriza, saca curvas y perfiles. Redes **no lo
llama ni lo enlaza**: se une por formato. Lo que escribe es un GeoTIFF, un LAS o un CSV, y cada uno
entra a Redes por el camino de su formato (`topografia.md` §3.4, §3.5 y §3.1). Esta referencia dice
lo que esos archivos traen y lo que **no** traen, leído del código de MAMUT Topo 0.1.0
(`topo-io/src/geotiff.rs`, `las_writer.rs`, `topo-cli/src/lib.rs`, `topo-algorithms/src/raster.rs`);
si su código cambia, manda el código.

Tres reglas antes de nada:

1. **Ningún archivo de MAMUT Topo trae el CRS.** Ni el GeoTIFF (no escribe `GeoKeyDirectory`) ni
   el LAS (`export-las` y `classify` escriben sin WKT; su informe lo dice: «sin CRS asignado»).
   El CRS sale de la entrega original (§4) o del usuario; nunca de las magnitudes ni de los bordes.
   El datum vertical, igual: pregúntalo (`topografia.md` §5).
2. **Una celda rellenada por distancia inversa (IDW) no es un dato medido**, y el GeoTIFF no la
   marca: tú la marcas como `sin_dato` (§2.2) antes de que entre al TIN.
3. **La clasificación de `topo classify` es automática** y el LAS no lo dice: decláralo tú en
   `fuentes` (§3.2).

## 1. Qué escribe cada orden

| Orden | Archivo | Qué trae | Qué no trae |
|---|---|---|---|
| `topo raster <almacén> <salida.tif> --cell <m> [--method min\|max\|mean\|nearest] [--class 2] [--clip …] [--fill-idw <radio> --fill-power <p>]` | GeoTIFF de **una banda Float32**; la fila 0 es la del norte; `ModelTiepoint` (33922) en la **esquina** noroeste de la celda (0,0); `ModelPixelScale` (33550) = `[celda, celda, 0]` | la cota de cada celda según `--method` (por omisión **`min`**: el punto más bajo de la celda); **NoData = NaN** | CRS (`GeoKeyDirectory` 34735), `GTRasterTypeGeoKey`, la etiqueta `GDAL_NODATA` (42113) y cualquier marca de las celdas interpoladas |
| `topo classify <almacén> <salida.las> [--cell 1 --dh 0.5 --slope 0.65 --max-window 20 --max 2000000]` | LAS **1.4**, escala 0,001, `generating_software` = `MAMUT Topo 0.1.0` | cada punto con su clase: **2** suelo; **6** todo punto más de `--dh` m sobre el suelo de su celda (edificios, pero también árboles, postes o vehículos: no es solo «edificio»); **0** (nunca clasificado) donde su celda no tiene suelo | CRS; una marca de que la clase es automática; más de `--max` puntos (2 000 000 por omisión: el informe dice `truncated`) |
| `topo export-las <almacén> <salida.las> [--class …] [--max 1000000]` | LAS 1.4, escala 0,001; la extensión `.laz` lo comprime | los puntos del almacén con su clase, intensidad y tiempo GPS | CRS; otros VLR del archivo de origen y sus dimensiones extra; más de `--max` puntos (`truncated`) |
| `topo contours … --out curvas.csv [--dxf curvas.dxf]` | CSV `elevation,ax,ay,bx,by`: **segmentos sueltos** de cada curva; el DXF une los segmentos en polilíneas | la cota de la curva y sus extremos | CRS; las curvas salen de la rejilla `--cell`, no de puntos medidos (`curvas.md`) |
| `topo profile … --line x1,y1,x2,y2 --out perfil.csv` | CSV `distance,x,y,elevation,min_z,max_z` por estación | la cota de la celda bajo cada estación | CRS; una estación sin dato lleva los tres campos **vacíos** (no `0`, no `NaN`) |

Cada orden imprime además un JSON con su informe. Guárdalo con el archivo: dice lo que el
archivo no dice (`interpolated`, `filled_measured`, `truncated`, `ground_points`…).

## 2. GeoTIFF de `topo raster` → `malla` de `redes.topografia/1`

Redes no lee GeoTIFF de elevación: tú lo conviertes a `malla` (`topografia.md` §3.4).

### 2.1 Georreferencia y NoData

- `e_centro_noroeste = tiepoint_x + celda / 2` y `n_centro_noroeste = tiepoint_y − celda / 2`: el
  *tiepoint* de MAMUT Topo es la esquina (su `ElevationRaster::north_west`), y sin
  `GTRasterTypeGeoKey` GDAL también lo lee como esquina (*PixelIsArea*). No hay que mirar 1025.
- **NoData es `NaN`** y no hay `GDAL_NODATA`: rasterio da `src.nodata = None` y la celda vacía
  vale `nan`. JSON no admite `NaN`: elige un `sin_dato` que no aparezca en la rejilla (`-32767`)
  y escríbelo en cada celda `NaN`. Nunca `0` ni la cota vecina.
- Float32: a 2 000–4 000 m de cota el paso de representación es 0,24 mm. No des cotas de la
  rejilla con más decimales que eso.
- `--method min` (el de omisión) da el punto **más bajo** de la celda entre los que pasan el
  filtro. Sin `--class 2` entran todos los puntos: bajo un árbol sin suelo medido, la celda es la
  copa. Pide la rejilla de un almacén clasificado y con `--class 2`, o dile al usuario qué es.

### 2.2 Celdas rellenadas por IDW: marcarlas, nunca tomarlas como medidas

`--fill-idw <radio>` rellena las celdas vacías interpolando por distancia inversa desde las que
tienen dato (radio en celdas, potencia `--fill-power`, 2 por omisión). **El GeoTIFF no distingue
la celda medida de la interpolada**: solo el informe JSON cuenta cuántas (`interpolated`) y da
la media de lo medido aparte (`filled_measured`, `mean_z_measured`).

Por eso:

1. **Pide la rejilla sin `--fill-idw`.** Es la buena: lo que no se midió queda `NaN` →
   `sin_dato`, y Redes deja sin cota los triángulos que lo tocan (no inventa terreno).
2. Si solo hay la rellena, pide o genera también la **misma** sin relleno (mismo almacén,
   `--cell`, `--method`, `--class`, `--clip`). Toda celda que es `NaN` en la sin relleno va como
   `sin_dato` en la `malla`, aunque la rellena tenga un número. Comprueba que cuentas tantas como
   `interpolated` del informe; si no cuadra, no son la misma rejilla: para y pregunta.
3. Si no hay forma de saber qué celdas se rellenaron (solo el `.tif` relleno, sin informe ni la
   rejilla sin relleno), **no lo importes como levantamiento**: díselo al usuario. Un hueco
   rellenado que entra como dato es una cota inventada con aspecto de medida.

En `malla.fuente` di de dónde sale y cómo, con la orden: `MAMUT Topo 0.1.0, topo raster --cell 1
--method min --class 2, sin relleno IDW (raster_suelo.tif)`; si marcaste celdas, añade
`N celdas rellenadas por IDW marcadas sin_dato`.

## 3. LAS de `topo classify` o `topo export-las` → `importar topografia --archivo x.las`

Redes lee el LAS directamente (`topografia.md` §3.5): no lo pases a `redes.topografia/1`.

### 3.1 Lo que cambia con un LAS de MAMUT Topo

- **Sin CRS**: siempre `--crs` (§4). Sin datum vertical: `--datum-vertical` si el usuario lo sabe;
  si no, entra `no_declarado` y Redes avisa.
- **`.laz`**: Redes no lo descomprime (`E_LAS_LAZ`). Pide `export-las` con salida `.las`.
- **`truncated: true`** en el informe de `classify` o `export-las`: el archivo no tiene toda la
  nube (tope `--max`). Dilo al usuario antes de importar; un terreno a medias deja huecos.
- **Clases**: Redes toma la 2 por omisión (`--clases 2`), que es la de suelo de `classify`. No
  añadas la 6 ni la 0: la 6 es «sobre el suelo», no edificio; la 0 es «sin suelo en su celda».
  Muestra el `por_clase` de un `--dry-run` al usuario.

### 3.2 La clasificación automática, declarada en `fuentes`

El LAS de `classify` no lleva ninguna marca de que la clase la puso un filtro automático; solo
su cabecera dice `MAMUT Topo 0.1.0`, y eso es lo que Redes copia en `fuentes[].app`
(`LAS 1.4 (MAMUT Topo 0.1.0)`). Para que `fuentes` lo diga:

- Nombra el archivo y la superficie por lo que son: `fuentes[].archivo` y `fuentes[].superficie`
  los guardan tal cual. Por ejemplo `--archivo suelo_clasificacion_automatica_topo.las
  --superficie suelo-clasificacion-automatica`.
- En tu informe al usuario di la orden y sus parámetros (`topo classify --cell 1 --dh 0,5
  --slope 0,65 --max-window 20`), los conteos (`ground_points`, `non_ground_points`,
  `unclassified_points`) y la `coverage`, y que la clase 2 es automática: no la revisó nadie.
- Si el usuario va a aprobar sobre ese terreno, propón que revise la clasificación (o que el
  productor entregue la nube clasificada) como en `topografia.md` §3.5 paso 4. No reclasifiques
  tú.

Ejemplo de lo que da el `--dry-run` (algunos campos de `topografia.las` del sobre; cifras
ilustrativas):

```json
"topografia": {
  "las": {
    "version": "1.4",
    "formato_puntos": 0,
    "software": "MAMUT Topo 0.1.0",
    "puntos_archivo": 412880,
    "por_clase": [
      {"clase": 0, "nombre": "nunca clasificado", "puntos": 1210, "conservada": false},
      {"clase": 2, "nombre": "suelo", "puntos": 365402, "conservada": true},
      {"clase": 6, "nombre": "edificación", "puntos": 46268, "conservada": false}
    ],
    "clases_pedidas": [2],
    "conservados": 365402,
    "crs_origen": "--crs",
    "datum_vertical_origen": "no declarado"
  }
}
```

Lee el nombre de la clase 6 como el estándar ASPRS lo da, no como lo que hay: en esta nube son
todos los puntos sobre el suelo.

## 4. El CRS: de la entrega original

MAMUT Topo no adivina el CRS y sus exportaciones no lo escriben. Búscalo, en este orden:

1. El **LAS de origen** que se importó al almacén: su informe de `topo import-las` dice
   `source_has_crs_wkt`. Si es `true`, un `redes -p <proyecto> --dry-run importar topografia
   --archivo <origen>.las` te da `crs_origen` sin importar nada.
2. Si el almacén pasó por `topo transform --from A --to B`, el CRS de sus salidas es el **B**.
3. Si el origen era un CSV (`topo import-csv` lo guarda sin CRS), el CRS es el del levantamiento:
   pregúntalo (`crs.md` §4).

Ninguno de los tres: pregunta. Nunca lo deduzcas de que las coordenadas «parecen UTM 17S».

## 5. CSV de perfiles y curvas

- **Perfil** (`distance,x,y,elevation,min_z,max_z`): sirve para comparar, no para hacer terreno.
  Si se usa como puntos, solo las estaciones con `elevation`; la vacía no entra (no es `0`).
  `elevation` sale de la rejilla `--cell` con `--method`, no de un punto medido.
- **Curvas** (`elevation,ax,ay,bx,by`): segmentos sueltos, con extremos repetidos entre segmentos
  vecinos. Para entrar como curvas, une los segmentos de cada cota (o usa el DXF de
  `--dxf`, que ya trae polilíneas) y sigue `curvas.md`. Son curvas de una rejilla: si también
  tienes la nube, la nube es mejor terreno.

## 6. Qué preguntar (en un mensaje, con tu propuesta)

- CRS y datum vertical (§4), siempre: MAMUT Topo no los escribe.
- Si la rejilla tiene relleno IDW y no hay cómo marcarlo (§2.2 paso 3).
- Si el LAS de `classify` se aprueba tal cual o se revisa la clasificación (§3.2).
- Si el informe dice `truncated: true`.
