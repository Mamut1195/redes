# Contrato `redes.catalogo/1`

Un archivo JSON por ficha técnica (fabricante + línea + material + edición). Lo valida
`redes importar catalogo --archivo X --red agua|saneamiento` (`crates/redes-core/src/catalogue.rs`).
**Todos los campos son obligatorios** salvo los marcados como opcionales. Un campo ausente, `null`
o un texto vacío es `E_CATALOGO_FALTA`, y el mensaje dice cuál y en qué fila.

## 1. Cabecera

| Campo | Tipo | Qué es |
|---|---|---|
| `schema` | `"redes.catalogo/1"` | otra versión → `E_FMT_VERSION`; otro contrato → `E_FMT_UNSUPPORTED` |
| `fabricante` | texto | como lo escribe la ficha (p. ej. `"Plastigama Wavin (Orbia), Ecuador"`) |
| `linea` | texto | nombre de la línea o producto de la ficha |
| `norma` | texto | la norma que **la ficha** cita (`"NTE INEN 1373"`, `"NTP ISO 4427-2"`, `"AWWA C900"`) |
| `material` | lista cerrada | `pvc`, `pead`, `hierro_ductil`, `hormigon`, `prfv`, `acero`, `polipropileno` |
| `trazado` | lista cerrada | `flexible` (el tubo se curva con `radio_curvatura_min`, sin codos: PEAD) o `rigido` (gira con un codo del catálogo o con `deflexion_junta_grados`: PVC, hierro dúctil, hormigón). Lo dice la ficha o el ingeniero, no se deduce del material (D22, F20-00d) |
| `unidad_dn` | lista cerrada | unidad de los `dn`: `mm` o `pulgadas` (las medidas siempre en mm o m) |
| `fuente.documento` | texto | título del documento y número de páginas |
| `fuente.edicion` | texto | edición, revisión o fecha que imprime la ficha (`"Rev.: 2021-11-07"`) |
| `fuente.url` | texto, opcional | de dónde se bajó |
| `red` | `agua` o `saneamiento`, opcional | solo si la ficha o el ingeniero dicen para qué red es la línea; no se deduce de la presión ni del material. Si está y no coincide con `--red` de `importar catalogo` o de `biblioteca hornear --catalogo`, sale `E_CATALOGO_RED` (consejo de F20-13, Q3) |
| `densidad` | objeto, opcional | la densidad del material **si la ficha la publica**: `{"valor": 1.40, "unidad": "t/m3", "referencia": "p. 2, propiedades del material"}`. `unidad` es `t/m3` o `kg/m3` (otra → `E_CATALOGO_VALOR`; no conviertas libras ni g/cm³ de memoria: copia la que dé la ficha y, si es otra, déjala fuera); `valor` > 0; `referencia`, la tabla o página. Si la ficha no la da, **omite el campo**: no la saques de otra ficha, de un libro ni de la memoria (D26). Con ella, `cantidades --grupo despiece` pesa los componentes de ese material de las piezas horneadas con este catálogo (§5); sin ella, su peso es `—` (F15-11c) |
| `tubos` | lista | una fila por DN y clase (§2); dos filas con el mismo DN y clase → `E_CATALOGO_DUPLICADO` |
| `accesorios` | lista | los accesorios de la ficha (§3); `[]` si la ficha no tiene ninguno (declarado, no omitido) |

## 2. Tubos (una fila por DN y clase)

Una **medida** es un número en la unidad del nombre del campo, `"no_publicado"` (la ficha no lo da)
o `"no_aplica"` (no existe para ese tubo o junta).

| Campo | Tipo | Qué es |
|---|---|---|
| `dn` | número | diámetro nominal en `unidad_dn` |
| `clase` | texto | la clase como la nombra la ficha (`"S 10 (1,25 MPa)"`, `"PE 100 SDR 11 (S 5, PN 16)"`) |
| `diametro_exterior_mm` | número | DE en mm; obligatorio y numérico (sin él no hay tubo que dibujar) |
| `diametro_interior_mm` | medida | DI en mm, solo si la ficha lo publica |
| `espesor_mm` | medida | espesor de pared en mm (si la ficha da mínimo y medio, el mínimo, y dilo en `referencia`) |
| `sdr` | medida | relación DE/e **publicada**; no la calcules |
| `serie_s` | medida | serie S publicada (ISO 4065); no la calcules |
| `pn_bar` | medida | presión nominal en bar (1 MPa = 10 bar exactos) |
| `longitud_m` | medida | longitud de fabricación del tubo en m |
| `juntas` | lista cerrada, ≥ 1 | `elastomerica` (espiga-campana con anillo de caucho), `cementada` (cemento solvente), `termofusion`, `electrofusion`, `brida`, `mecanica`, `roscada` |
| `deflexion_junta_grados` | medida | deflexión admisible por junta, en grados, 0 ≤ d < 90 (`no_aplica`: la junta no deflecta, y `validar` lo lee como 0°) |
| `radio_curvatura_min` | medida o `{"veces_de": N}` | radio mínimo de curvatura del tubo: metros, o el múltiplo del DE tal como lo publica la ficha |
| `referencia` | texto | tabla, página y columna de donde sale la fila; conversiones y lecturas hechas |

