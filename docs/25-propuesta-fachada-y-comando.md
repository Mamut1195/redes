# 25 — Fachada única y canal de comandos (propuesta de diseño, F15-13 y F15-14)

Estado: **propuesta del consejo, aprobada por el usuario el 04/12/2026 con las respuestas de D46**. Sin código: D33
pide que estos dos tickets empiecen por una propuesta escrita que revisa el usuario. Nada de lo que
sigue se programa hasta que la apruebe. Las cifras son del árbol en `66ea891` (tras F15-09), leídas
con Codegraph y `grep`; no se compiló nada.

Marco que no se toca: la app no calcula (D4) ni edita el diseño (D12; el panel «Parámetros» ya se
retiró el 27/11), la versión gratuita es la app compilada y la CLI `redes` (D23), el MCP es de pago y
no se construye, los agentes hablan con la CLI por `redes.envelope/1`, la revisión no identifica a
nadie (D2, D43) y antes de la v1 el formato no se migra (D10).

---

## 1. El problema, con cifras

### 1.1 Demasiadas puertas al núcleo

| Medida | Valor | Dónde |
|---|---|---|
| Módulos públicos de `redes-core` | 68 `pub mod` (8 tras la feature `demos`) y un `prelude` | `crates/redes-core/src/lib.rs:23-101` |
| Uso del `prelude` fuera del núcleo | 0 | `lib.rs:104`, sin importadores |
| Módulos del núcleo que usa la CLI | 39, por 115 rutas distintas `redes_core::…` | `crates/redes-cli/src/*.rs` |
| Módulos del núcleo que usa la app | 50, por 134 rutas distintas | `crates/redes-app/src/*.rs` |
| Módulos distintos que usan entre las dos | 56 (la auditoría del 27/11 contaba 21 y ~80 rutas) | — |
| Módulo más importado | `biblioteca` desde la CLI (30 usos); `model` desde la app (47) | — |

La superficie crece con cada ticket: cualquier función `pub` de cualquier módulo es API de hecho, y
renombrar en inglés (D13) o partir un módulo (F15-03, F15-04) rompe dos crates.

### 1.2 Mutaciones por muchos caminos

`Project::commit` (`model.rs:800`) es lo único que sube `revision` y escribe el journal; tiene **32
llamadores** (Codegraph), y el journal guarda una cadena libre (`JournalEntry.command: String`,
`model.rs:525-533`): `"objeto.observar PZ-3 #2"`, `"ui.modelo"`, `"importar plan"`. No se puede
releer qué se hizo con qué argumentos.

| Quién muta | Cómo | Deshacer | Journal |
|---|---|---|---|
| Revisión desde la app (observar, cerrar, aprobar) | copia + `commit_edit` (`redes-app/src/observaciones.rs:18-32`, `main.rs:847-851`) | sí | sí (lo escribe `revision.rs:245/275/304/321`) |
| Modelo desde el inspector | copia + `aplicar_a` + `anclar_conexiones` + `commit("ui.modelo")` + `commit_edit` (`main.rs:1008-1028`) | sí | sí, dos entradas si hubo anclas (`biblioteca.rs:2397`) |
| Superficie de referencia desde la app | `Arc::make_mut` + `commit` (`surfaces_panel.rs:135-142`) | **no** | sí |
| Aspecto del terreno | `Arc::make_mut` al guardar (`main.rs:441-443`) | **no** | **no** |
| `proyecto aprobar` (CLI) | `p.estado = Aprobado` y la regla de pendientes/observados **en la CLI** (`redes-cli/src/main.rs:950-990`) | — | sí |
| `biblioteca aplicar` (CLI) | `biblioteca::aplicar` + bucle de `anclar_conexiones` repetido del de la app (`main.rs:887-921`) | — | sí |
| `biblioteca hornear` (CLI) | asigna `modelo` campo a campo (`hornear.rs:456-467`) y `commit` | — | sí |
| `validar --guardar`, `superficie referencia/quitar`, `importar *` | cada módulo a su manera (`validar.rs:65`, `superficie.rs:75`, `ingest.rs:1482/1711`, `survey.rs:344`, `orthophoto.rs:695`, `catalogue.rs:534`, `reimportar.rs:163`) | — | sí |

