# Ortofoto sobre el terreno (F21-03)

La ortofoto es **solo para ver**: Redes la dibuja sobre el terreno en 3D y en planta. No cambia
cotas, perfil, `validar`, cantidades ni salidas, y no va al DXF. Entra tal como la entregó quien
la hizo; el agente no la georreferencia a ojo ni la ajusta a la red.

## 1. Qué entra

| Entrega | Cómo la reconoce Redes | Qué hace el agente |
|---|---|---|
| PNG o JPEG + world file (`.pgw`, `.jgw`, `.wld`, `.pngw`, `.jpgw`) | El world file junto a la imagen, con el mismo nombre | Pasa `--crs` (el world file no dice el CRS) |
| TIFF + `.tfw` | Igual que la anterior | Pasa `--crs` |
| GeoTIFF (RGB o RGBA de 8 o 16 bits, o YCbCr de 8 bits con compresión JPEG) | Sus etiquetas `ModelPixelScale` + `ModelTiepoint` o `ModelTransformation`, y su CRS si trae un EPSG en `GeoKeyDirectory` | Nada más; si el CRS es «definido por el usuario», pasa `--crs`. Los 16 bits se llevan a 8 a escala completa, sin estirar: si la imagen usa solo 12 bits se verá oscura; entonces conviértela con `-scale` (§3) |
| ECW, JPEG 2000, MrSID, TIFF en paleta u otro YCbCr, mosaicos (`.vrt`) | No entran | Convierte con GDAL (§3) |

El **world file** son seis números, uno por línea: A (tamaño del píxel en X), D, B (giros), E
(tamaño en Y, negativo), C y F (centro del píxel superior izquierdo). Si `A·E − B·D = 0` o no
son seis, Redes responde `E_ORTOFOTO_GEORREF`.

El `.prj` o el `.aux.xml` que acompañan a veces a la imagen **no** se leen: léelos tú para saber
el CRS y pásalo con `--crs` (EPSG de la tabla, cadena PROJ o WKT; `references/crs.md`).

Entregas reales por hojas (probado con hojas oficiales de 0,30 m/px, docs/21 §4.28):

- **El CRS cambia de hoja a hoja.** En la misma entrega unas hojas traen `EPSG:32717` en sus
  etiquetas y otras «definido por el usuario» con SIRGAS 2000: mira cada hoja. Con EPSG en las
  etiquetas **no** pases `--crs` aunque el proyecto esté en otro (si difiere, `E_CRS`: es lo
  correcto); Redes la lleva al CRS del proyecto. Entre WGS 84 y SIRGAS 2000 la transformación es
  la nula de EPSG (exactitud 1 m): la foto cae en su sitio.
- **Cuatro bandas no son RGBA.** Un TIFF de 4 muestras con `ExtraSamples = 0` (sin especificar)
  suele ser RGB + infrarrojo: Redes toma solo RGB (la cuarta no es transparencia). Solo
  `ExtraSamples` 1 o 2 es alfa.
- **Borde sin imagen.** Si el GeoTIFF trae la etiqueta `GDAL_NODATA` (`gdalinfo` la muestra como
  `NoData Value=0`), Redes deja transparentes los píxeles cuyas bandas de color valen todas ese
  valor (RD-T7): el sobre dice el valor (`sin_dato`) y cuántos (`px_sin_dato`). Sin la etiqueta,
  un borde negro se ve negro: si la hoja tiene borde y no la trae, ponla en origen
  (`gdal_edit -a_nodata 0 hoja.tif`) o pide la hoja con máscara; nunca la supongas.
- **Varias hojas en una foto.** Redes guarda **una** ortofoto por proyecto: importar otra la
  reemplaza (`reemplaza` en el sobre). Para una obra que cruza hojas, une las hojas fuera en una
  sola imagen (§3, `gdalbuildvrt`). Sin GDAL, si las hojas caen en la misma rejilla de píxeles (el
  origen de cada una difiere un múltiplo exacto del píxel) se pueden pegar sin remuestrear con
  Python (numpy + Pillow) en un TIFF RGBA con su `.tfw`, transparente donde ninguna hoja cubre.
  Declara con `--crs` el CRS de las hojas (si mezclan WGS 84 y SIRGAS 2000, dilo al usuario).
  Cuatro hojas de 7 700 px son 238 M píxeles: entran, pero la importación pasa de 2 GB de RAM
  (F21-03b).

