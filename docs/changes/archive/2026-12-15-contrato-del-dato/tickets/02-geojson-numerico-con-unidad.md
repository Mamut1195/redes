# 02: El GeoJSON exporta cada atributo numérico con su unidad

**Qué construir:** quien recibe el GeoJSON de `redes exportar geojson` (o de Exportar en la app) lee
cada atributo numérico de familia como número: con la unidad que declara el esquema de la familia,
como `{valor, unidad}` (`diametro` del tanque `{valor: 12000, unidad: "mm"}`, del filtro `{valor: 3,
unidad: "m"}`), y sin unidad declarada, como número a secas. Los atributos de texto y booleanos, los
`datos` y el DXF no cambian. La guía (docs/04, Entregar) documenta el GeoJSON exportado y se cierra
el hallazgo ING-04.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Cubre:** CA-07, CA-08

**Dimensiones:** ING, PRU, DAT, ARQ

## Criterios de aceptación
- [ ] Un test por CA-07 y CA-08 que lo nombra, por la CLI; cada uno falla sin el cambio.
- [ ] ING: la unidad es el símbolo del esquema de la familia y el valor el guardado, sin convertir;
      un entero sale entero y un decimal, decimal.
- [ ] PRU: el golden GeoJSON de La Esperanza cambia solo en los atributos numéricos de familia
      (ni coordenadas, ni `datos`, ni texto, ni booleanos); mutaciones de las ramas nuevas
      (con unidad / sin unidad, entero / decimal) sin sobrevivientes con `mutar -Solo`.
- [ ] DAT: el formato `.redes` no cambia y la salida DXF con sus atributos es idéntica (su golden no
      cambia).
- [ ] ARQ: `check` en verde con las guardias de arquitectura; la app sigue exportando por la misma
      función de la fachada, sin cambio de UI; ING-04 cerrado en el registro de hallazgos.