Además:

- **Guardado repartido en la CLI**: 6 llamadas a `project_io::save` (`main.rs:669, 749, 922, 1065`,
  `hornear.rs:499`, `validar.rs:66`) y una lista a mano de qué comandos escriben (`fn mutates`,
  `main.rs:1542-1554`, más `observaciones::muta` y `superficie::mutates`). Un comando nuevo que se
  olvida de esa lista no guarda.
- **`--dry-run` hecho de tres formas**: copia en memoria (`importar`, `main.rs:1883-1887`), rama
  `if dry` antes de escribir (`proyecto aprobar`, `superficie`) o no hacer `commit` (`superficie.rs:74`).
  `dry` aparece 111 veces en `redes-cli/src`.
- **Reglas del dominio en la CLI**: «aprobar el proyecto exige cero pendientes y cero observados»
  vive en `main.rs:953-990`. La app no tiene ese botón (F18-02 lo pide «con los mismos códigos
  `E_*` y journal que la CLI») y hoy tendría que copiar la regla.
- **Deshacer solo en la app y no en todo**: `undo::History` (F14-08) se alimenta solo desde
  `commit_edit`; dos de las cuatro mutaciones de la app no pasan por ahí.
- **E/S aún en el núcleo** (F15-08b): `survey::import_terrain`, `las::is_las`,
  `orthophoto::import_orthophoto`, exportadores, persistencia, `biblioteca`/`bake`, reloj en
  `model::ahora_utc`. Las importaciones abren rutas dentro de la función que muta el proyecto.

### 1.3 Lo que esto impide

- F18 (revisión completa en la app) duplicaría en la app cada orquestación de la CLI.
- Un agente no puede mandar varias acciones de revisión en una sola llamada ni releer del journal
  qué hizo otro.
- El futuro MCP de pago tendría que llamar a 56 módulos o a la CLI por texto.
- No hay forma estructural de garantizar D4: `Project::add_node`, `remove`, `node_by_code_mut` y los
  campos `pub` de `Node`/`Link` están abiertos a la CLI y a la app (F15-02).

---

## 2. Opciones

### 2.1 La fachada (F15-13)

**A. Módulo `redes_core::api`.** Un solo módulo que reexporta los tipos que la CLI y la app
necesitan (`Project` de solo lectura, `Dato`, `Envelope`, `RedesError`, escena, cámara…) y ofrece
funciones de caso de uso: `api::abrir`, `api::guardar`, `api::validar`, `api::perfil`,
`api::cantidades`, `api::acta`, `api::exportar_*`, `api::escena`… El resto de módulos pasa a
`pub(crate)` poco a poco. La E/S que hoy abre rutas dentro del núcleo se lleva a puertos (traits
`Lector`/`Escritor` o `Read`/`Write`) solo donde la fachada lo pida (F15-08b).
- A favor: un crate, nada que versionar aparte; `pub(crate)` cierra de verdad; migración por
  importaciones, mecánica.
- En contra: `redes-core` sigue siendo grande; la disciplina la sostiene una prueba de CI.

**B. Objeto `api::Sesion`.** Lo de A, más un tipo que es la única manera de cambiar un proyecto:
`Sesion { proyecto: Arc<Project>, historial: Option<History>, identidad: Option<String> }` con
`aplicar(&mut self, Comando)`, `deshacer`, `rehacer` y `proyecto() -> &Project`. La CLI abre una
sesión corta (sin historial) por invocación; la app, una larga con historial de 20 pasos.
- A favor: los cuatro caminos de mutación de la app (§1.2) se vuelven uno; deshacer y journal salen
  del mismo sitio para todo; `dry-run` es «aplicar sobre una copia y no guardar» para cualquier
  comando.
- En contra: un tipo más; la app deja de tocar `self.project` y `self.historial` directamente
  (≈ 10 sitios).

