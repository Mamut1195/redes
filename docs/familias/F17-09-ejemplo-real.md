# F17-09 — El ejemplo sobre topografía real (MAM-1152) y el origen al importar (MAM-1176)

`redes proyecto cadena` ya no se apoya en una ladera de fórmula: su terreno es un recorte del MDT
**Copernicus GLO-30** junto a Guamote (Chimborazo, Ecuador), que entra por el mismo contrato
`redes.topografia/1` que usaría un agente con la skill (D5, D18, D23). La red del demo se
recolocó sobre ese relieve y cada cota se deriva del TIN en la planta de cada objeto. Decisiones
de origen: D17 (datos de diseño con procedencia), D18 (topografía por contrato), D4 (sin
hidráulica).

Estado: **hecho, pendiente de que el usuario apruebe las capturas** de `out/f17-09/`.

## 1. La zona

| | |
|---|---|
| Lugar | Ladera oriental del valle del río Guamote, al este de Guamote (cantón Guamote, Chimborazo) |
| Recorte | E 755 100–758 700, N 9 785 400–9 787 500 (EPSG:32717, UTM 17S): 3,6 × 2,1 km |
| Geográficas | 78,707° O – 78,674° O, 1,940° S – 1,921° S; centro 78,691° O, 1,930° S |
| Cotas | 2 980 m (río) a 3 518 m (lomas del este), EGM2008 |
| Rejilla | 120 columnas × 70 filas de 30 m = 8 400 nodos; 68 kB |

Por qué aquí: el origen del demo anterior (E 760 000, N 9 795 000) cae en la misma tesela de
Copernicus, y a 9 km al suroeste está todo lo que pide el ticket en 3 km:

- una **quebrada encajada** que baja del este (de 3 450 m a 3 060 m en 1,4 km, ~21 %): la captación;
- una **ladera** y, al pie, un **escalón suave** entre dos quebradas (3 085–3 100 m, ~6 %): la planta;
- una **llanura poblada** de pendiente suave hacia el río (3 015–3 045 m): el pueblo, la red de
  distribución y el colector;
- una **terraza** sobre el **río Guamote** (3 010–3 020 m sobre el cauce a ~2 990 m): la PTAR y la
  descarga.

No hay cruce de río: el pueblo y la terraza de la PTAR están en la misma margen. Cruzarlo con el
alcantarillado obligaba a un sifón (sube y baja, contra «la gravedad baja») o a un puente que el
demo no tiene; se deja para un demo con obra de cruce.

## 2. Fuente, licencia y atribución

