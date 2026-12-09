# Fichas de familia: elegir familia y subtipo, y traer los atributos opcionales

Las fichas (D20) dicen qué es cada pieza, cuándo se usa y cuándo no, y qué datos debe traer el
diseño, con fuentes citadas. Son **orientación**: no autorizan a suponer nada ni a corregir el diseño.
Tú las usas para dos cosas al escribir `redes.plan/1`: **proponer** la familia y el subtipo de cada
objeto, y saber **qué atributos opcionales** buscar en el origen.

## 1. Dónde están

- En el repositorio y en el paquete portable: `docs/familias/fichas/<familia>.md` o
  `<familia>.<subtipo>.md`. `indice.json`, en esa carpeta, dice qué archivo cubre cada familia y
  subtipo (`"*"` = los subtipos de la familia sin ficha propia).
- La CLI te da la ruta y el estado sin buscar a mano:

  ```
  redes ficha saneamiento.pozo inspeccion --pretty
  ```

  Responde `data.ficha.ruta`, `data.estado` (`borrador`, `aprobada por el consejo`,
  `aprobada por el usuario` o `sin ficha`) y `data.fichas_de_la_familia` (cada ficha de la familia
  con los subtipos que cubre). Sin subtipo, la ficha de toda la familia. Familia o subtipo que no
  existen en el registro: `E_ARG_INVALID`. Sin la carpeta: `E_IO_NOT_FOUND` (pase `--fichas
  <carpeta>`).
- Una ficha en `borrador` sirve igual para elegir subtipo; dilo en el informe si tu elección se apoyó
  en una.

## 2. Elegir familia y subtipo

Para cada grupo de objetos del origen (una capa, un tipo de nodo, una hoja):

1. Con la referencia del formato, propón la familia (`redes esquema --familia <clave>`).
2. Abre su ficha (`redes ficha <familia>`) y lee **§2 «Cuándo se usa y cuándo no»**, sobre todo
   **«Cómo lo distingue el agente de ingesta»**: qué pistas del origen apuntan a cada subtipo
   (nombre de la capa, texto del bloque, columnas, palabras de la memoria) y qué preguntar si no se
   puede decidir. Lee también §1 «Qué es» si el nombre regional te confunde (pozo, buzón, cámara…).
3. Si las pistas del origen señalan **un** subtipo, úsalo y anota en el informe qué pista lo decidió
   («capa `POZO_CAIDA` → `saneamiento.pozo` · `caida_exterior`»).
4. Si señalan **dos o más**, o ninguna, **pregunta**. No elijas por la ficha ni por el más habitual:
   la ficha no te autoriza a suponer. Agrupa la pregunta con las demás (SKILL.md, «Preguntar») y da
   tu propuesta con su pista:

   > Las 4 unidades de la capa `TRATAMIENTO` se llaman «tanque». Según la ficha
   > `saneamiento.sedimentador`, «tanque séptico» es `septico`, con «filtro anaerobio» o «FAFA»
   > después es `septico_con_filtro` y con digestor debajo es `imhoff`. El plano no lo dice.
   > ¿Cuál es? Propuesta: `septico` (la memoria habla de «fosa»).

5. Si la ficha dice que la pieza **no está en el registro**, no la fuerces en otra familia:
   pregunta, y si no hay familia, va a descartes con ese motivo. (El filtro percolador ya tiene la
   suya desde el 09/12: `saneamiento.filtro_percolador`, con la clase de carga como subtipo.)

Casos que las fichas marcan como dudosos (no exhaustivo; manda la ficha):

| Duda | Qué dice la ficha |
|---|---|
| Laguna anaerobia, facultativa o de maduración | la profundidad sola no basta (los rangos se solapan): pregunta si el origen no lo nombra (`saneamiento.laguna`) |
| Reja manual o mecánica | rastrillo motorizado o «limpieza mecánica» → `gruesos_mecanica`; si no se sabe la limpieza, pregunta (`comun.reja`) |
| Séptico, séptico con filtro o Imhoff | por el nombre y lo que va después o debajo (`saneamiento.sedimentador`) |
| Pozo de inspección o de caída | ficha de cada subtipo (`saneamiento.pozo.inspeccion`, `saneamiento.pozo.caida`) |
| Parshall que mezcla en la PTAP | sigue siendo `comun.aforador` · `parshall`; la función «mezcla» la dicen `agua.mezcla` y `comun.aforador` |
| Desarenador de captación o de PTAR | `comun.desarenador` (`longitudinal`, `dos_naves`); la cámara desarenadora de alcantarillado es `saneamiento.camara` |

## 3. Atributos opcionales: traerlos si el origen los tiene, nunca inventarlos

La sección **§6 «Qué datos debe traer el diseño»** de cada ficha lista los atributos con la columna
«Obligatorio para dibujar». Los que dicen **no** son opcionales: si faltan, la receta usa su forma
(con fuente citada o en ámbar «sin fuente») o no dibuja ese componente, y el inspector lo dice.

- **Búscalos en el origen** (columnas, atributos del bloque, memoria, tablas de detalle) y, si están,
  llévalos al plan con su unidad y su `fuente`, igual que cualquier dato.
- **Si no están, no pongas la clave.** Nada de copiar el valor de la ficha ni el rango de la norma:
  la ficha da referencias, no datos del proyecto. Lístalo en «ausentes» solo si el usuario lo
  necesita ver.
- Un atributo que la obra tiene y el registro no (la ficha lo marca «**no existe**») no se escribe:
  el importador ignora campos desconocidos. Dilo en el informe.

Atributos opcionales que las fichas señalan hoy (la ficha y `redes esquema --familia <clave>`
mandan; esta tabla puede quedarse atrás):

| Familia | Atributos opcionales | Ficha |
|---|---|---|
| `saneamiento.pozo` | `diametro_tapa`, `altura_base`, `relacion_canal`, `pendiente_banqueta`, `junta_conexion`, `sistema_constructivo`, `tipo_cono` | `saneamiento.pozo.inspeccion` |
| `agua.camara` | `material_escalones` (sin él no hay escalones) | `agua.camara` |
| `agua.valvula` | `caja_valvula` (con cota de tapa) | `agua.valvula`, `agua.arqueta` |
| `agua.hidrante` | `diametro_boca_bomba` | `agua.hidrante` |
| `agua.floculador` | `paso_pantalla` | `agua.floculador` |
| `agua.filtro` | `espesor_grava` | `agua.filtro` |
| `comun.reja` | `profundidad_barra` | `comun.reja` |
| `saneamiento.reactor` | `altura_alimentacion` | `saneamiento.reactor` |
| `saneamiento.sedimentador` | `inclinacion_sedimentador`, `inclinacion_tolva`, `abertura_ranura`, `traslape_ranura` (Imhoff); `largo_filtro` (séptico con filtro: sin él no hay pieza) | `saneamiento.sedimentador` |
| `agua.tanque` | `material_escalera`, `lado_tapa_acceso`, `dn_ventilacion`, `dn_rebose`, `dn_desague`, `indicador_nivel` (cada accesorio solo se dibuja si se declara) | `agua.tanque.accesorios` |

## 4. En el informe

- Por cada grupo: la familia y el subtipo elegidos, la pista del origen y la ficha consultada (con su
  estado si es `borrador`).
- Las preguntas de subtipo que hiciste y lo que respondió el usuario.
- Los atributos opcionales que trajiste y de dónde, y los que la ficha pide y el origen no trae.