**C. Crate aparte `redes-api`.** La fachada en su propio crate encima de `redes-core`.
- A favor: el límite lo pone el compilador entre crates.
- En contra: para que el límite sirva, `redes-core` tendría que dejar `pub` lo que `redes-api` usa,
  o sea casi todo: no cierra nada que A no cierre con `pub(crate)`. Un crate más en el CI, el
  paquete y `mutar.ps1`; reexportaciones dobles. Tiene sentido si algún día el MCP de pago vive en
  otro repositorio; hoy no.

### 2.2 El canal de cambios (F15-14)

**1. `enum Comando` serializable + `aplicar` único.** Lista cerrada de las operaciones que ya
existen (tabla de §2.3), con `#[serde(tag = "op")]` para que el JSON sea legible:

```text
{"op": "observar", "codigo": "PZ-003", "texto": "falta la cota de tapa", "ubicacion": null}
```

`api::aplicar(&mut Project, Comando) -> Result<Efecto, RedesError>` valida, aplica sobre el proyecto
y escribe **una** entrada del journal con el comando completo. Si devuelve error, el proyecto queda
como estaba (hoy la app ya trabaja sobre copia; la regla pasa al núcleo). `Efecto` lleva lo que la
CLI pone en `data` del sobre y la app en la barra: códigos tocados, contadores (`aplicados`,
`conservados_por_otra_fuente`, `reiniciados`…) y avisos `W_*`. La CLI deriva el `Envelope` del
`Efecto`; la app, su aviso.

**2. Trait `Command` con un `impl` por operación.** Cada operación es un tipo con `apply` y `undo`.
Más flexible, pero no se serializa sin un registro de tipos, el deshacer por operación inversa
duplica lo que `undo::History` (F14-08) ya resuelve por diferencias, y cada `impl` es un sitio más
donde colar una edición del diseño. Se descarta.

**3. Solo journal estructurado.** Se dejan las funciones como están y solo `commit` pasa a recibir un
`Comando` para el journal. Barato, pero no arregla el guardado repartido, el `dry-run` triple, la
regla de aprobar en la CLI ni el deshacer parcial.

**Cómo encaja cada cosa con la opción 1:**

- **Deshacer y rehacer.** No cambian de mecanismo: `Sesion::aplicar` clona (copia barata con `Arc`),
  aplica, y si va bien registra `History::record(antes, después)`. Deshacer no es un `Comando` (no
  cambia el diseño ni se manda desde la CLI); sí deja su entrada en el journal como hoy.
- **Journal.** `JournalEntry` gana `comando: Comando` (o el JSON del pedido, ver §2.4) en lugar de
  la cadena; `revision`, `usuario` (D2, D43) y `cuando` siguen. Sube el esquema a
  `redes.project/9` y los `.redes` de `demo/` se regeneran (D10: sin migración antes de la v1).
- **CLI.** Cada subcomando que muta se traduce a un `Comando` (`impl From<&RevisionCmd> for
  Comando`…), se aplica y se guarda en **un** sitio. `fn mutates` desaparece: escribe quien
  devuelve un `Efecto` con cambios. Los de solo lectura siguen siendo funciones de `api`.
- **App.** Cada botón que muta construye el mismo `Comando` y llama a `sesion.aplicar`. Los
  interruptores de vista (rayos X, explosión, capas, corte, superficies visibles) **no** son
  comandos: no tocan el proyecto.
- **Lote para agentes.** `redes aplicar --comandos lote.json` (`redes.comandos/1`: lista de
  `Comando`) aplica todo o nada sobre una copia, guarda una vez y responde un sobre con un `Efecto`
  por comando. Un agente que revisa 40 pozos hace una llamada, no 40, y nunca deja el proyecto a
  medias. `redes esquema` publica los `op` y sus campos, como ya publica los códigos `E_*`.
  **Hecho en F15-14f (06/12, D58):** `{"schema": "redes.comandos/1", "comandos": […]}`; cada
  comando es una entrada del journal (lo que escribe `aplicar`), así que el lote deja el mismo
  proyecto que sus órdenes una a una; sus rutas relativas se leen desde la carpeta del lote.
- **MCP de pago (no se construye).** Cada `op` sería una herramienta MCP con el mismo JSON; el
  servidor sería una capa delgada sobre `api::Sesion`. Esta propuesta solo deja el contrato listo;
  D23 no cambia.

### 2.3 Qué puede ser un `Comando` (y qué no)

