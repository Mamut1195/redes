# Topografía del demo de la cadena completa

`guamote-glo30.topografia.json` es el terreno de `redes proyecto cadena` (F17-09): un recorte del
modelo digital de elevación **Copernicus GLO-30** de 3,6 × 2,1 km junto a Guamote (Chimborazo,
Ecuador), en el contrato `redes.topografia/1` con una `malla` de 120 × 70 celdas de 30 m.

- CRS: `EPSG:32717` (WGS 84 / UTM 17S). Celdas con centro de E 755 115 a 758 685 y de N 9 785 415
  a 9 787 485.
- Datum vertical: `egm2008` (alturas ortométricas del geoide EGM2008, las de Copernicus).
- Origen: tesela `Copernicus_DSM_COG_10_S02_00_W079_00_DEM` del conjunto público GLO-30
  (`s3://copernicus-dem-30m`, https://registry.opendata.aws/copernicus-dem), consultado el
  28/11/2026.
- Conversión: ventana de la tesela (EPSG:4326) reproyectada a EPSG:32717 con remuestreo bilineal
  a celdas de 30 m y cotas redondeadas al centímetro, como indica
  `skills/redes-ingesta/references/topografia.md` §3.4. Sin quiebres, contorno ni huecos: es solo
  la rejilla. Detalle en `docs/familias/F17-09-ejemplo-real.md`.

Se importa como cualquier topografía:

```powershell
redes -p out\prueba.redes importar topografia --archivo demo\topografia\guamote-glo30.topografia.json
```

La red del demo es inventada; el terreno es real. Es un modelo digital de **superficie**
(incluye edificios y vegetación), no de terreno desnudo.

## Licencia y atribución

Los datos están bajo la *Licence for Copernicus DEM instance COP-DEM-GLO-30-F Global 30m Full,
Free & Open* (licencia de uso de Copernicus WorldDEM-30). El archivo es una adaptación
(reproyección, remuestreo y recorte), así que lleva el aviso del artículo 6 (b):

> produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH
> 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved

Y, según el artículo 6 (c):

> The organisations in charge of the Copernicus programme by law or by delegation do not incur
> any liability for any use of the Copernicus WorldDEM-30

Redes no está avalado por los responsables del programa Copernicus ni por el proveedor de los
datos. Quien redistribuya este archivo, modificado o no, queda sujeto a las mismas obligaciones
(artículo 6 (e)).
