# Fichas de familia: método

Una ficha dice qué es una pieza, cuándo se usa, de qué está hecha y cómo se construye de verdad, con
fuentes citadas (D20). Es **orientación, no verificación**: la app no comprueba normativa ni calcula
(D4), y nada de la ficha se convierte en valor por defecto, regla de `validar` ni corrección del
diseño (D6).

- Una ficha por familia y subtipo: `docs/familias/fichas/<familia>.<subtipo>.md`
  (p. ej. `saneamiento.pozo.inspeccion.md`). Si dos subtipos solo cambian en un detalle, una ficha
  puede cubrir los dos y decirlo en la cabecera.
- Una ficha por familia, `docs/familias/fichas/<familia>.md` (p. ej. `saneamiento.camara.md`), cuando
  sus subtipos comparten casi todo: la tabla de estado de la cabecera y las tablas de §1 y §7 llevan
  una fila por subtipo. Si los subtipos forman grupos muy distintos, la ficha se parte en secciones
  con un título por grupo (p. ej. `saneamiento.descarga.md`: emisario, alivio, disipador, otros).
- Una ficha de tema, `docs/familias/fichas/tuberia.<tema>.md` (p. ej. `tuberia.materiales.md`,
  `tuberia.juntas.md`, `tuberia.union-pozo.md`), para lo que cruza varias familias. Su cabecera lista
  las claves del registro (familia y, si aplica, subtipo o atributo) que cubre.
- Decidido por el consejo (30/11), pendiente de ratificar por el usuario: las dos últimas formas.
- Se escribe copiando [`_plantilla.md`](_plantilla.md). Ejemplo hecho:
  [`saneamiento.pozo.inspeccion.md`](saneamiento.pozo.inspeccion.md).

## 1. Fuentes: cuáles y cómo se citan

**Qué se busca, por orden:**

1. **Norma o reglamento nacional** de la región: Ecuador (CPE INEN, normas SENAGUA/MIDUVI), Perú (RNE
   OS.070, OS.100, IS.010), Colombia (RAS, Resolución 0330 de 2017 y sus modificaciones), México
   (CONAGUA, MAPAS; NMX), Centroamérica (ANDA, AyA, NTON).
2. **Guía o especificación de una empresa de agua** de la región (EMAAP-Q, EAAB, ESSMAR, Sedapal…):
   dice cómo se construye allí, con medidas de obra.
3. **Manual o ficha del fabricante** de la pieza (prefabricados, tapas, pates, juntas). Es la fuente de
   la **forma de catálogo** y la única válida para medidas de un producto (D22).
4. **Normas internacionales** cuando la regional no cubre el punto (EN 1917, EN 124, EN 13101, ASTM
   C478, AWWA), y guías OPS/CEPIS.

**Reglas:**

- Se cita **solo lo que se ha leído**: documento, entidad, edición o fecha, y artículo, tabla o
  página; con la URL desde la que se leyó. Una cifra recordada, de un resumen o de una tesis que
  «cita la norma» no vale: se busca el original o se deja fuera.
- Si no se pudo confirmar una cifra, no se escribe, o se escribe con «sin fuente». Si una fuente
  buscada no se pudo abrir, se apunta en «Fuentes pendientes» de la ficha.
- Cada cifra lleva su referencia en la misma fila (`[R1] art. 154, tabla 19`), no solo al final.
- Si dos fuentes dicen cosas distintas, se ponen las dos con su país: la ficha **no elige**. Es
  justo lo que el revisor necesita ver.
- Preferir la edición vigente; si se usa una antigua (porque es la que se pudo leer), se dice.

## 2. Cómo se enlaza la ficha

**Registro de familias** (`crates/redes-core/src/families*.rs`). La cabecera de la ficha da la clave
de la familia y el subtipo tal como están en el registro (`redes esquema --familia <clave>`), y la
sección «Qué datos debe traer el diseño» usa los nombres de atributo del registro. Un atributo que la
obra real necesita y el registro no tiene se apunta como ticket propuesto, no se añade desde la ficha.

**Skill de ingesta** (`skills/redes-ingesta`, D5). El agente usa «Cuándo se usa y cuándo no» para
elegir familia y subtipo al traducir una entrega, y «Qué datos debe traer el diseño» para saber qué
buscar en el origen y qué preguntar. Si la entrega no permite decidir el subtipo, el agente pregunta;
la ficha no le autoriza a suponer (F20-09: `skills/redes-ingesta/references/fichas.md`).

**Índice y estado** (F20-09). [`indice.json`](indice.json) dice qué archivo cubre cada familia y
subtipo del registro (`"*"` = los subtipos sin ficha propia) y cuáles son fichas de tema. Al añadir
o partir una ficha se actualiza el índice; una prueba de `redes-core` (`family_sheet`) falla si una
ficha de la carpeta no está en él o si nombra una clave que el registro no tiene. El estado no va en
el índice: el inspector («Ficha») y `redes ficha <familia> [subtipo]` lo leen de la columna
«Estado» de la tabla de cabecera, en la fila del subtipo (una fila «ídem» toma la de arriba).

**Receta de Blender** (`tools/blender/<receta>.receta.json`, D14, D16, D22). La tabla de medidas de
la ficha tiene una fila por parámetro de la receta y por componente del despiece (D24), con su clase:

| Clase en la ficha | Qué es | `desde` en la receta |
|---|---|---|
| **dato del diseño** | lo trae la entrega; cambia de un objeto a otro | `atributo`, `tapa_menos_solera`, `conexiones`, `menos_solera` |
| **adaptable al sitio** | lo decide quien diseña según terreno, tráfico, caudal o acceso; hoy suele ser `forma` | `forma` hoy; candidato a `atributo` (ticket) |
| **forma de catálogo** | la fija el producto o el detalle tipo; normalmente no se toca | `forma`, o `catalogo` cuando el fabricante la publica (D22) |

Los rangos de la ficha **no** van a la receta como valor: la receta conserva su `forma` versionada y
la ficha dice si esa forma cae dentro de lo que se construye. Lo que la obra real tiene y la receta no
dibuja se apunta en «Qué cambia en la receta» como ticket propuesto; la receta no se toca hasta que el
usuario aprueba la ficha.

## 3. Cuándo una ficha está aprobada

1. Tiene todas las secciones de la plantilla; las vacías dicen por qué.
2. Cada cifra tiene fuente leída en la misma fila, o «sin fuente».
3. Al menos una fuente regional (norma o empresa de agua) y una de producto (fabricante o norma de
   producto). Si falta una, la ficha lo dice en «Fuentes pendientes».
4. La tabla de medidas cubre todos los parámetros de la receta y clasifica cada uno.
5. Las diferencias con la receta están apuntadas como tickets propuestos.
6. El usuario la revisa y la aprueba; se anota la fecha en la cabecera y en docs/18. Solo después se
   cambia la receta (docs/18 §F20).