Solo operaciones que ya existen hoy. No hay `Comando` para crear, mover, borrar ni cambiar
atributos, cotas o diámetros de un objeto: con la fachada, D4/D12 dejan de ser una costumbre y
pasan a ser estructura (`add_node`, `add_link`, `remove`, `node_by_code_mut` quedan `pub(crate)`
y solo los usan las importaciones).

| Grupo | `op` | Hoy |
|---|---|---|
| Revisión | `aprobar_objeto {codigo, cerrar_todas?}`, `observar {codigo, texto, ubicacion?}`, `cerrar_observacion {codigo, id, texto?}`, `reabrir_objeto {codigo}`, `aprobar_proyecto` | `redes objeto …`, `redes proyecto aprobar`; inspector |
| Importación (entrega de la app de origen, D5, D9) | `importar_plan`, `importar_dxf`, `importar_topografia {superficie?}`, `importar_catalogo {red}`, `importar_ortofoto`, `reimportar {aceptar_bajas, tolerancia_pos}` | `redes importar …` |
| Superficies y reglas | `elegir_superficie_referencia {nombre}`, `quitar_superficie {nombre}`, `guardar_reglas_validacion {reglas}` | `redes superficie …`, `validar --guardar`; panel Superficies |
| Presentación | `asignar_modelo {codigos \| familia+subtipo, modelo}`, `asignar_piezas_horneadas {…}`, `aspecto_terreno {…}` | `biblioteca aplicar`, `biblioteca hornear`, selector del inspector, aspecto del terreno |

Quedan fuera del canal (son lecturas o archivos aparte): `validar` sin `--guardar`, `perfil`,
`cantidades`, `acta`, `vista`, `exportar *`, `proyecto diff`, `proyecto info`, `objeto lista`,
`esquema`, `ficha`, `biblioteca revisar/importar/lista/cantidades` (escriben la biblioteca, no el
proyecto) y `proyecto nuevo|demo|…` (crean un proyecto; no cambian uno).

### 2.4 Importaciones: el comando y sus archivos

Una importación lee archivos (hasta 50 M puntos o 600 MP de ortofoto). Dos maneras:

- **a) El `Comando` lleva la ruta** y `aplicar` lee por un puerto `Fuentes` (trait con `leer(ruta)
  -> impl Read`) que la CLI y la app implementan con el disco y las pruebas con memoria. El journal
  guarda la ruta y, para la procedencia, el tamaño y una huella del archivo leído.
- **b) Dos pasos**: `api::preparar(pedido) -> Comando` lee y valida; `aplicar` solo recibe datos ya
  leídos. `aplicar` queda puro, pero el `Comando` de una nube LAS pesa gigas y el journal tendría que
  guardar el pedido, no el comando.

El consejo recomienda **a)**: deja el journal legible y cierra F15-08b solo para los adaptadores que
lo necesitan (topografía, ortofoto, LAS).

**Hecho en F15-14d (06/12, D55):** a) con `api::aplicar_con(proyecto, comando, fuentes)`. El trait
`Fuentes` abre un archivo desde el principio (`abrir`, con `Seek` para LAS y TIFF) y dice si existe
(`existe`, para el world file junto a la imagen); la huella del archivo principal se toma al abrirlo.
Cada comando lleva todo lo que pide su orden, sin `op` nuevos. La ortofoto ya no escribe al
importarse: sus teselas las escribe el guardado.

---

## 3. Plan de migración

Orden: F15-15 (capas sin ciclos) antes, porque `Comando` y `Observacion` deben vivir en una capa
que no forme ciclo con `model`; si no, la fachada congela los ciclos actuales.