- Conjunto: Copernicus DEM GLO-30 Public, tesela `Copernicus_DSM_COG_10_S02_00_W079_00_DEM`
  (bucket público `s3://copernicus-dem-30m`, https://registry.opendata.aws/copernicus-dem),
  consultado el 28/11/2026. El nombre de la tesela es su esquina suroeste (2°S, 79°O).
- Alturas: ortométricas EGM2008 → `datum_vertical: egm2008` en el archivo y en el proyecto (F17-12).
- Es un modelo de **superficie** (DSM): incluye techos y árboles; en el pueblo puede haber
  algún metro de más.
- Licencia: *Licence for Copernicus DEM instance COP-DEM-GLO-30-F Global 30m Full, Free & Open*.
  Permite reproducir, distribuir y adaptar (art. 4). Como el recorte es una adaptación, lleva el
  aviso del art. 6 (b) y la exención del art. 6 (c), tal cual:

  > produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space
  > GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved

  > The organisations in charge of the Copernicus programme by law or by delegation do not incur
  > any liability for any use of the Copernicus WorldDEM-30

  Están en `demo/topografia/LEEME.md` (que viaja en el paquete portable con el JSON) y el primero
  también en `malla.fuente` del propio archivo.

## 3. Cómo se convirtió (lo que haría un agente con la skill)

Sin programa nuevo en el producto: un script desechable en `out/f17-09/scripts/` (no versionado)
hizo lo que dice `skills/redes-ingesta/references/topografia.md` §3.4, con Python y `rasterio`
(no había GDAL de línea de órdenes):

1. Leer solo la ventana necesaria de la tesela COG por HTTP (`/vsicurl/…`), en grados WGS 84.
2. Reproyectar a EPSG:32717 con remuestreo bilineal sobre una rejilla de 30 m alineada a metros
   redondos (`from_origin(755100, 9787500, 30, 30)`), así que el centro de la celda noroeste es
   (755 115, 9 787 485).
3. Comprobar que no hay NoData (la tesela no lo declara; el recorte cae entero dentro) y declarar
   igualmente `sin_dato: -32767`.
4. Redondear al centímetro y escribir `redes.topografia/1` con `malla` (una fila por línea),
   sin `puntos`, sin quiebres y sin contorno.
5. Validar con el binario: `redes -p out\prueba.redes importar topografia --archivo …`.

Se eligió **no** derivar líneas de quiebre del fondo de la quebrada: serían las mismas cotas del
MDT (no añaden medida) y la regla de mezcla de la app quita los nodos de la malla a menos de una
celda de un quiebre, así que la quebrada quedaría más suave, no más fiel. La referencia de la
skill lo dice ahora, junto con el resto de lo aprendido (ventana COG, alineación, redondeo,
atribución).

El demo no copia el terreno a mano: `demo_cadena::cadena()` incluye el JSON y lo pasa por
`survey::survey_terrain`, el mismo camino que `redes importar topografia` (validación, TIN
restringido y datum).

## 4. Cómo se tendió la red

Ninguna cota del demo se escribe a mano: cada objeto tiene su planta (E, N) y su **altura sobre
el terreno**; la cota de terreno sale del TIN en ese punto, la tapa o coronación es terreno +
altura, y las demás cotas del objeto (fondo, umbral, cresta, agua…) se dan **respecto de la
tapa**, con los mismos desniveles que tenía el demo anterior. Todo se redondea al cm. Son datos
de demostración (los espesores, materiales y datos de receta siguen con la fuente
`demo: dato de ejemplo, no de un diseño`); el proyecto lleva dos fuentes: el plan del demo y la
topografía Copernicus.

| Tramo | Dónde | Cómo |
|---|---|---|
| Captación (BC-001, RJ-001, DZ-001, CA-001) | en la quebrada, a ~3 227 m | el barraje en el fondo del cauce con la cresta 1,4 m sobre él; reja, desarenador y cámara de carga en la margen sur, cada uno más bajo que el anterior |
| Conducción (TB-003…TB-006, VL-001, VL-002, CA-002) | por la margen sur de la quebrada, 760 m hasta la planta | tubería enterrada que sigue el terreno: un vértice cada ≤ 15 m a 1,2 m bajo la rasante; cámara rompe-presión a ~3 151 m |
| PTAP (AF-001 … TQ-001, casetas, lecho) | escalón entre las dos quebradas, a ~3 090–3 100 m | las unidades en fila hacia el oeste, aguas abajo, 0,3 m sobre su terreno; cada tubo baja de una a la siguiente |
| Reservorio (TQ-002) | ladera sobre el pueblo, ~3 082 m | apoyado en el terreno, 4 m de alto; 40–60 m sobre el pueblo |
| Distribución (TB-101…112, VL-101…112, PZ-201…212) | llanura del pueblo, 3 manzanas × 4, cada 120 m | serpentín enterrado desde el reservorio; cada válvula en la calle y su pozo 8 m al sur, fuera del eje del tubo |
| Colector (PZ-301…306, CL-302…306) | calle norte–sur del pueblo, cada 110 m | soleras a 1,55 m bajo la tapa; el terreno baja de 3 032 a 3 021 m, pendientes de ~1–3 % |
| PTAR (RJ-002 … LG-001) | terraza del río, ~3 014–3 018 m | en fila hacia el oeste, 0,3 m sobre su terreno |
| Descarga (CL-312, CR-001) | del lagunaje al río, 210 m | emisario por gravedad hasta el cauce (~2 990 m) |

Verificado con pruebas (`demo_cadena::tests`): todo objeto y todo vértice cae dentro del
terreno, la cota de terreno de cada objeto es la del TIN (±5 mm) y su tapa está entre 0 y 4 m
sobre ella; los tramos de gravedad (alcantarillado, agua cruda y aducción rectos) bajan de
`desde` a `hasta`; las tuberías enterradas van a 1,2 m bajo la rasante en todo su recorrido.
`redes validar` se usó para buscar discrepancias geométricas gruesas (§5).

## 5. Cifras

Medido con los binarios release (D23), Windows 11, 28/11/2026.

| Medida | Valor |
|---|---:|
| Recorte `redes.topografia/1` | 120 × 70 = 8 400 nodos, 68 kB |
| TIN al importar | 8 400 vértices, 16 422 triángulos |
| `redes importar topografia` en un proyecto vacío (proceso entero) | 41 ms; `origin` = (756 900, 9 786 450) |
| `redes proyecto cadena` | 90 objetos (54 nodos, 36 tramos), 4 396,9 m de red, 31 familias |
| Desnivel bocatoma → descarga | 3 227,3 m → 2 990,2 m |
| `demo/cadena-completa.redes` | 1,7 MB (`redes.project/4`, con el TIN) |
| `redes biblioteca hornear`, las 22 recetas de `tools/blender` | 80 de 81 objetos con pieza (VL-112, final de línea sin marco de puertos, como antes); ~2 s por receta |
| `redes validar` | sin contrapendientes, pendientes fuera de rango ni separaciones agua–alcantarillado; 18 avisos de recubrimiento (§6) y los 12 pozos PZ-2xx sin tramo de siempre |

Perfiles (`redes perfil`): colector PZ-301 → CR-001, 1 179 m, soleras de 3 030,58 a la descarga
(`out/f17-09/perfil-colector.svg`, ×5); conducción CA-001 → AF-001 por TB-003…TB-006, 766 m,
de 3 220,0 a 3 099,4 (`out/f17-09/perfil-conduccion.svg`, ×2).

## 6. Lo que queda bajo el terreno

F21-09 pondrá los recortes de excavación; aquí no se implementa. Con `--gpu3d` (el pase con
profundidad) el terreno tapa, por diseño del demo:

- **Toda la tubería enterrada**: conducción, aducción y distribución a 1,2 m bajo la rasante;
  colector a 1,55 m. En el pintor (sin `--gpu3d`) se ven como líneas.
- **Las válvulas** (VL-001, VL-002, VL-101…112): se apoyan en la solera de su tubo.
- **Los fustes de los 18 pozos**: solo asoma la tapa (5 cm).
- **Los cuerpos de las obras y unidades**: su coronación queda 0,3 m sobre el terreno y el resto
  (1,5–4,6 m) bajo él; la laguna LG-001 y la descarga apenas asoman.
- **En ladera**, la esquina alta de algunas obras queda bajo el terreno del TIN de 30 m: LS-001
  ~1,1 m, LG-001 ~1,0 m, CA-002 ~0,3 m, SD-001 ~0,3 m, DZ-001 ~0,2 m, VL-002 ~0,45 m (estimado
  con las esquinas de su planta).

Y `redes validar` avisa de recubrimiento corto en los tramos que salen o llegan a una obra por
encima del terreno: TB-013 entra por arriba al reservorio (−3,8 m), TB-001 sale de la toma sobre el
cauce, los tubos entre unidades de PTAP y PTAR y el emisario CL-312 que acaba en el río. Es la
geometría del demo (las obras y sus niveles), no se corrige la regla.

## 7. MAM-1176: origen al importar en un proyecto vacío

`importar plan`, `importar dxf` e `importar topografia` en un proyecto **vacío** (sin objetos ni
terreno) ponen `origin` en el centro de lo importado (`Project::center_origin`, el centro de
`Project::bbox`). Antes quedaba en (0, 0) y la vista restaba un origen nulo: magnitudes UTM en
`f32`, lo que la regla del origen `f64` de CLAUDE.md prohíbe (docs/15). Una importación en un
proyecto que ya tiene algo no mueve el origen (lo ya revisado no se desplaza). Pruebas:
`a_plan_into_an_empty_project_centres_its_origin`, `a_second_import_keeps_the_origin_the_project_already_has`
(`tests/ingesta.rs`), `the_copernicus_crop_enters_as_a_grid_and_centres_an_empty_project` y
`a_survey_into_a_project_with_a_network_keeps_its_origin` (`tests/topografia.rs`); mutación
`origen-sin-centrar`.

## 8. Capturas

En `out/f17-09/` (CPU y `--gpu3d`, 2560 × 1600), con la cadena horneada por la CLI release:

| Escena | Archivos |
|---|---|
| Iso de toda la cadena sobre el terreno | `iso-cpu.png`, `iso-gpu3d.png` |
| Planta | `planta-cpu.png`, `planta-gpu3d.png` |
| Captación en la quebrada | `captacion-cpu.png`, `captacion-gpu3d.png` |
| PTAP | `ptap-cpu.png`, `ptap-gpu3d.png` |
| PTAR | `ptar-cpu.png`, `ptar-gpu3d.png` |
| Pueblo (distribución y colector) | `detalle-cpu.png`, `detalle-gpu3d.png`, `pozos-cpu.png`, `pozos-gpu3d.png` |
| Perfiles | `perfil-colector.svg`, `perfil-conduccion.svg` |

Las escenas `ptap`, `ptar` y `detalle` tenían el objetivo fijo del demo anterior; ahora encuadran
los objetos de su familia (como `captacion`), así siguen al demo sobre cualquier terreno.

Para rehacerlas:

```powershell
target\release\redes.exe proyecto cadena --salida out\f17-09\cadena.redes
# una vez por receta de tools/blender (pozo primero, tubería al final)
target\release\redes.exe -p out\f17-09\cadena.redes biblioteca hornear --receta tools/blender/build_manhole.receta.json --sin-blend
$env:REDES_PROJECT = "out\f17-09\cadena.redes"
target\release\redes-app.exe --snap out\f17-09\iso-gpu3d.png --scene iso --gpu3d
```

## 9. Para el usuario

1. **Aprobar las capturas y la zona** (Guamote, Chimborazo). Si se prefiere otra quebrada andina
   en UTM 17S, el flujo de §3 se repite con otra ventana y `cadena()` solo cambia plantas.
2. **Sin cruce de río**: ¿un demo aparte con obra de cruce (puente-tubo o sifón), o basta así?
3. **Lo enterrado** se ve en el pintor y en los perfiles, no en `--gpu3d`, hasta F21-09.
4. **El terreno es un DSM**: en el pueblo incluye techos y árboles. Para un demo sin edificios
   haría falta un DTM (no hay uno abierto de la misma resolución en la zona).
5. **El demo `.redes` pasa a 1,7 MB** por el TIN de 8 400 vértices (antes 0,28 MB).