## 2. Preguntar antes de importar

- **El CRS.** Si la entrega no lo dice (ni GeoTIFF con EPSG, ni `.prj`, ni el informe del vuelo),
  pregunta a quien la hizo. Nunca lo supongas por el sitio ni por las coordenadas (D25): Redes
  responde `E_CRS`. Si el GeoTIFF declara uno y `--crs` otro, también `E_CRS`.
- **La georreferencia.** Una imagen sin world file ni etiquetas no se coloca: pide el world file
  o el original georreferenciado. No lo escribas a partir de puntos «que parecen» coincidir.
- **El tamaño.** Hasta 600 millones de píxeles (≈ 24 500 × 24 500) entran de una vez. Para más,
  pide la hoja que cubre la obra o bájale la resolución (§3).

## 3. Convertir con GDAL (fuera de la app)

```
# ECW/JP2/MrSID, o 16 bits con pocos bits útiles → PNG de 8 bits con su world file
gdal_translate -of PNG -ot Byte -scale -co WORLDFILE=YES entrada.ecw ortofoto.png

# Solo la zona de la obra (en el CRS de la imagen)
gdal_translate -projwin <oeste> <norte> <este> <sur> -co WORLDFILE=YES entrada.tif recorte.png

# Bajar la resolución (p. ej. a 0,25 m/px)
gdal_translate -tr 0.25 0.25 -co WORLDFILE=YES entrada.tif ortofoto.png

# Mosaico de hojas → una imagen
gdalbuildvrt mosaico.vrt hoja_*.tif && gdal_translate -co WORLDFILE=YES mosaico.vrt ortofoto.png
```

No reproyectes tú con `gdalwarp` salvo que lo pida el usuario: Redes ya la lleva al CRS del
proyecto (si viene en otro, o girada, la remuestrea con una rejilla de control reproyectada cada
16 px e informa el error, normalmente centésimas de píxel). Si la reproyección no la mueve ni 0,01 px
(una hoja en WGS 84 / UTM 17S sobre un proyecto en SIRGAS 2000 / UTM 17S), entra sin
remuestrear y `remuestreo` dice «ninguno»: no la conviertas tú a 31977 antes.

## 4. Importar

```
redes -p proyecto.redes --dry-run importar ortofoto ortofoto.png --crs EPSG:32717
redes -p proyecto.redes importar ortofoto ortofoto.png --crs EPSG:32717
redes -p proyecto.redes importar ortofoto vuelo.tif            # GeoTIFF con EPSG
redes -p proyecto.redes importar ortofoto foto.jpg --world foto.txt --crs EPSG:24877 --transformacion EPSG:3990
```

El sobre (`data.ortofoto`) dice tamaño entregado y colocado, m/px, extensión en el CRS del
proyecto, reproyección y remuestreo, niveles y teselas del archivo `<nombre>.<hash>.redes-ortofoto`
que queda junto al `.redes`, cobertura del terreno y puntos de la red fuera. Avisos:

| Código | Qué significa | Qué hacer |
|---|---|---|
| `W_ORTOFOTO_NO_CUBRE_TERRENO` | Parte del terreno queda sin foto (se ve con el color del terreno) | Nada, o pedir la hoja que falta |
| `W_ORTOFOTO_NO_CUBRE_RED` | Nodos o vértices de tramos fuera de la foto o donde es transparente | Comprobar que el CRS es el correcto; si lo es, avisar al usuario |
| `W_ORTOFOTO_SIN_TERRENO` | El proyecto no tiene terreno: la foto no se ve hasta importar la topografía | Importar la topografía |

Si la red cae entera fuera de la foto, casi siempre el CRS declarado no es el de la imagen:
**pregunta**, no pruebes CRS hasta que «cuadre».

Volver a importar reemplaza la ortofoto (`reemplaza` dice cuál). Si el archivo de teselas falta o
está dañado, el proyecto abre sin foto (`proyecto info` → `ortofoto.problema`) y se vuelve a
importar.

## 5. En la app

Panel Terreno → «Ortofoto»: sí/no, opacidad y «Sola» o «Con sombreado» (el relieve del terreno
sobre la foto). La leyenda dice fuente, m/px y CRS. Capturas: `--ortofoto si|no`,
`--ortofoto-opacidad 0..1`, `--ortofoto-sombreado si|no`.