| Ticket | Qué | Prueba que falla sin el cambio | Días |
|---|---|---|---|
| F15-13a | `redes_core::api` con reexportaciones y funciones de lectura (abrir, guardar, validar, perfil, cantidades, acta, exportar, escena); el `prelude` se borra | prueba de CI que lista los `use redes_core::` de `redes-cli` y `redes-app` y falla si alguno no es `redes_core::api` (lista de excepciones que se vacía en 13b/13c) | 1 |
| F15-13b | La CLI importa solo de `api` | la misma prueba sin excepciones de la CLI | 1 |
| F15-13c | La app importa solo de `api` (el pase 3D y la escena entran por `api::escena`) | ídem para la app | 1,5 |
| F15-14a | `Comando`, `Efecto`, `Sesion::aplicar/deshacer/rehacer`; revisión (5 `op`) y `aprobar_proyecto` en el núcleo (la regla sale de `main.rs:953-990`); journal con el comando, `redes.project/9`, demos regenerados | aplicar un `Comando` inválido no cambia `revision` ni el journal; el journal se lee de vuelta como `Comando` | 2 |
| F15-14b | CLI de revisión por `Comando`; un solo sitio de guardado; `fn mutates` fuera; `--dry-run` = copia | contratos con el binario real sin cambios en el sobre (salvo `journal`) | 1 |
| F15-14c | App: observar, cerrar, aprobar, modelo, superficie y aspecto del terreno por `Sesion` (los cuatro caminos de §1.2 en uno, todos con deshacer) | elegir superficie de referencia y deshacer la devuelve (hoy no) | 1 |
| F15-14d | Importaciones como `Comando` con el puerto `Fuentes`; F15-08b para topografía, LAS y ortofoto | cada importación con fuentes en memoria, sin disco | 2 |
| F15-14e | `asignar_modelo` y `asignar_piezas_horneadas`; el bucle duplicado CLI/app sale (`main.rs:905-921`, `redes-app/src/main.rs:1019-1027`) | CLI y app dejan el mismo proyecto para la misma pieza | 1 |
| F15-14f | `redes aplicar --comandos` (`redes.comandos/1`) y los `op` en `redes esquema` (si el usuario lo quiere en esta fase) | un lote con un comando inválido no escribe nada | 1 |
| F15-13d | Cerrar a `pub(crate)` lo que ya nadie importa; `Project` sin mutadores públicos fuera de `api` (enlaza con F15-02) | `cargo build` de CLI y app con los módulos cerrados; prueba de CI: ningún `&mut Project` fuera de `api` y de las importaciones | 1 |

Total ≈ **12,5 días** (docs/18 estimaba 2 + 4). La diferencia es la importación con puertos, el lote
y la regla de aprobar; 14d y 14f se pueden aplazar si el usuario quiere cerrar F15 antes.

### 3.1 Pruebas

- **Contratos con el binario real** (`crates/redes-cli/tests/`, 26 archivos; `contrato.rs` tiene
  1104 líneas): siguen en verde en cada ticket. El único cambio aceptado es el journal estructurado.
- **Propiedad CLI = app**: para cada acción de revisión y de presentación, la CLI (binario real) y la
  app (prueba de `Runtime` sin ventana, como `observaciones.rs:156`) sobre el mismo proyecto dejan
  la **misma última entrada del journal** (`comando` igual) y el mismo proyecto salvo fecha.
- **Ida y vuelta de `Comando`**: serializar y leer cada variante da la misma; un `op` desconocido es
  `E_FMT_UNSUPPORTED` y un campo ausente `E_ARG_MISSING`.
- **Atomicidad**: un `Comando` que falla no toca `revision`, el journal ni el historial (propiedad
  sobre todas las variantes con argumentos inválidos).
- **D4 estructural**: prueba que recorre las variantes de `Comando` y comprueba que ninguna cambia
  `pos`, `path`, cotas, `d_mm` ni `attrs` de un objeto existente, salvo las importaciones.
- **Mutaciones** con `mutar.ps1 -Solo` por ticket (aplicar, dry-run, journal, el `match` de `op`).
- **Capturas**: 14c toca la UI (inspector, barra, panel Superficies): captura `--snap` con la
  plantilla de docs/18 de las escenas de revisión antes y después; deben ser idénticas.

### 3.2 Riesgos

