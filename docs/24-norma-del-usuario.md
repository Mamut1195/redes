# 24 — Norma del usuario (propuesta de diseño, RD-M7b)

Estado: **propuesta, sin código** (D40, decidida por el orquestador el 03/12, ratificada por el usuario el 03/12
por el usuario). Sale de RD-M7: el 03/12 el usuario reorientó D31. Redes se usa en todo el mundo, así
que **ninguna norma de un país va dentro de la app, del registro ni de las recetas**. Cada usuario trae
la suya; un agente la lee con una skill guiada y la conecta a la app con un archivo y la CLI, igual
que el catálogo del fabricante (D22) y los umbrales de `validar --reglas` (D28).

## 1. Qué hay hoy (lo que hizo RD-M7)

Las recetas de Blender fijan medidas de presentación (`forma`): altura del cono, escalones, marco y
tapa, espesor de losas… Cada `forma` del `.receta.json` ya dice su procedencia: `fuente` (el documento
de referencia del que la receta tomó el valor), `sin_fuente` (ninguno) o `dibujo` (resolución de
dibujo, no es medida de obra).

Desde RD-M7 la lista de materiales lo dice a la vista. Cada componente del contrato `despiece` puede
nombrar en `forma` las formas de la receta que fijan su medida. Al guardar la pieza en el manifiesto
(`bake::baked_entry`), el término `receta` de la fila se cambia por lo que hay detrás:

| Formas del componente | La fila dice |
|---|---|
| todas con `fuente` | `receta según <documento>; <documento>` (solo el documento y la sección, sin lo que dice) |
| alguna `sin_fuente`, o el contrato no nombra formas | `… + fuente: receta` (o solo `fuente: receta`) |
| todas las da el diseño (atributo opcional declarado) | solo `diseño` |

Lo que es dato del proyecto (`diseño`) o del catálogo del fabricante (`catálogo <fabricante> · <línea>`)
se queda como estaba: esa fuente manda sobre la receta. Lo ven `cantidades --grupo despiece` (líneas,
filas por objeto y CSV) y la sección «Despiece» del inspector. Las referencias que ya traían las
recetas (ESSMAR, MAPAS, CYPE) son de dónde sacó la receta su valor de presentación: no son la norma
del usuario ni se presentan como tal.

## 2. Qué falta: la norma del usuario

Un ingeniero en Quito, Lima o Madrid quiere ver su pozo con las medidas de **su** norma o de los
planos tipo de **su** empresa de agua, y que `validar` compare con **sus** umbrales, citando el
documento. Hoy solo puede declarar atributos objeto por objeto (`diametro_tapa`, `relacion_canal`,
`pendiente_banqueta`…) o pasar un `--reglas` sin cita.

### 2.1 Archivo `redes.norma/1`

Lo escribe un agente siguiendo una skill nueva, `skills/redes-norma/` (guiada, **sin scripts**, como
`redes-catalogo`): lee el documento que el usuario le da (PDF de la norma, planos tipo,
especificaciones técnicas) y escribe solo lo que encuentra, cada valor con su cita. Esbozo:

```json
{
  "schema": "redes.norma/1",
  "norma": {
    "emisor": "<entidad>",
    "documento": "<título>",
    "edicion": "<año o versión>",
    "pais": "<país>",
    "url": "<dónde se leyó>"
  },
  "presentacion": {
    "saneamiento.pozo:inspeccion": {
      "diametro_tapa": { "valor": 600, "unidad": "mm", "cita": "§x.y, p. n" },
      "pendiente_banqueta": { "valor": 0.04, "unidad": "m/m", "cita": "§x.y, p. n" },
      "paso_escalones": { "valor": "no_publicado" }
    }
  },
  "validar": {
    "recubrimiento_min_m": { "valor": 1.2, "unidad": "m", "cita": "§x.y, p. n" }
  }
}
```

- `presentacion` va por `familia:subtipo` y usa **las claves de atributo que ya existen** (las de
  `atributo_opcional` de cada receta y del registro): no hay un vocabulario nuevo. Un valor que el
  documento no publica es `no_publicado`, como en el catálogo (D22); nunca se rellena.
- `validar` usa **las mismas claves que `data.umbrales` de `redes validar`**, las del archivo
  `--reglas` (D28): un archivo de reglas es un subconjunto de la norma sin citas.
- La CLI lo valida sin inventar: `redes importar norma --archivo norma.json` (`E_NORMA_INVALIDA`
  con la clave y el motivo; unidades que no casan, claves que no existen, valor sin cita). El
  proyecto guarda una norma por proyecto (como el catálogo asignado), con su nombre en `fuentes[]`.

### 2.2 Precedencia y fuente visible

De más a menos fuerte, y siempre con la fuente a la vista:

1. **Diseño** (atributo del objeto, con su `Dato{fuente}`).
2. **Catálogo del fabricante** (D22): hechos del producto (DN, espesores, juntas, longitudes).
3. **Norma del usuario** (`redes.norma/1`): medidas de presentación y umbrales, con su cita.
4. **Receta**: su `forma`, «receta según <referencia>» o «fuente: receta».

