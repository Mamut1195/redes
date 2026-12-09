# Sistemas de coordenadas: reconocer el CRS de una entrega y preguntarlo (F21-10, D25)

Redes reproyecta al CRS del proyecto **una sola vez, al importar**, con la transformación de datum
que publica EPSG. Tú no conviertes coordenadas: copias las del origen tal cual y **declaras** su
CRS. Lo que no conste se pregunta al usuario; nunca se supone (ni «es WGS 84», ni «es 17S»).

## 1. Qué declarar y dónde

| Archivo | CRS | Transformación (solo PSAD56) |
|---|---|---|
| `redes.plan/1` | `proyecto.crs` | `proyecto.transformacion` |
| `redes.topografia/1` | `crs` | `transformacion` |
| DXF de Redes | lo trae (`REDES|1|CRS|` en `REDES_INFO`) | `--transformacion` |
| Cualquiera que no lo diga | `--crs` en `importar plan|topografia|dxf` | `--transformacion` |

Si el archivo lo declara y `--crs` dice otro, `E_CRS`: no se elige uno en silencio.

**Época** (RD-T10). Si la entrega dice la época de sus coordenadas (el marco SIRGAS-ECU, un informe
GNSS: «época 2016.43»), escríbela en año decimal: `proyecto.epoca` del plan, `epoca` de la
topografía, o `--epoca` en `importar plan|dxf|topografia|ortofoto`. Queda en `fuentes[].epoca`.
Si otra entrega del proyecto declara otra época, la nueva entra con `W_EPOCA_DISTINTA`: Redes no
traslada coordenadas entre épocas (la placa mueve el marco centímetros al año). Díselo al usuario;
si a la escala de la obra importa, la entrega se lleva a la misma época en origen. Si no consta,
no la escribas ni la supongas. Archivo y `--epoca` distintos, o fuera de 1900–2200 → `E_CRS`.
El DXF que exportó Redes ya la trae (`REDES|1|EPOCA|…` en `REDES_INFO`) si el proyecto tenía una
sola, y una nube LAS con WKT 2 `COORDINATEMETADATA[…,EPOCH[…]]` también: no repitas `--epoca`
salvo que sea la misma (RD-T10b).

`crs` admite:

- un **código EPSG** de la tabla (abajo): `"EPSG:24877"` o `"24877"`;
- una **cadena PROJ** para lo que no tiene código (transversas locales como TMQ): `+proj=tmerc`
  o `+proj=utm` o `+proj=longlat`, con `+datum=WGS84` o con `+ellps=…` y `+towgs84=…` copiados
  de la documentación oficial del sistema (nunca inventados);
- un **WKT 1** (el `.prj` de un Shapefile). Si trae `AUTHORITY["EPSG","…"]` se usa la tabla.

## 2. Tabla de Redes (`redes esquema` → `crs.admitidos`)

| Datum | Geográfico (grados) | Proyectados |
|---|---|---|
| WGS 84 | `4326` | UTM norte `32601`–`32660`, sur `32701`–`32760` |
| SIRGAS 2000 | `4674` | UTM `31965`–`31976` (11N–22N), `31977`–`31985` (17S–25S) |
| SIRGAS 1995 | `4170` | `31992` (UTM 17S) |
| MAGNA-SIRGAS | `4686` | orígenes `3114` Oeste Oeste, `3115` Oeste, `3116` Bogotá, `3117` Este Central, `3118` Este |
| MAGNA-SIRGAS 2018 | `20046` | `9377` Origen-Nacional (CTM12), `11114`–`11118` (los cinco orígenes) |
| PSAD56 | `4248` | UTM `24817`–`24821` (17N–21N), `24877`–`24882` (17S–22S) |

Los datums SIRGAS y MAGNA llegan a WGS 84 por las transformaciones nulas de EPSG (exactitud 1 m;
SIRGAS 1995, 2 m): no hay que declarar nada. **SIRGAS-ECU** (el marco del IGM Ecuador) no tiene
código EPSG propio: si la entrega dice «SIRGAS-ECU UTM 17S», confirma con el usuario si se declara
como SIRGAS 2000 (`31977`) **antes** de declararlo y anótalo en el informe (decisión del usuario,
D25). Lo mismo vale para el CRS del proyecto: `redes proyecto nuevo` exige `--crs` y nunca supone uno.

**Área de uso (RD-T4, D37).** Al importar un plan, una topografía o una ortofoto declarados en una
zona UTM de la tabla, Redes comprueba que las coordenadas caen en el área de uso que EPSG publica
para esa zona (su franja de 6° y su hemisferio, hasta 84°N u 80°S), con una zona vecina (6°) de
margen al oeste, al este y al otro lado del ecuador: Ecuador continental se dibuja entero en 17S
aunque el oriente cae en la franja de 18S y el norte pasa del ecuador. Fuera de eso →
`E_CRS_FUERA_DE_AREA`: son números de otra zona, del otro hemisferio (17N declarada como 17S) u
otro sistema (TMQ, un origen MAGNA-SIRGAS). No cambies la zona para que entre: pregunta cuál es.
Los orígenes MAGNA-SIRGAS, los geográficos, las cadenas PROJ y los WKT no tienen área en Redes.