**Espesor o diámetro interior** (F20-00e): cada fila publica al menos uno de los dos. Uno solo puede ser
`no_publicado` (el PEAD suele dar DE y espesor, no DI); los dos declarados sin dato son
`E_CATALOGO_FALTA` («tubos[4] (DN 110, …): `espesor_mm` y `diametro_interior_mm` declarados sin dato»).
En resumen, son **obligatorios con valor**: `dn`, `clase`, `diametro_exterior_mm`, `juntas` y
`espesor_mm` o `diametro_interior_mm`; en un accesorio, `tipo`, `angulo_grados` si es codo y `dn` y
`junta` de cada boca. **Admiten un hueco declarado** (`no_publicado`/`no_aplica`, se muestra `—`):
`longitud_m`, `sdr`, `serie_s`, `pn_bar`, `deflexion_junta_grados`, `radio_curvatura_min` e
`insercion_mm`. El radio de curvatura se copia como lo publica la ficha: metros o `{"veces_de": N}`.

Coherencia (si no, `E_CATALOGO_VALOR`): números finitos y positivos; DI < DE; 2·e < DE. Un valor
fuera de las listas cerradas, o un texto donde va un número (`"aprox. 2"`), también es
`E_CATALOGO_VALOR`. La CLI **no** comprueba DE − 2e = DI ni SDR = DE/e: las tolerancias son del
fabricante y la app no corrige.

### 2.1 Geometría de la junta (opcional, D106, F24-25a)

Si la ficha la publica, cada fila de tubo puede llevar la forma de su espiga-campana. Cada campo es
un **dato con fuente**: `{"valor": N, "unidad": "mm", "referencia": "tabla y página"}`, y el del
anillo admite además `"material"` (texto, como lo escribe la ficha: `"EPDM"`). Si la ficha no lo
da, **omite el campo** (no hay `no_publicado` aquí): la receta dibuja su proporción en ámbar.

| Campo | Unidad | Qué es |
|---|---|---|
| `insercion` | `mm` | profundidad de inserción de la espiga en la campana |
| `campana` | `mm` | diámetro exterior de la campana |
| `anillo` | `mm` | sección (diámetro de la cuerda) del anillo de caucho; `material` opcional |

Un dato sin `valor` numérico, sin `unidad`, en otra unidad (`"in"`: no se convierte) o sin
`referencia`, o con una clave que no es `valor`, `unidad`, `referencia` ni `material`, es
`E_FMT_CAMPO` y el mensaje nombra la fila y la clave: «tubos[9] (DN 110, S 16 (0,80 MPa)):
`campana` sin `unidad` (va en mm)». Un valor ≤ 0 es `E_CATALOGO_VALOR`.

## 3. Accesorios

| Campo | Tipo | Qué es |
|---|---|---|
| `tipo` | lista cerrada | `codo` (2 bocas), `tee` (3), `yee` (3), `cruz` (4), `reduccion` (2), `union` (2), `tapon` (1), `adaptador` (2) |
| `angulo_grados` | número | obligatorio en un `codo` (0 < a ≤ 180); opcional en los demás |
| `bocas` | lista | exactamente las del tipo; cada una con `dn` (número), `junta` (lista cerrada de §2) e `insercion_mm` (medida: cota de inserción o profundidad de campana) |
| `referencia` | texto | página y nombre del accesorio en la ficha |

Una reducción lleva sus dos DN en sus bocas (la mayor primero, como la ficha: «110 a 63»).

## 3.1 Bridas (opcional, D106, D112, D116, F24-25a)

`bridas` es una lista opcional, una fila por DN y taladrado. Sirve para contar pernos, tuercas,
arandelas y empaques de cada unión bridada (D112, D113: la tornillería es de la unión y se cuenta
una vez) y para dibujarlos con su medida. Sin `bridas`, el catálogo sigue siendo válido y esas
piezas salen «—».