En las recetas, una `forma` que la norma cubre se toma de la norma: el conjunto de parámetros
(`ParamSet`) cambia, así que la clave de la caché cambia y la pieza se hornea aparte, sin mezclar
piezas de dos normas. En `origenes` la medida dice «norma del usuario: <emisor> <documento>, <cita>»
(y `origin_is_sourced` la muestra sin ámbar); en la lista de materiales, `norma <documento>, <cita>`
en lugar de «fuente: receta». En `validar`, `fuente_umbral` dice «norma «<documento>», <cita>» en lugar
de «referencia de Redes, no norma»; `--reglas` sigue valiendo para una prueba puntual y gana sobre
la norma clave por clave, como hoy gana sobre el proyecto.

### 2.3 Qué no hace (límites duros)

- No calcula ni verifica cumplimiento: la norma da medidas de dibujo y umbrales de revisión; Redes
  no dice «cumple» (D6, D28).
- No trae normas dentro: ni en el binario, ni en el registro, ni en las recetas. La skill puede
  traer **ejemplos** en sus referencias (abajo, Ecuador), marcados como ejemplos.
- No pide nada al usuario final (D34): la norma la declara el agente; si falta, la receta dibuja
  con su `forma` y lo dice.

### 2.4 Ejemplo de una norma que un usuario podría traer (Ecuador)

Solo como ejemplo para la referencia de la skill; **no es dato de Redes**. Leídos el 03/12:

| Medida del pozo | Lo que dice el documento | Cita |
|---|---|---|
| Ø interior | 0,9 m para tubos ≤ 550 mm; mayor, diseño especial | CPE INEN 5 Parte 9-1:1992 (INEN), tabla 2, p. 192 |
| Boca y cono | abertura superior ≥ 0,6 m; preferiblemente tronco de cono excéntrico | ídem, §5.2.3.3, p. 191 |
| Tapa | circular, generalmente de hierro fundido, asegurada al cerco | ídem, §5.2.3.5, p. 192 |
| Escalones | no se recomiendan peldaños: escaleras portátiles | ídem, §5.2.3.6, p. 192 |
| Banqueta | pendiente del 4 % hacia el canal central, canal en U | ídem, §5.2.3.7, p. 192 |
| Cañuela | altura h = ½ D | EMAAP-Q, Normas de diseño de sistemas de alcantarillado (2009), §4.2.18, p. 47 |
| Escalones (empresa) | estribos de varilla de 16 mm galvanizada, cada 30 cm, saliente 15 cm, ancho 30 cm | EPMAPS, rubros 03.007.4.94–4101, transcritos en Guijarro y López, PUCE (2022), anexo 22, p. 249 |
| Tapa (empresa) | hierro dúctil, abertura de paso 0,60 m (o 0,85 m), carga de ensayo 400 kN (NTE INEN 2496) | EPMAPS, rubros 03.010.4.40 y 4.83, ídem, anexo 25, pp. 264–266 |
| Caja domiciliaria | hormigón simple 0,80 × 0,80 m, de 0,60 a 1,50 m de profundidad, tapa de H.A. | EPMAPS, rubro 03.008.4.01, ídem, anexo 23, p. 259 |

Copias leídas: CPE INEN 5 Parte 9-1:1992,
<https://inmobiliariadja.wordpress.com/wp-content/uploads/2016/09/normas_disec3b1o_cpe_inen_5_parte_9-1_1992-mas-de-1000-hab.pdf>
(también en <https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf>);
EMAAP-Q 2009, <https://es.slideshare.net/slideshow/normas-alcantarillado-emaap-q/38101428>;
Guijarro Rosero y López Maestre, «Elaboración de las especificaciones técnicas… EPMAPS», PUCE, 2022,
<https://repositorio.puce.edu.ec/server/api/core/bitstreams/d8134924-d73d-4ecd-a8b0-0a07bdf69fae/content>.
No se hallaron abiertos los planos tipo de EPMAPS ni normas de MIDUVI con dimensiones de pozo,
cajas de válvula o hidrantes; el INEN da para agua potable solo criterios de ubicación (hidrantes
cada 200–300 m, §4.2.4.4; válvulas > 350 mm en estructuras especiales, §4.2.6.3), no medidas de pieza.

Que el ejemplo discrepe de la receta (cañuela ½ D frente a ¾ D, banqueta 4 % frente a 5 %, escalones
cada 30 cm frente a 25 cm, varilla de 16 mm frente a 25 mm, peldaños no recomendados por el INEN) es
justo lo que la norma del usuario resuelve: con ella el pozo se dibuja con las de su norma y lo cita;
sin ella, con las de la receta y «fuente: receta».

## 3. Plan (RD-M7b)

1. Contrato `redes.norma/1` en `redes-core` (lectura estricta, `E_NORMA_INVALIDA`) y `redes importar
   norma` con prueba de contrato del binario real (1 d).
2. Recetas: una `forma` cubierta por la norma se toma de ella, con su origen citado y la clave
   nueva; la lista de materiales y el inspector la citan (1 d).
3. `validar`: umbrales de la norma con `fuente_umbral` citado; `--reglas` gana clave por clave (0,5 d).
4. Skill `skills/redes-norma/` (SKILL.md, contrato, ejemplo de Ecuador como referencia) y docs 04/17/22 (1 d).