| Riesgo | Mitigación |
|---|---|
| Copiar el proyecto en cada `aplicar` cuesta con 1 M puntos | ya se copia en la app (`observaciones.rs:23`); terreno y superficies detrás de `Arc` y medida en docs/21 antes de 14a |
| El journal estructurado sube el esquema y rompe los `.redes` de los usuarios de prueba | D10 lo permite antes de la v1; los demos se regeneran |
| Migración grande que se queda a medias | la prueba de importaciones lleva lista de excepciones; cada ticket la acorta y nunca crece |
| Un `Comando` genérico («poner atributo») se cuela más tarde | la lista de §2.3 se decide en docs/22; añadir un `op` exige decisión D# |
| La app de Rune necesita `&mut Project` para algo de vista | la vista lee `&Project`; lo que sea estado de vista vive en `State`, no en el proyecto |

### 3.3 Fuera de alcance

Sin hidráulica, hidrología, tierras ni presupuesto (D3, D4). Sin edición del diseño: ningún `op`
crea, mueve, borra ni cambia medidas de objetos (D12). Sin MCP (D23). Sin migración de `.redes`
(D10). Sin cambiar el mecanismo de deshacer (F14-08) ni el guardado en hilo (D44). Sin nuevos
comandos de usuario salvo `redes aplicar --comandos`, y solo si el usuario lo aprueba.

### 3.4 Conflicto con D4 encontrado

**`biblioteca::anclar_conexiones` mueve la geometría del diseño.** Al asignar un modelo con anclas
(`redes biblioteca aplicar`, `redes-cli/src/main.rs:915`; selector del inspector,
`redes-app/src/main.rs:1026`), el primer o último vértice de cada tramo que toca el nodo se
reescribe en `Link.path` con el punto del ancla (x, y y z; hasta 5 m, `biblioteca.rs:2347-2400`).
`export_dxf` escribe `link.path` (`export.rs:668`), así que **la geometría movida vuelve al CAD como
si fuera del diseño**, sin `Dato` ni fuente, y cambia también longitudes y pendientes que se leen del
trazado. Es presentación (que el tubo entre por el puerto del modelo) guardada como diseño.
El consejo propone que `asignar_modelo` no toque `path`: el ancla se aplica al dibujar (la escena ya
sabe el modelo y sus anclas) o, si debe guardarse, en un campo de presentación aparte que el DXF y
las cantidades no leen. Es una pregunta para el usuario (§5, P1); hasta que responda, el `Comando`
conserva el comportamiento de hoy para no cambiar dos cosas a la vez.

**Resuelto en F15-14e (06/12, D46 P1, D57):** `anclar_conexiones` ya no existe; el ancla de su
tipo (`entrada`/`salida`) solo recorta el dibujo en `pipe_layout::wall_offset`, como las anclas con
el código del tramo y las bocas, y `asignar_modelo` no toca `path`.

Otros puntos revisados, sin conflicto: `aplicar_a` escribe volumen y área con fuente `modelo:<id>`
y no pisa datos de otra fuente (D24, D26); `reimportar` sustituye el diseño por la entrega nueva
(D9: es la app de origen la que cambia); `center_origin` cambia el origen local de dibujo, no las
coordenadas; `hornear` y el aspecto del terreno son presentación.

---

## 4. Consejo

Tres revisores de solo lectura leyeron esta propuesta y el código citado. Votan por mayoría.

### Ingeniero sanitario (fidelidad a la obra y a las fuentes)

- A favor del canal: el journal con el comando completo dice qué entrega se importó y qué observó el
  revisor con su texto, que hoy se pierde en una cadena. Pide que la entrada de una importación
  guarde también el nombre del archivo, el tamaño y la huella, para poder decir «este `.redes` sale
  de esta entrega».
- Objeción fuerte a `anclar_conexiones` tal como está: una solera de tramo que cambia unos
  centímetros porque el modelo 3D tiene el puerto más alto es una cota que no firmó nadie, y llega
  al DXF. Lo considera un error a corregir, no una preferencia. Pide que sea el primer ticket tras la
  respuesta del usuario.
- Voto: **A + B** (módulo `api` con `Sesion`) y **canal 1**; importación **a)**. Lote: sí.

### Guardián del alcance (D4, nunca inventar, la app solo dibuja)

- A favor: la lista cerrada de `op` hace imposible editar el diseño sin una decisión nueva; es la
  mejor defensa de D12 que se ha propuesto. Pide que la tabla de §2.3 pase a docs/22 como decisión
  y que añadir un `op` lo exija.