| Campo | Tipo | Qué es |
|---|---|---|
| `dn` | número, obligatorio | DN en `unidad_dn` |
| `taladrado` | texto, obligatorio | norma y clase del taladrado como las escribe la fuente (`"EN 1092-1 PN 10"`, `"ISO 7005-2 PN 16"`, `"ASME B16.5 Clase 150"`) |
| `referencia` | texto, obligatorio | tabla y página de la fila |
| `numero_pernos` | dato, `u` | pernos por unión (número entero) |
| `diametro_pernos` | dato, `mm` | diámetro nominal del perno (M20 → 20); `material` opcional |
| `largo_pernos` | dato, `mm` | largo del perno |
| `tuercas_por_perno` | dato, `u` | tuercas por perno (entero) |
| `arandelas_por_perno` | dato, `u` | arandelas por perno (entero) |
| `circulo_pernos` | dato, `mm` | diámetro del círculo de pernos |
| `diametro_agujeros` | dato, `mm` | diámetro de los agujeros de la brida |
| `diametro_brida` | dato, `mm` | diámetro exterior de la brida |
| `empaque` | dato, `mm` | espesor del empaque; `material` opcional |
| `cara_a_cara` | dato, `mm` | cara a cara de la válvula bridada de ese DN y taladrado, si la ficha lo da |

Cada **dato** es `{"valor", "unidad", "referencia"}` y, opcional, `material` (texto) cuando la fuente
nombra el material de la pieza (pernos, empaque), igual que en §2.1:
sin unidad, en otra unidad o sin referencia es `E_FMT_CAMPO` con fila y clave («bridas[0] (DN 150,
EN 1092-1 PN 10): `numero_pernos` sin `unidad` (va en u)»); un valor ≤ 0 o un conteo no entero
(«8,5 pernos») es `E_CATALOGO_VALOR`; dos filas con el mismo DN y taladrado,
`E_CATALOGO_DUPLICADO`; una fila sin `dn`, `taladrado` o `referencia`, `E_CATALOGO_FALTA`. Lo que la
fuente no da se omite: nunca un «valor típico».

**Cómo se usa (F24-25b).** Cada unión bridada del proyecto busca su fila por el DN y el `taladrado`
que el plan declara en la pieza o en el tramo (`attrs.taladrado`, escrito como aquí; mayúsculas y
espacios no cuentan): primero en el catálogo de la pieza, luego en la norma de bridas del usuario.
Pernos = `numero_pernos`; tuercas y arandelas = pernos × `tuercas_por_perno` o
`arandelas_por_perno`; un empaque por unión con su espesor. Cada campo que falta sale «—» en la lista
de materiales y `redes validar` lo nombra en `pieza_sin_especificacion`. El anillo de una boca
elastomérica de un accesorio sale del `anillo` de la fila del tubo (§2.1).

**La norma de bridas del usuario (D116).** Redes no trae ninguna tabla de bridas. Si el catálogo del
fabricante no publica el taladrado, el usuario trae su norma y tú la copias como **otro archivo**
`redes.catalogo/1` con `bridas` y con `tubos: []` y `accesorios: []`. La cabecera dice de qué
documento sale (`fabricante`: quien la publica, `linea` y `norma`: la norma y su edición); `material`
y `trazado` son los de la línea a la que sirve. Se importa igual (`redes importar catalogo --archivo
bridas.catalogo.json --red agua`) y queda **junto** al catálogo de la línea: no lo reemplaza, ningún
tubo ni accesorio se busca en ella, y otra norma de bridas de la misma red, material y asignación
reemplaza a la anterior. El informe de la importación dice cuántas filas trae en `bridas`.

Ejemplo de forma (las cifras son las que usó el piloto de SolidCraft, `skills/redes-modelado/
references/solidcraft.md`; en un proyecto se copian de la norma que trae el usuario, con su tabla y
página):

```json
{
  "schema": "redes.catalogo/1",
  "fabricante": "Norma de bridas que trae el usuario (ejemplo de forma)",
  "linea": "Taladrado PN 10",
  "norma": "EN 1092-1",
  "material": "hierro_ductil",
  "trazado": "rigido",
  "unidad_dn": "mm",
  "fuente": { "documento": "ejemplo de forma: cifras del piloto SolidCraft (F24-30)", "edicion": "09/12" },
  "tubos": [],
  "accesorios": [],
  "bridas": [
    {
      "dn": 150,
      "taladrado": "EN 1092-1 PN 10",
      "referencia": "ejemplo: tabla y página de la norma del usuario",
      "numero_pernos": { "valor": 8, "unidad": "u", "referencia": "ejemplo: piloto, 8×M20" },
      "diametro_pernos": { "valor": 20, "unidad": "mm", "referencia": "ejemplo: piloto, M20" },
      "circulo_pernos": { "valor": 240, "unidad": "mm", "referencia": "ejemplo: piloto" },
      "diametro_agujeros": { "valor": 22, "unidad": "mm", "referencia": "ejemplo: piloto" },
      "diametro_brida": { "valor": 285, "unidad": "mm", "referencia": "ejemplo: piloto" }
    }
  ]
}
```