## 3. PSAD56 exige transformación

EPSG publica varias PSAD56 → WGS 84 con resultados que difieren en metros. El usuario (o la
documentación de la entrega) elige; tú la escribes en `transformacion`:

| Código | Autoridad | Exactitud | Área |
|---|---|---|---|
| `EPSG:3990` | IGM Ecuador, 7 parámetros | 5 m | Ecuador continental |
| `EPSG:3971` | IGM Ecuador (a SIRGAS 1995), 7 parámetros | 5 m | Ecuador continental |
| `EPSG:1206` | DMA, 3 parámetros | 7 m | Ecuador continental |
| `EPSG:1208` | DMA, 3 parámetros | 16 m | Perú |
| `EPSG:1205` | DMA, 3 parámetros | 26 m | Colombia |
| `EPSG:1201` | DMA, media sudamericana | 42 m | varios países |

Sin `transformacion`, `E_CRS` lista estas opciones. Pregunta: «¿Con qué parámetros se pasó este
PSAD56 a WGS 84 en el proyecto? En Ecuador el IGM publica EPSG:3990».

## 4. Cómo reconocer el CRS de una entrega

1. **Lo que el archivo dice**: `.prj` del Shapefile, `"crs"` de un GeoJSON antiguo,
   `<CoordinateSystem epsgCode=…>` de LandXML, *Drawing Settings* de Civil 3D, `[COORDINATES]`
   con `Units` de SWMM/EPANET, la carátula del plano («Sistema de referencia: …»).
2. **Las magnitudes** (solo para dudar, nunca para decidir):
   - |E| ≤ 180 y |N| ≤ 90 → grados. Declara el geográfico (`EPSG:4326`, `4674`, `4686`, `4248`):
     `e` = longitud, `n` = latitud, en grados decimales.
   - E de 166 000 a 834 000 y N cerca de 10 000 000 (sur) o de 0 a 1 500 000 (norte) → UTM. La
     zona no se deduce de los números: pregúntala.
   - E y N cerca de 1 000 000 → un origen MAGNA-SIRGAS (Colombia). E ≈ 5 000 000 y
     N ≈ 2 000 000 → Origen-Nacional (`9377`).
   - E ≈ 500 000 y N ≈ 10 000 000 en Quito con valores que no casan con 17S → posible **TMQ**.
3. **El datum**: «PSAD56», «Provisional Sudamericano 1956», «La Canoa» → PSAD56. «SIRGAS»,
   «MAGNA», «WGS 84», «ITRF» → familia WGS 84. Planos y catastros anteriores a ~2010 en
   Ecuador suelen estar en PSAD56: **pregunta** siempre que la fecha o el plano lo sugieran.

Si después de esto el CRS o el datum no constan, **para y pregunta**. Redes da `E_CRS` antes que
dejar la red a 300 m de su sitio.

## 5. TMQ y otras transversas locales

TMQ (Transversa de Mercator de Quito) no está en EPSG. Pide al usuario la definición oficial del
municipio (meridiano central, factor de escala, falso este y norte, elipsoide y datum) y escríbela
como cadena PROJ, por ejemplo:

```
+proj=tmerc +lat_0=0 +lon_0=-78.5 +k=1.0004584 +x_0=500000 +y_0=10000000 +datum=WGS84 +units=m
```

Esos números son los que se citan habitualmente para TMQ sobre WGS 84, pero **no están verificados**
contra una fuente oficial (EMAAP-Q o IGM; ticket F21-10b). Decisión del usuario (D25, 02/12): TMQ
entra **solo** como cadena PROJ o WKT **completa que da el usuario**; no la escribas tú con estos
números. Pídela, cópiala tal cual y anota en el informe de qué documento sale. Una variante sobre PSAD56 lleva
`+ellps=intl +towgs84=…` con los parámetros publicados, nunca supuestos.

## 6. Qué devuelve Redes

`importar` dice en `reproyeccion` qué hizo («EPSG:24877 (PSAD56 / UTM zone 17S) → EPSG:32717
(WGS 84 / UTM zone 17S) con EPSG:3990 PSAD56 a WGS 84 (14) (IGM Ecuador, Helmert de 7 parámetros,
exactitud 5 m)») y lo guarda en `fuentes` del proyecto. Las cotas no cambian: el datum vertical
va aparte (`datum_vertical`, E_DATUM). Un proyecto vacío adopta el CRS proyectado de la primera
entrega; una entrega en grados no se adopta (el proyecto trabaja en metros).

Un `E_CRS` dice siempre qué falta: CRS ausente o fuera de la tabla, coordenadas que no casan con
el CRS declarado, PSAD56 sin transformación, una transformación que sobra, o archivo y `--crs`
distintos.