- Exige que `aspecto_terreno` y `asignar_modelo` queden rotulados como presentación y que ningún
  `Efecto` traiga un número calculado: solo contadores y códigos.
- Sobre el lote: lo acepta porque solo encadena `op` existentes; rechazaría cualquier `op` de
  «corrección automática».
- Coincide con el ingeniero en `anclar_conexiones` (§3.4).
- Voto: **A + B**, **canal 1**, importación **a)**. Lote: sí.

### Revisor de calidad (pruebas, capturas, mantenibilidad)

- A favor de A frente a C: un crate más no compra nada que `pub(crate)` no dé, y encarece CI,
  paquete y mutaciones. A favor de B: hoy dos de cuatro mutaciones de la app no se pueden deshacer y
  eso es un bug, no una preferencia.
- Pide que F15-15 vaya antes y que la prueba de importaciones con lista de excepciones exista desde
  13a, para que la migración no se quede a medias.
- Objeción: el lote (14f) añade un contrato público nuevo antes de que nadie lo use; prefiere
  aplazarlo a F18 y cerrar F15 con 14a–14e. También pide medir el coste de la copia por `aplicar`
  en el banco de 20k tramos antes de 14a.
- Voto: **A + B**, **canal 1**, importación **a)**. Lote: **aplazar**.

**Resultado:** 3–0 por la fachada A + B, el canal 1 y la importación a); 2–1 por incluir el lote en
F15 (el revisor de calidad lo aplazaría); 3–0 en que `anclar_conexiones` choca con D4.

### Recomendación

1. Un módulo `redes_core::api` como única puerta de la CLI y la app; el resto a `pub(crate)` y una
   prueba de CI que lo vigila (sin crate aparte).
2. `api::Sesion` es la única forma de cambiar un proyecto: `aplicar(Comando)`, con deshacer y journal
   para todo lo que cambia, y `--dry-run` como copia.
3. `enum Comando` cerrado y serializable, solo con las operaciones de hoy (revisión, importación,
   superficies y reglas, presentación); ningún `op` edita el diseño.
4. El journal guarda el comando completo (`redes.project/9`); la CLI deriva el sobre del `Efecto`.
5. Orden: F15-15 → 13a–c → 14a–e → 13d; `redes aplicar --comandos` en F15 si el usuario lo quiere,
   si no en F18; el MCP solo hereda el contrato.

---

## 5. Preguntas para el usuario

- **P1.** `anclar_conexiones` reescribe el extremo de los tramos (x, y, z) y eso sale en el DXF.
  ¿Lo pasamos a presentación (solo al dibujar), lo guardamos aparte sin que llegue al DXF ni a las
  cantidades, o lo dejas como está porque el tubo debe entrar por el puerto también en el CAD?
- **P2.** ¿Aprobada la lista cerrada de `op` de §2.3 como decisión D#, de modo que un `op` nuevo
  exija tu decisión?
- **P3.** ¿`redes aplicar --comandos lote.json` en F15 (2 votos) o en F18 (1 voto)?
- **P4.** ¿El journal guarda la huella del archivo importado (tamaño y hash) además de la ruta?
- **P5.** ¿Aceptas subir a `redes.project/9` por el journal estructurado (D10, sin migración) y
  ≈ 12,5 días en lugar de los 6 de docs/18?
- **P6.** ¿F15-15 (capas sin ciclos) antes de F15-13, como pide el consejo?
- **P7.** ¿Elegir la superficie de referencia y el aspecto del terreno deben poder deshacerse y quedar
  en el journal (hoy el primero no se deshace y el segundo no se anota)?

### Respuestas del usuario (04/12, D46)

- **P1:** solo al dibujar; el `.redes`, el DXF y las cantidades conservan los vértices del diseño.
- **P2:** sí, lista cerrada; un `op` nuevo exige decisión del usuario.
- **P3:** el lote entra en F15.
- **P4:** sí, ruta y huella (tamaño y hash).
- **P5:** sí, `redes.project/9` y ≈ 12,5 días.
- **P6:** sí, F15-15 primero.
- **P7:** sí, las dos se deshacen y quedan en el journal.
