---
name: redes-catalogo
description: Traduce la ficha técnica o el catálogo de un fabricante de tuberías (PDF, tabla, página web; PVC, PEAD, hierro dúctil, hormigón, PRFV) a un catálogo `redes.catalogo/1` para la CLI `redes`: diámetros exterior e interior, espesor, SDR, serie S, PN, longitud de tubo, juntas, deflexión por junta, radio mínimo de curvatura, accesorios con sus ángulos, bocas y cotas de inserción y, si la ficha los da, la forma de la junta y el taladrado de bridas con sus pernos (o la norma de bridas que trae el usuario, como otro archivo). Úsala cuando el ingeniero elija el catálogo de un proyecto o cuando `redes importar catalogo` rechace un archivo. El agente copia lo que la ficha publica, declara lo que no publica y valida con la CLI. No elige tubería, no calcula ni verifica normativa.
---

# Catálogo del fabricante en Redes

Las medidas de tubos, accesorios y juntas son **dato del fabricante** que elige el ingeniero
(D22, `docs/22-decisiones.md`), no forma de una receta ni valor de la app. Tú (el agente) lees la
ficha técnica y escribes un `redes.catalogo/1`; la CLI lo valida sin inventar y lo asigna a una red
del proyecto. No hay adaptadores ni scripts (D5): la lectura la haces tú con estas referencias.

## Cuándo usarla

- El ingeniero dice qué tubería usa el proyecto («PVC de Plastigama E/C», «PEAD PE100 de Pavco») y
  da la ficha o el enlace.
- `redes importar catalogo` falla y hay que saber qué falta o qué no cuadra.
- Hay que cambiar el catálogo de una red (otro fabricante o edición).

No la uses para **elegir** la tubería, la clase o el DN (eso lo decide el ingeniero en su diseño),
ni para comprobar que una clase aguanta una presión: Redes solo dibuja.

## Flujo

1. **Consigue la ficha** que el ingeniero eligió: PDF, página web o tabla. Anota documento,
   edición o fecha de revisión y URL. Si te dan solo el nombre del producto, pide la ficha; no
   busques «una parecida».
2. **Lee la ficha entera** con `references/fichas.md`: localiza la tabla de dimensiones, la de
   presiones, la longitud de fabricación, los sistemas de unión, la deflexión o el radio de
   curvatura y la página de accesorios. Anota la página y el nombre de cada tabla.
3. **Resuelve las trampas** antes de copiar (DN frente a DE, serie S frente a SDR, PN en bar o MPa,
   pulgadas, espesor mínimo frente a medio): `references/fichas.md` §3.
4. **Pregunta lo que falta o es ambiguo** (ver «Preguntar»), en un solo mensaje con tu propuesta.
5. **Escribe el catálogo** con `references/contrato.md`: una fila por DN y clase; cada fila con su
   `referencia` (tabla y página). Lo que la ficha no publica va como `"no_publicado"`; lo que no
   existe para ese tubo o junta, `"no_aplica"`. Copia los números tal cual; las únicas operaciones
   permitidas son cambios de unidad exactos (1 MPa = 10 bar; 1 pulgada = 25,4 mm) y las dices en la
   `referencia`. Si la ficha publica la **densidad** del material (tabla de propiedades), cópiala en
   `densidad` con su referencia; si no, omite el campo y el peso quedará `—` (D26, F15-11c).
   Si la ficha acota la **junta** (inserción, Ø de campana, sección del anillo) o publica el
   **taladrado de bridas** (número, diámetro y largo de pernos, tuercas y arandelas por perno,
   círculo de pernos, empaque, cara a cara), cópialos en los campos opcionales `insercion`,
   `campana`, `anillo` y `bridas`, cada uno con `valor`, `unidad` y `referencia`
   (`references/contrato.md` §2.1 y §3.1, D106). Lo que no publica se omite: la pieza sale «—».
   Si el ingeniero trae su **norma de bridas** (EN 1092-1, ISO 7005, ASME B16.5…), cópiala como
   **otro archivo** de catálogo con solo `bridas` (contrato §3.1, D116): Redes no trae ninguna.
6. **Valida** en un proyecto de prueba: `redes proyecto nuevo --nombre prueba --crs <CRS del proyecto>
   --salida out\prueba.redes`, luego `redes -p out\prueba.redes --dry-run importar catalogo --archivo
   x.catalogo.json --red agua`. Corrige según el mensaje (campo y DN) y repite.
