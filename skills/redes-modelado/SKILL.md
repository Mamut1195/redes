---
name: redes-modelado
description: Guía para modelar en Blender una pieza propia del usuario (válvula, accesorio, caja, estructura) y entregarla a Redes como `.glb` con su despiece `redes.despiece/1`, de modo que `redes biblioteca importar` la acepte y `redes cantidades --grupo despiece` la cuente. Úsala cuando el usuario traiga su propia pieza, cuando tú la modeles por él en Blender, o cuando `biblioteca importar` devuelva un aviso `W_DESPIECE_*`. Enseña un objeto con nombre y material por componente, el contrato del despiece igual al de las recetas, las anclas para conectar tubos y la exportación. Las medidas salen del diseño, del catálogo del fabricante o de la ficha, con su fuente; nunca se inventan. No diseña la pieza ni calcula nada.
---

# Piezas propias del usuario con despiece

Redes dibuja cada objeto con una pieza de Blender (D14) y suma su despiece en la lista de
materiales (D24). Las recetas de `tools/blender/` hornean las piezas de catálogo; esta skill es para
la pieza que **no tiene receta**: la que el usuario ya modeló, o la que tú modelas por él en Blender
a partir de su diseño. No hay adaptadores ni scripts (D5): tú sigues estas referencias y la CLI
comprueba el resultado. Para un ensamblaje con tornillería normalizada (válvula o accesorio
bridado) la segunda vía es SolidCraft (`references/solidcraft.md`, D122).

Una pieza propia sin despiece válido **se dibuja igual**, pero sale en `sin_despiece` con su motivo
y **no entra** en la lista de materiales. La lista de materiales tiene que ser fiable: más vale un
`—` con motivo que un número que nadie puede rastrear.

## Cuándo usarla

- El usuario trae un `.glb` (o un `.blend`) de una pieza suya y quiere verla en la red y contarla.
- El usuario te pide modelar una pieza que ninguna receta dibuja (una válvula especial, una caja de
  su empresa, una estructura singular) y te da sus medidas o el catálogo.
- `redes biblioteca importar` respondió `W_DESPIECE_AUSENTE`, `W_DESPIECE_INVALIDO`,
  `W_DESPIECE_NO_DECLARADO`, `W_DESPIECE_SIN_OBJETO` o `W_DESPIECE_CANTIDAD`.

No la uses para **diseñar** la pieza (elegir el DN, la clase, el espesor o el tamaño de una cámara:
eso lo decide el ingeniero), ni para piezas que ya tienen receta (`redes biblioteca hornear`), ni
para «mejorar» una pieza horneada.

## Flujo

1. **Reúne los datos** antes de abrir Blender: cada medida que vas a dibujar con su fuente (dato
   del diseño, catálogo del fabricante que eligió el ingeniero (D22) o ficha de la familia (D20),
   `redes ficha <familia> [subtipo]`). Haz la tabla de `references/modelado.md` §1. Lo que no tenga
   fuente **no se dibuja con una medida inventada**: o se pregunta, o el componente va como
   `sin_dato` con su motivo.
2. **Decide los componentes** de la pieza y cómo se cuenta cada uno: `volumen` (m³ del sólido),
   `piezas` (u), `sin_dato` (la pieza lo tiene, ningún dato da su cantidad) o `no_se_cuenta` (una
   parte dibujada que no es material: el agua, una referencia). `references/despiece.md` §2.
3. **Modela en Blender** con `references/modelado.md`: metros, Z arriba, **un objeto con nombre por
   componente** (o varios objetos del mismo componente), cada uno con su material y sus propiedades
   personalizadas `redes_parte` y `redes_material`; mallas cerradas; anclas como *empties*
   (`entrada`, `salida`, `solera`).
4. **Mide** cada componente en Blender (volumen de la malla, número de objetos) y **escribe
   `<pieza>.despiece.json`** junto al `.glb` con `references/despiece.md`: una fila por componente
   y material, con su `fuente`; las partes que no se cuentan, en `no_se_cuenta` con su motivo. Si
   el ingeniero o la ficha dan la densidad de un material, va en su fila de volumen como
   `densidad` con su fuente, y la lista de materiales dará su peso (`references/despiece.md` §2).
5. **Exporta** el `.glb` con las propiedades personalizadas (`references/modelado.md` §5).
6. **Importa y comprueba**: `redes biblioteca importar --glb <pieza>.glb --familia <familia>
   [--subtipo …] [--dn …] --carpeta <proyecto> --licencia … --autor …`. Mira `data.despiece.estado`:
   `valido`, `ausente` o `invalido`, y los avisos `W_DESPIECE_*` (`references/despiece.md` §4).
   Corrige y vuelve a importar hasta que sea `valido`. Para que la pieza sirva en otros proyectos,
   impórtala además como elemento de la biblioteca del usuario: la misma orden con
   `--capa usuario [--nivel 0|1]` (licencia obligatoria) la deja en `usuario/<familia>/<nombre>@1.0`
   con su despiece; compruébala con `redes biblioteca validar --elemento <carpeta>` (docs/28 §13.1).
