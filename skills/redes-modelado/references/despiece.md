# El despiece de una pieza propia (`redes.despiece/1`)

El despiece de una pieza propia es el mismo `redes.despiece/1` que escriben las recetas
(`tools/blender/redes_bake.py`, F20-10): las mismas filas, con la misma medida por componente. Como
la pieza no tiene receta, el archivo lleva además lo que en una receta dice su contrato: el nombre
de la pieza, las unidades y las partes que no se cuentan.

## 1. El archivo

`<pieza>.despiece.json`, junto a `<pieza>.glb`, en UTF-8:

```json
{
  "schema": "redes.despiece/1",
  "pieza": "valvula_compuerta_ejemplo",
  "unidades": "m",
  "componentes": [
    {
      "componente": "cuerpo",
      "descripcion": "cuerpo de la válvula",
      "cantidad": 0.0123,
      "unidad": "m3",
      "material": "hierro_ductil",
      "dn_mm": 100,
      "clase": null,
      "fuente": "catálogo Fabricante X, tabla 3, p. 12",
      "motivo": null
    },
    {
      "componente": "pernos",
      "descripcion": "pernos de las bridas",
      "cantidad": null,
      "unidad": "u",
      "material": null,
      "dn_mm": null,
      "clase": null,
      "fuente": null,
      "motivo": "el catálogo no publica el número de pernos"
    }
  ],
  "no_se_cuenta": [
    { "componente": "agua", "motivo": "el agua del paso se dibuja para leer la sección; no es material" }
  ]
}
```

| Campo | Qué es |
|---|---|
| `schema` | siempre `redes.despiece/1` |
| `pieza` | nombre de la pieza (texto libre; el id lo da `biblioteca importar`) |
| `unidades` | siempre `m`: la pieza está modelada en metros |
| `componentes` | una fila por componente y material, como las de una receta |
| `no_se_cuenta` | las partes dibujadas que no son material, cada una con su `motivo` |

Un campo que no está en esta tabla (o en la de filas) invalida el archivo: así un error de escritura
no se pierde en silencio.

## 2. Las filas: cómo se cuenta cada componente

| Medida (como en las recetas) | `cantidad` | `unidad` | `material` | `fuente` | `motivo` | Objetos en el `.glb` |
|---|---|---|---|---|---|---|
| `volumen` | m³ medidos, 6 decimales | `m3` | obligatorio | obligatoria | `null` | al menos uno, con malla cerrada |
| `piezas` | número de piezas | `u` | obligatorio | obligatoria | `null` | al menos uno; cada objeto cuenta 1 o su `redes_piezas` (entero ≥ 1) |
| `sin_dato` | `null` | la que tendría (`m3` o `u`) | opcional | opcional | obligatorio | puede no tener |
| `no_se_cuenta` | no es una fila: va en `no_se_cuenta` | — | — | — | obligatorio | al menos uno |

- `componente` es el `redes_parte` de sus objetos; `descripcion` es lo que se lee en la lista de
  materiales («cuerpo de la válvula»). Ninguno puede ir vacío.
- Un componente de dos materiales tiene dos filas, una por material; la CLI compara cada una con los
  objetos de ese `redes_parte` y ese `redes_material`.
- `dn_mm` y `clase` son opcionales y, si van, son dato del diseño o del catálogo.
- `fuente` dice de dónde salen las medidas con las que se dibujó el componente (la tabla de
  `modelado.md` §1): «diseño», «catálogo Fabricante X, tabla 3, p. 12», «ficha agua.valvula, §4».
  Una fila medida sin fuente invalida el despiece.
- Un componente que la pieza tiene y cuya cantidad nada da (pernos que el catálogo no cuenta) es
  `sin_dato`: sale `—` en la lista de materiales con su motivo; nunca un número supuesto.
- `densidad` es **opcional** y solo en una fila de volumen (`m3`): la densidad del material con su
  fuente, `{"valor": 7100, "unidad": "kg/m3", "fuente": "ficha del fabricante X, p. 4"}`
  (`unidad` `t/m3` o `kg/m3`, `valor` > 0, `fuente` no vacía). Con ella, `cantidades --grupo
  despiece` da el peso de la fila (volumen × densidad) con esa fuente; sin ella, el peso es `—`
  (D26, F15-11c). Cópiala de la ficha o del dato del diseño que tengas; **nunca** una «densidad
  típica» del material sacada de memoria. Una densidad en una fila de piezas, sin fuente, en otra
  unidad o no positiva invalida el despiece (`W_DESPIECE_INVALIDO`). Si la pieza se dibuja con un
  catálogo del fabricante que publica su densidad, la del catálogo manda sobre la de la fila (D40).