7. **Importa** en el proyecto real con la red que diga el ingeniero (`--red agua` o
   `--red saneamiento`) y, si no es para toda la red, con la asignación que diga la entrega
   (F20-00e): `--zona "<nombre>"` para una zona declarada en el plan (`zonas` de
   `redes.plan/1`) o `--tramos TB-07,TB-08` para unos tramos y sus accesorios. Un tramo toma el
   catálogo de su tramo, si no el de su zona y si no el de su red y material. Un **accesorio** (codo,
   tee, reducción) sigue la misma regla con **su propio código**, no con el de sus tubos: si los
   codos de unos tramos van con otro catálogo, nombra también sus códigos en `--tramos`; si no,
   toman el de su zona o el de la red para el `material` del accesorio (`docs/17` §14, F20-13d).
   La clave de la pieza horneada lleva el fabricante, la línea, el documento, la edición y la
   referencia de la fila: dos catálogos distintos dan dos piezas en la biblioteca compartida aunque
   la fila sea igual; el nivel de la asignación y el nombre del archivo no la cambian. Uno nuevo con la misma
   red, material y asignación reemplaza al anterior (la CLI lo avisa en `avisos`). Si el plan de
   la entrega lo traduces tú también, puedes **nombrar el catálogo en el plan** en vez de la CLI
   (F20-00f): `catalogos: [{"archivo", "red"}]` en la zona o `catalogo` en el tramo o accesorio,
   con la ruta relativa al plan (`skills/redes-ingesta/references/plan.md` §2.5). Da el mismo
   proyecto y los mismos errores; si el catálogo no vale, no entra nada del plan.
8. **Entrega el informe** (ver «Informe»).

## Referencias

| Para | Lee |
|---|---|
| Campos, unidades, valores admitidos y errores de `redes.catalogo/1` | `references/contrato.md` |
| Leer fichas en PDF, tablas y web; columnas; trampas (DN/DE, S/SDR/PN, pulgadas) | `references/fichas.md` |
| Ejemplo trabajado de PVC (Plastigama, NTE INEN 1373) | `references/ejemplo-pvc.md` |
| Ejemplo trabajado de PEAD (Pavco Wavin, NTP ISO 4427-2) | `references/ejemplo-pead.md` |

Los catálogos completos de los dos ejemplos están en `demo/catalogos/` y la prueba
`cargo test -p redes-cli --test catalogo` los valida con la CLI, junto con cada bloque JSON de los
ejemplos de esta skill.

## Reglas duras

1. **Nunca inventes un dato.** Si la ficha no lo da, `"no_publicado"`; nada de «valores típicos»
   (deflexión de 3°, tubos de 6 m, radio de 25·DE) sacados de otra ficha, de una norma que el
   fabricante no cita o de memoria.
2. **No derives un dato de otro.** No calcules el DI con DE − 2e, el SDR con 2S + 1, ni el PN con
   la fórmula de la norma: si la ficha da S y no SDR, el SDR es `"no_publicado"`. Tampoco
   multipliques un radio «25 veces el DE»: va como `{"veces_de": 25}`.
3. **Cada fila con su fuente.** `fuente` (documento, edición, URL) arriba y `referencia` (tabla,
   página, columna) en cada tubo y accesorio. Una fila sin referencia no entra.
4. **Una ficha, un catálogo.** No mezcles en un archivo dos fabricantes, dos líneas ni dos
   materiales. Dos ediciones distintas son dos catálogos.
5. **No elijas por el ingeniero.** Copia todas las clases y DN de la tabla que él te indique (o los
   que él pida); no descartes clases por «no hacer falta».
6. **Solo campos del contrato.** Un campo de más es `E_FMT_CAMPO`; el peso por metro, la
   ovalidad o el código de producto no van. La densidad del material sí (`densidad`, opcional),
   pero solo la que publica **esta** ficha: nunca «la densidad típica del PVC».

## Preguntar (no adivinar)

- **Qué ficha y qué edición**, si hay varias (PVC E/C, U/Z, Biax; PEAD PE80 o PE100).
- **Qué red** usa el catálogo (`agua` o `saneamiento`); el material no lo decide.
- **Si es para toda la red o para una zona o unos tramos** (un sector en PEAD dentro de una red de
  PVC, un barrio con otro fabricante). No lo deduzcas del trazado: si la zona no está en el plan,
  pide que la entrega la declare (`skills/redes-ingesta`, `plan.md` §2.5).
- **Si la columna «Diámetro nominal» es el exterior** cuando la ficha no lo dice y la norma
  tampoco lo deja claro (fichas.md §3.1).
- **Deflexión por junta, radio de curvatura, longitud o cota de inserción** cuando la ficha no los
  publica: pregunta si el ingeniero tiene otra hoja del mismo fabricante (manual de instalación).
  Si no, quedan `"no_publicado"` y lo dices.
- **Temperatura** de la columna de radio de curvatura si la ficha da varias (20 °C, 10 °C, 0 °C).
- **Filas marcadas** con asterisco u otra llamada que la ficha no explica en esa página.

## Informe al usuario

- ficha leída (documento, edición, URL), red y asignación (red, zona o tramos);
- filas copiadas (DN y clases) y accesorios;
- lo **no publicado** por campo (la CLI lo cuenta en `sin_dato`) y lo que se preguntó;
- conversiones de unidad hechas (MPa → bar, pulgadas → mm) y la lectura DN = DE si la hubo;
- el resultado de `redes importar catalogo` (y si reemplazó otro catálogo).