7. **Fija y cuenta**: `redes -p <proyecto>.redes biblioteca fijar --elemento
   usuario/<familia>/<nombre>@1.0 --familia <familia> [--subtipo …]` y `redes -p <proyecto>.redes
   cantidades --grupo despiece`: los componentes de la pieza deben salir en `despiece` y en
   `objetos`, no en `sin_despiece`. (`biblioteca aplicar` se retiró en F25-06: una pieza se da a un
   nodo como elemento de la capa usuario, paso 6.)
8. **Entrega el informe** (ver «Informe»).

## Referencias

| Para | Lee |
|---|---|
| Unidades, ejes, objetos, materiales, propiedades personalizadas, anclas y exportación | `references/modelado.md` |
| El archivo `<pieza>.despiece.json`, qué comprueba `biblioteca importar`, la tolerancia y los avisos | `references/despiece.md` |
| Ejemplo trabajado: una válvula de compuerta de ejemplo con cuerpo, bridas, volante, pernos sin dato y agua | `references/ejemplo-valvula.md` |
| Segunda vía: modelar en SolidCraft 0.60.0 un ensamblaje con tornillería normalizada y su BOM (versión y `chord` fijados, del BOM al despiece, bibliotecas) | `references/solidcraft.md` y el guion `references/solidcraft/valvula_compuerta_dn150_pn10.json` |

El ejemplo está versionado en `crates/redes-cli/tests/fixtures/pieza_propia/` (`.glb`, `.despiece.json` y el
guion de Blender que lo genera, solo como fixture de prueba) y la prueba
`cargo test -p redes-cli --test pieza_propia` lo importa con el binario real.

## Reglas duras

1. **Nunca inventes una medida.** Cada medida dibujada viene del diseño, del catálogo que eligió el
   ingeniero o de la ficha, y su fuente va en la fila del despiece. Si no la hay, pregunta; si no
   llega, el componente es `sin_dato` con su motivo (y, si hay que dibujar algo para que la pieza se
   entienda, se dice en el informe que esa forma es de dibujo).
2. **Todo lo dibujado está declarado.** Cada objeto con malla lleva `redes_parte`, y cada
   `redes_parte` es un componente del despiece o está en `no_se_cuenta`. Un objeto sin declarar deja
   la pieza sin despiece.
3. **Las cantidades se miden, no se estiman.** El volumen de una fila es el de sus mallas cerradas,
   escrito con 6 decimales; las piezas, el número de objetos. Un objeto sin `redes_piezas` cuenta 1 en
   una fila en `u`: **un objeto que representa más de una pieza debe declarar `redes_piezas`**. La CLI
   vuelve a medir el `.glb` y rechaza lo que no cuadra dentro de la tolerancia (máx(0,5 %; 1 cm³)).
   No detecta sólidos solapados: modela cada material sin meterlo dentro de otro.
4. **Metros, escala 1.** El despiece está en m³ de la pieza tal como se exporta: no se importa con
   `--escala` distinto de 1.
5. **No calcules ni verifiques.** Ni pesos, ni presiones, ni normativa. El despiece no lleva precios
   (D3). El peso no lo escribes tú: lo da `cantidades` con la `densidad` declarada con su fuente;
   sin ella, `—` (D26). Nunca pongas una densidad «típica» del material.
6. **Licencia y autor** de la pieza en `biblioteca importar` (`--licencia`, `--autor`).

## Preguntar (no adivinar)

- **Qué familia y subtipo** representa la pieza (`redes ficha`, `redes esquema`), si no está claro.
- **De dónde sale cada medida** que no está en el diseño ni en el catálogo que te dieron.
- **Qué es material y qué no**: si el usuario modeló agua, tierra, un volumen de referencia o una
  envolvente, confirma que va en `no_se_cuenta`.
- **Cómo se cuenta** un componente cuando hay dudas (¿las bridas son dos piezas o un volumen?, ¿los
  pernos se cuentan?): lo decide el usuario, no tú.
- **Licencia** del modelo, si es de un fabricante o de un tercero.

## Informe al usuario

- pieza, familia y subtipo, archivo `.glb` y `.despiece.json`;
- tabla de componentes: medida, cantidad, material y fuente; los `sin_dato` con su motivo y las
  partes `no_se_cuenta`;
- lo preguntado y lo que quedó sin fuente;
- resultado de `biblioteca importar` (`despiece.estado` y avisos) y de `cantidades --grupo
  despiece` (las filas de la pieza);
- límites: la app no gira una pieza propia según el tubo (se modela con el paso según X) ni detecta
  sólidos solapados (un objeto dentro de otro contaría su volumen dos veces).