## 3. Qué comprueba `redes biblioteca importar`

Si junto al `.glb` hay un `<pieza>.despiece.json`, la CLI vuelve a leer el `.glb` **antes de
normalizarlo** (con sus objetos, nombres, materiales y propiedades) y comprueba:

1. **El archivo**: `schema`, `unidades: "m"`, `pieza`, campos del contrato, cada fila con
   descripción, unidad `m3` o `u`, cantidad finita y no negativa, material y fuente en las filas
   medidas y motivo en las `sin_dato` y en `no_se_cuenta`; al menos una fila; ningún componente a
   la vez en filas y en `no_se_cuenta`; `--escala` igual a 1.
2. **Cada componente declarado tiene objeto**: todo componente medido y todo `no_se_cuenta` tiene al
   menos un objeto de malla con ese `redes_parte`.
3. **Cada objeto dibujado está declarado**: todo objeto de malla tiene `redes_parte`, y ese nombre
   es un componente o está en `no_se_cuenta`.
4. **Las cantidades cuadran con lo medido**:
   - en `volumen`, el volumen de los objetos de ese componente y material (mallas cerradas) frente a
     la `cantidad` declarada, con la **tolerancia** de §5;
   - en `piezas`, el número de objetos (o la suma de sus `redes_piezas`) frente a la `cantidad`,
     exacto. Un objeto sin `redes_piezas` cuenta **1**, y solo en una fila en `u`: **un objeto que
     representa más de una pieza (los seis pernos de una brida en una malla) debe declarar
     `redes_piezas`**, o la fila no cuadra;
   - una fila `sin_dato` (`cantidad: null` con su `motivo`) puede no tener objeto dibujado: no es una
     omisión, el inspector la muestra con `—` y su motivo.

Si todo cuadra, la pieza entra en `biblioteca.json` **con su despiece** y `cantidades --grupo
despiece` la cuenta en cada objeto que la use. Si no hay despiece o no vale, la pieza **entra igual
y se dibuja**, pero el manifiesto guarda el motivo (`sin_despiece`) y `cantidades --grupo despiece`
la pone en `sin_despiece` con ese motivo; el inspector de la app dice «sin despiece: <motivo>».

## 4. Los avisos

`biblioteca importar` termina con `ok: true` (la pieza se importó) y dice el estado en
`data.despiece`:

```json
"despiece": { "estado": "invalido", "componentes": 0, "archivo": "…\\valvula.despiece.json",
              "motivo": "objeto «volante» de componente «volante» no declarado en el despiece" }
```

y un aviso por problema, con su código:

| Código | Qué pasó | Qué hacer |
|---|---|---|
| `W_DESPIECE_AUSENTE` | no hay `<pieza>.despiece.json` junto al `.glb` | escribirlo (§1) y volver a importar |
| `W_DESPIECE_INVALIDO` | el archivo no cumple el contrato (esquema, unidades, campo de más, fila sin fuente, motivo o material, escala ≠ 1) | corregir el campo que dice el mensaje |
| `W_DESPIECE_NO_DECLARADO` | un objeto de malla sin `redes_parte`, o con un `redes_parte` que no está en el despiece | declararlo (componente o `no_se_cuenta`) o quitarlo del modelo |
| `W_DESPIECE_SIN_OBJETO` | un componente declarado sin ningún objeto con ese `redes_parte` | dibujarlo, corregir el nombre o pasarlo a `sin_dato` |
| `W_DESPIECE_CANTIDAD` | un volumen fuera de tolerancia, una malla abierta o no múltiple (una arista que no comparten exactamente dos caras), un número de piezas distinto o un `redes_piezas` que no es entero ≥ 1 | volver a medir en Blender (`modelado.md` §6) o cerrar la malla |

Todos son avisos: `ok` sigue en `true` y el código de salida en 0. `redes esquema` los lista en
`codigos_error`.

## 5. Tolerancia del volumen

Una fila de volumen cuadra si

```
|declarado − medido| ≤ máx(0,5 % del medido; 0,000001 m³)
```

Las filas de volumen se escriben con **6 decimales** y el piso es 1 cm³ (0,000001 m³): uno de
0,0001 m³ era tan grande como un vástago entero y escondía una declaración errónea (consejo del
01/12). El 0,5 % cubre la
diferencia entre medir en Blender en doble precisión y medir el `.glb`, que guarda los vértices en
simple precisión. No da margen para «redondear» un volumen a ojo: una pieza de 0,0123 m³ admite
±0,00006 m³ y un vástago de 0,000076 m³ admite ±0,000001 m³. La tolerancia está anotada en D24 (`docs/22-decisiones.md`) y en docs/17 §15.