## 4. Errores

| Código | Cuándo |
|---|---|
| `E_FMT_PARSE` | JSON ilegible |
| `E_FMT_VERSION` / `E_FMT_UNSUPPORTED` | otro `schema` |
| `E_FMT_CAMPO` | un campo que no es del contrato (peso por metro, ovalidad, código de producto); un dato de junta o de brida (§2.1, §3.1) sin valor, sin unidad, en otra unidad o sin referencia, con la fila y la clave |
| `E_CATALOGO_FALTA` | campos ausentes, `null` o vacíos: «tubos[9] (DN 110, S 16 (0,80 MPa)): falta `espesor_mm`» (lista hasta 8 y cuenta el resto); con `densidad`, «falta `densidad.referencia`» |
| `E_CATALOGO_VALOR` | valor fuera de lista, texto donde va número, número no positivo (también `densidad.valor`), unidad de densidad que no es `t/m3` ni `kg/m3`, DI ≥ DE, bocas que no son las del tipo |
| `E_CATALOGO_DUPLICADO` | dos filas de tubo con el mismo DN y clase, o dos bridas con el mismo DN y taladrado |
| `E_CATALOGO_RED` | el catálogo declara `red` y `--red` pide otra |
| `E_CATALOGO_ASIGNACION` | `--zona` que el plan no declara; `--tramos` (o el `catalogo` de un objeto del plan) con un código que no existe, de otra red o con otro material |
| `E_ARG_INVALID` | `--red` que no es `agua` ni `saneamiento` |

## 5. Lo que hace la CLI con él

`--dry-run` valida e informa sin escribir. Sin él, el proyecto guarda el catálogo entero en
`catalogos` con su **asignación** (F20-00e), que la dice la entrega y nunca la app:

| Opción | Nivel | Qué tramos lo usan |
|---|---|---|
| (ninguna) | `red` | los de la red (`--red`) con el material del catálogo |
| `--zona "Sector PEAD"` | `zona` | los de esa zona del plan (`zonas` de `redes.plan/1`, por códigos o polígono) con ese material |
| `--tramos TB-07,AX-03` | `tramos` | esos tramos y accesorios; cada uno debe existir, ser de la red y declarar el material del catálogo |

Un tramo toma el de su tramo, si no el de su zona y si no el de su red y material. Uno nuevo con la
misma red, material y asignación reemplaza al anterior, con aviso; un tramo nombrado otra vez en
`--tramos` deja el catálogo que tenía. La asignación de un tramo con otro material, o de un tramo
en dos zonas con catálogo del mismo material, no se resuelve: el tramo queda sin catálogo con el
motivo y una entrada en `fuentes` (`formato: "catalogo"`); `redes validar` lo informa como
`zona_catalogo_doble`. El informe trae `sin_dato`: cuántas filas declaran cada campo como no
publicado o no aplicable; la app los muestra como `—` en las tablas y, en la pieza horneada del
inspector, como «no publicado por el fabricante» (F20-00f). Si el catálogo trae `densidad`, el
informe la repite en `densidad`.

**Peso (F15-11c, D26).** Redes no tiene tabla de densidades. Un componente de volumen (`m3`) del
despiece de una pieza **horneada con este catálogo** (su línea de fuente empieza por «catálogo
fabricante · línea») y del **material del catálogo** se pesa con la `densidad` del catálogo, y su
fila dice la fuente «catálogo fabricante · línea; documento (edición); referencia». Los demás
componentes (el caucho de la junta, el hierro de una tapa) no la toman: su peso es `—` salvo que
el despiece de una pieza propia declare la suya (skill `redes-modelado`). Si el despiece de la
pieza también declara una densidad, manda la del catálogo (D40).

La misma asignación puede venir **en el plan** (F20-00f): una zona con `catalogos: [{"archivo":
"x.catalogo.json", "red": "agua"}]` equivale a `--zona`, y un tramo o accesorio con `catalogo:
"x.catalogo.json"` a `--tramos` (los que nombran el mismo archivo en la misma red, juntos). Las
rutas son relativas al plan; un catálogo que no vale hace fallar el plan entero con su código.
