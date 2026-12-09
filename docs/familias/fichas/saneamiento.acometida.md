# Acometida de alcantarillado (`saneamiento.acometida` · todos sus subtipos)

| Familia | Subtipo | Receta | Estado |
|---|---|---|---|
| `saneamiento.acometida` | `domiciliaria` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.acometida` | `comercial` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.acometida` | `industrial` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.acometida` | `colectiva` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |
| `saneamiento.acometida` | `pluvial` | sin receta | aprobada por el usuario el 09/12, tras el consejo del 30/11 |

> Orientación, no verificación (D20, D4). Los rangos son lo que se construye según las fuentes; nunca
> son valores por defecto ni reglas, y la app no corrige el diseño con ellos. Método: [LEEME](LEEME.md).
> Fuentes leídas el 30/11/2026; referencias [R#] en §9. Una ficha para los cinco subtipos: todos son el
> mismo tubo del predio al colector; cambian el usuario y el diámetro. La mayor parte de las fuentes
> habla de la domiciliaria.
>
> Decidido por el consejo (30/11), ratificado por el usuario el 09/12: la caja de inicio es un nodo
> `saneamiento.caja` (p. ej. subtipo `revision`) enlazado a la acometida, y la trampa de grasa es su
> propio objeto `saneamiento.trampa_grasa`. La acometida ya no lleva los atributos numéricos `caja` ni
> `trampa_grasa`, y sus subtipos `domiciliaria`, `industrial` y `comercial` ya no los piden.

## 1. Qué es

Tubería, con sus piezas, que lleva el agua residual (o pluvial) de un predio al colector público
[R1 «Conexión domiciliaria de alcantarillado», §3]; [R2 §3.17]; [R4 §1.8 «Conexiones domiciliarias»].
Empieza en una caja o registro en el límite del predio y termina en un accesorio de empalme sobre el
colector o en una caja del ramal [R1 §5.2]; [R2 §5.2.1.8, §5.2.3.11]; [R3 art. 144].

| Elemento (Perú) | Qué es | Fuente |
|---|---|---|
| Elemento de reunión | cámara de inspección (caja) | [R1 §5.2, p. 8] |
| Elemento de conducción | tubería con pendiente mínima de 15 por mil | [R1 §5.2] |
| Elemento de empalme o empotramiento | accesorio que permita la descarga en caída libre sobre la clave de la tubería | [R1 §5.2] |

Nombres: conexión domiciliaria o predial (Perú, Ecuador, Colombia), acometida (Colombia, España),
descarga domiciliaria o albañal (México).

## 2. Cuándo se usa y cuándo no

- **Cada predio o unidad de uso** tiene su elemento de inspección de fácil acceso para la empresa
  [R1 §5.1]; la conexión empieza con una caja de revisión o caja domiciliaria [R2 §5.2.3.11]; en
  Colombia, caja de inspección al inicio, que sirve también para controlar vertimientos
  [R3 art. 144.4].
- **Directa al colector o a un ramal:** en Ecuador puede ir al colector con una pieza especial
  estanca o a un ramal lateral en la acera (red terciaria) que descarga en un pozo; la elección es del
  proyectista [R2 §5.2.1.8–5.2.1.9]. En Perú, el ramal colector va en la vereda, y en pendiente fuerte
  hay una caja por lote; en pendiente suave, la conexión puede ser con cachimba, tee sanitaria o yee en
  lugar de la caja [R1 §4.8, p. 6].
- **Colectores grandes:** en Colombia, a colectores de más de 600 mm no se conecta directo: se hace una
  «manija de acometida múltiple» hasta el pozo de inspección [R3 art. 144.6].

**No es este subtipo:**

| Situación | Fuente | Clave del registro |
|---|---|---|
| La caja domiciliaria o de revisión del predio | [R2 §5.2.3.11]; [R1 §4.8] | `saneamiento.caja` · `revision`, como nodo enlazado a la acometida (P1) |
| La silla o la yee sobre el colector como objeto | [R3 art. 144.5]; [R5] | `comun.accesorio` · `silla` (ver P2) |
| El ramal colector en la vereda o acera que recoge varias conexiones | [R1 §3, §4.7]; [R2 §5.2.1.8] | `saneamiento.tuberia` · `ramal` |
| Trampa de grasa del predio | — | `saneamiento.trampa_grasa` |
| Acometida de agua potable | — | familia de agua (`tipo_acometida = agua_potable` existe en el enum: ver P3) |

**Pistas para el agente de ingesta:** tramo corto (pocos metros) entre un predio y un colector o ramal,
DN 100–160 mm, nota «conexión», «acometida», «CD», «albañal», «lateral». `industrial` o `comercial` si
la entrega dice el uso o trae trampa de grasa (que va como objeto `saneamiento.trampa_grasa`);
`colectiva` si sirve a varios usuarios; `pluvial` si lleva solo agua lluvia. Si la entrega no lo dice, el agente **pregunta** el uso; no lo deduce del
diámetro. Si la entrega trae la caja del predio, el agente crea el nodo `saneamiento.caja` y enlaza
la acometida a él; no la cuenta como atributo.

## 3. Partes y materiales reales

| Parte (componente del despiece, D24) | Material habitual | Variantes | Fuente |
|---|---|---|---|
| Caja o registro de inicio | concreto o mampostería, sección mínima 0,6 × 0,6 m (Ecuador) | caja plástica de 315 o 400 mm (PVC o PE) | [R2 §5.2.3.11]; [R6] |
| Tubería (albañal) | la de las tuberías de la red; PVC con junta espiga–campana y anillo elastomérico | serie 25, 20 o 16,5 (SN 2, 4, 8) | [R4 §4.2.19]; [R5 pp. 1, 3–4] |
| Codo de 45° | PVC inyectado espiga–campana | con una o dos campanas | [R5 pp. 2, 4, 6] |
| Silla (silleta) sobre el colector | PVC para cementar, con campana | silla tee, silla yee; yee o tee-yee de tres campanas en obra nueva; caja de empalme en tubería de concreto | [R3 art. 144.5]; [R5 pp. 4, 6–7] |
| Envoltura de concreto | concreto, cuando no se cumple la separación con el agua potable | — | [R4 §4.2.19] |

## 4. Rangos habituales

**Diámetro y pendiente de la conexión:**

| País | Diámetro mínimo | Pendiente mínima | Fuente |
|---|---|---|---|
| Perú | 100 mm | 15 por mil | [R1 §5.2, §5.4] |
| Ecuador (código nacional) | 0,10 m sanitario; 0,15 m pluvial | 1 % | [R2 §5.2.1.7] |
| Quito (EMAAP-Q) | 0,15 m (mayores si se justifica) | 2 % | [R4 §4.2.19] |
| Colombia | 140 mm interno real | 2 % | [R3 art. 144.1–144.2] |
| México (MAPAS 2019 citado por [R5]) | 160 mm recomendado; 110 mm en casos aislados | 0,01 m/m (160 mm); 0,02 m/m (110 mm) | [R5 pp. 1–2] |

**Empalme con el colector:**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Por dónde entra | por la parte media superior del colector; como mínimo las claves al mismo nivel (Colombia) | [R3 art. 144.3] |
| Por dónde entra | descarga en caída libre sobre la clave (Perú) | [R1 §5.2] |
| Ángulo | ramal a 45° que desemboca en la parte superior del colector en el sentido del flujo (Quito) | [R4 §4.2.19] |
| Ángulo | 45° respecto del eje vertical del colector y 45° en planta respecto de su eje (México; MAPAS 2019 citado por [R5]) | [R5 p. 2, ilustración 1] |
| Silla para colector de 200 / 250 / 315 mm con albañal de 160 mm; 200 × 110 mm | medidas de catálogo | [R5 pp. 6–7] |

**Ubicación y profundidad:**

| Medida | Según la fuente | Fuente |
|---|---|---|
| Distancia al límite lateral del lote | ≥ 1,20 m del límite izquierdo o derecho (Perú) | [R1 §5.3] |
| Profundidad en la línea de fábrica | ≥ 0,60 m (Quito) | [R4 §4.2.19] |
| Paso bajo el agua potable | ≥ 0,15 m por debajo; si no, envoltura de concreto (Quito) | [R4 §4.2.19] |
| Ramal colector en la vereda | en el eje de la vereda o a 0,50 m del límite de propiedad; separación máxima entre cajas 20 m (Perú) | [R1 §4.7, §4.8] |
| Ramal lateral (red terciaria) | Ø ≥ 150 mm (Ecuador) | [R2 §5.2.1.8] |
| Caja domiciliaria | ≥ 0,6 × 0,6 m; profundidad la necesaria (Ecuador) | [R2 §5.2.3.11] |
| Caja plástica de 315 mm | 3 entradas (1 de 160 y 2 de 110 mm), salida de 160 mm, en doble tee | [R6 p. 15] |
| Caja plástica de 400 mm | 3 entradas (1 de 200 y 2 de 160 mm), salida de 200 mm, en doble tee | [R6 p. 15] |
| Colector mínimo para conectar | 200 mm (México, producto) | [R5 p. 2] |

## 5. Cómo se construye

**Con silleta** (la más común; también para agregar conexiones en redes en operación) [R5 p. 6]:
perforar el colector, limpiar y cementar la silleta, poner el codo de 45° espiga–campana y unir el
albañal; juntas con lubricante en las campanas con anillo. **En obra nueva**, yee de tres campanas con
codo de 45°, o tee-yee de tres campanas que ya trae la derivación [R5 p. 7]. Según [R5 p. 2], la unión entre
albañal y colector es hermética. Cuando la conexión no puede pasar 0,15 m bajo el agua potable,
se envuelve en concreto [R4 §4.2.19]. Las cajas plásticas piden suelo de 16 t/m² de capacidad o la
estructura de anillo y tapa de concreto del detalle del fabricante [R6 p. 15].

## 6. Qué datos debe traer el diseño

| Dato | Atributo del registro | Obligatorio para dibujar | Si falta |
|---|---|---|---|
| Trazado (predio → colector) con cotas de los extremos | geometría del tramo | sí | sin trazado no hay acometida |
| Tipo | `tipo_acometida` (enum: agua_potable, alcantarillado, pluvial) | sí (requerido) | `—` |
| Diámetro nominal | `diametro_nominal` | sí | `—`; nunca el mínimo de la norma |
| Material | `material` | sí | `—` |
| Pendiente | `pendiente` | no (sale de las cotas si vienen) | se muestra la de las cotas; si no hay cotas, `—` |
| Caja de inicio | nodo `saneamiento.caja` (p. ej. `revision`) enlazado a la acometida; no es atributo | no | sin nodo, no hay caja en la vista |
| Trampa de grasa | objeto `saneamiento.trampa_grasa`; no es atributo | no | sin objeto, no hay trampa |
| Usuarios y entradas (colectiva) | `numero_usuarios`, `numero_entradas` | no | `—` |
| Predio | `usuario` | no | `—` |
| Accesorio de empalme (silla tee, silla yee, yee, tee-yee, caja de empalme) | **no existe** | no | — (ticket P2) |
| Ángulo de entrada al colector | **no existe** | no | — (ticket P2) |
| Profundidad en la línea de fábrica | **no existe** (sale de la cota del extremo) | no | `—` |

## 7. Medidas de la receta: clase y origen

No hay receta de Blender. La acometida es un enlace (`TopoRole::Link`): se dibuja como cualquier tramo,
un tubo paramétrico con su DN si se ve grande y una línea si no (`dibujar_tramo` en `view.rs`); la
receta `build_pipe` es solo de `saneamiento.tuberia`.

| Parámetro del dibujo | Origen hoy | Clase | Valor | ¿Cae en lo que se construye? | Fuente |
|---|---|---|---|---|---|
| Diámetro del tubo | `diametro_nominal` | dato del diseño | — | — | [R1 §5.4]; [R2 §5.2.1.7]; [R3 art. 144.1]; [R4 §4.2.19] |
| Trazado y pendiente | geometría y cotas del tramo | dato del diseño | — | — | — |
| Material | `material` | dato del diseño | — | — | [R4]; [R5] |
| Caja de inicio | no es parte de la acometida: se dibuja como su nodo `saneamiento.caja` | dato del diseño | — | — | [R2 §5.2.3.11]; [R3 art. 144.4] |
| Silla o yee y codo de 45° | no se dibujan | forma de catálogo | — | — | [R5] |
| Envoltura de concreto | no se dibuja | adaptable al sitio | — | — | [R4 §4.2.19] |

## 8. Qué cambia en la receta (tickets propuestos)

| # | Diferencia con la obra real | Fuente | Propuesta |
|---|---|---|---|
| P1 | La caja de inicio era un número (`caja`) en la acometida y también una familia (`saneamiento.caja` · `revision`) | [R2 §5.2.3.11]; [R3 art. 144.4] | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. La caja es un nodo `saneamiento.caja` enlazado a la acometida; el atributo `caja` se quitó |
| P2 | El accesorio de empalme y su ángulo no existen | [R3 art. 144.5]; [R4 §4.2.19]; [R5] | atributos `accesorio_empalme` (silla_tee, silla_yee, yee, tee_yee, caja_empalme) y `angulo_entrada`; el accesorio como pieza de catálogo del fabricante (D22), sobre el colector |
| P3 | El enum `tipo_acometida` incluye `agua_potable` en una familia de saneamiento | — | quitar `agua_potable` del enum o confirmar que es a propósito |
| P4 | No hay dibujo de la entrada al colector (por la clave, a 45°) | [R1 §5.2]; [R3 art. 144.3]; [R4]; [R5] | receta pequeña de silla + codo en el extremo del colector, con la forma del catálogo elegido |
| P5 | `caja` y `trampa_grasa` eran números sin unidad ni significado claro | — | cerrado: decidido por el consejo (30/11), ratificado por el usuario el 09/12. Atributos quitados; la caja y la trampa son objetos de sus familias |

## 9. Fuentes citadas

| Ref. | Documento | Entidad, país | Edición o fecha | Partes leídas | URL |
|---|---|---|---|---|---|
| R1 | Norma OS.070 Redes de aguas residuales, Reglamento Nacional de Edificaciones | Ministerio de Vivienda, Perú (copia difundida por ICG) | versión 2009 (D.S. 010-2009-VIVIENDA según el nombre del archivo; la copia no lleva fecha impresa) | §3 definiciones (p. 2), §4.7 (p. 5), §4.8 (pp. 6–7), §5 Conexión predial (pp. 7–8), anexo 4 (p. 14) | https://cdn-web.construccion.org/normas/rne2012/rne2006/files/titulo2/03_OS/RNE2009_OS_070.pdf |
| R2 | CPE INEN 5 Parte 9-1:1992 | INEN, Ecuador | primera edición, 1992 (copia de Public.Resource.Org) | octava parte, §3.9, §3.17, §3.32 (pp. impresas 181–183); §5.2.1.7–5.2.1.9 (p. 189); §5.2.3.11 (p. 192) | https://dn790000.ca.archive.org/0/items/ec.cpe.5.9.1.1992/ec.cpe.5.9.1.1992.pdf |
| R3 | Resolución 0330 de 2017 (RAS) | Ministerio de Vivienda, Ciudad y Territorio, Colombia | 08/06/2017, texto compilado | art. 144 | https://normas.cra.gov.co/gestor/docs/resolucion_minviviendact_0330_2017.htm |
| R4 | Normas de diseño de sistemas de alcantarillado para la EMAAP-Q | EMAAP-Q, Quito, Ecuador | 2009, primera edición | §1.8 definiciones; §4.2.19 Conexiones domiciliarias (p. 48) | https://www.aguaquito.gob.ec/Alojamientos/PROYECTO%20LA%20MERCED/ANEXO%202%20NORMAS_ALCANTARILLADO_EMAAP.pdf |
| R5 | Descargas domiciliarias en tuberías de PVC para alcantarillado serie métrica (hoja de especificaciones técnicas) | Amanco Wavin, México | © 2024 | pp. 1–8 | https://mediahub.wavin.com/m/450a1569031e08f6/original/Ficha-Te-cnica-Descargas-alcantarillados.pdf |
| R6 | Manual técnico Cámaras y cajas de inspección NOVACAM | Pavco Wavin, Colombia | edición de marzo de 2026 (reemplaza la de diciembre de 2023) | cajas de inspección de 400 y 315 mm (pp. 15–16) | https://pavcowavin.com.co/download/219 |

**Fuentes pendientes:**

- La ficha de la silla de Pavco Wavin Perú (NTP ISO 4435) y la de la tee-yee de Wavin aparecieron en la
  búsqueda pero no se leyeron.
- MAPAS 2019 (CONAGUA): [R5] lo cita para el diámetro, la pendiente y los ángulos; el original no se
  leyó, así que esas cifras se atribuyen a la hoja del fabricante.
- Plastigama (Ecuador): no se halló ficha abierta de sillas o yees de alcantarillado.
- RAS art. 172 (trampas de grasa) no se leyó para `industrial` y `comercial`.
