# Glosario: Redes

El lenguaje del producto, del código y de los documentos. Los términos de la biblioteca jerárquica
amplían [docs/28 §3](docs/28-biblioteca-jerarquica.md); las decisiones D# están en
[docs/22](docs/22-decisiones.md).

## Producto y alcance

**Redes**: visor y revisor 3D de redes de agua potable y alcantarillado ya diseñadas en otras
aplicaciones. Muestra, revisa y devuelve el diseño; no lo calcula ni lo edita (D4, D12).
_Evitar_: «diseñador», «calculadora», «verificador».

**Plan** (`redes.plan/1`): JSON canónico de la red que escribe un agente con la skill `redes-ingesta`.
Es la única forma en que entra un diseño ajeno (D5).
_Evitar_: «adaptador SWMM» o «adaptador EPANET» (no hay adaptadores por programa).

**Proyecto** (`*.redes`, `redes.project/10`): documento JSON versionado con nodos, tramos, terreno,
procedencia, revisión y journal. Antes de la v1 solo abre la versión vigente del esquema (D10).

**Rescate** (`<nombre del .redes>.rescate`, `redes.rescate/1`): archivo que la app escribe junto al
`.redes` al cerrar con cambios sin guardar: la revisión de la que partió la ventana y el proyecto
completo. Al abrir se ofrece Recuperar o Descartar; nunca pisa el `.redes` (D148).
_Evitar_: «autoguardado», «copia de seguridad».

**Sobre** (`redes.envelope/1`): salida JSON de cada orden de la CLI. Se cumple `ok:false` ⇔ código de
salida ≠ 0.
_Evitar_: «respuesta», «log».

**Fachada** (`redes_core::api`): la única puerta del núcleo para la CLI y la app (D48).

## La red

**Nodo**: objeto puntual de la red (pozo, válvula, tanque, captación…), con familia, subtipo, código,
posición y cotas.

**Tramo**: arco entre dos nodos con trazado, diámetro y cotas de solera. Es `Link` en el código.
_Evitar_: «arco» en la interfaz; «tubería» como sinónimo genérico.

**Enlace**: bomba o válvula que une dos nodos sin un tramo de tubo.

**Código**: identificador del objeto, único entre nodos y tramos (D11).

**Familia**: clase de objeto con clave `red.nombre` (`saneamiento.pozo`, `agua.valvula`, `comun.reja`).
Las familias son dato (`crates/redes-core/data/familias.json`, `redes.familias/1`, D52) y el código las
nombra solo con `Family` (D56).
_Evitar_: «capa» o «tipo».

**Subtipo**: variante de una familia (`saneamiento.pozo:inspeccion`).

**Zona**: grupo con nombre, por códigos o por polígono, al que se le asigna un catálogo.

## Números y procedencia

**Dato**: `Dato{valor, unidad, fuente}`. Todo número que se muestra tiene procedencia; si falta, se
muestra «—» (D4).
_Evitar_: «valor por defecto», «supuesto».

**Fuente**: de dónde sale un número. Orden de precedencia: diseño → catálogo → norma del usuario →
receta (docs/24 §2.2). Una medida de receta sin fuente queda `sin_fuente`.

**Discrepancia**: lo que no cuadra entre dos fuentes. Se marca, nunca se corrige (por ejemplo, dos caras
de una unión con distinto DN, D117).

**Sin dato**: la marca de un atributo que la entrega no trae. No se rellena.

## Revisión

**Estado de revisión**: pendiente, aprobado u observado, por objeto. «Observado» se deriva de las
observaciones abiertas (D9).

**Observación**: nota de revisión anclada a un objeto (y a una parte, si aplica), con historial. Se
abre y se cierra.

**Aprobar proyecto**: falla si queda algo pendiente. La revisión no identifica a nadie (D2).

**Acta**: informe de la revisión que emite `redes acta` (CSV o HTML).

**Reimportar**: sustituir el diseño por una entrega nueva. Conserva la revisión de lo que no cambió y
devuelve a pendiente lo que cambió (D9).

**Validar**: `redes validar` aplica reglas geométricas y de integridad con umbrales del usuario y dice de
dónde sale cada umbral. Severidades: informativo, aviso y grave (D6, D28).
_Evitar_: «cumple», «verificación normativa».

**Norma del usuario** (`redes.norma/1`): medidas y umbrales con su cita, que trae el usuario. Redes no
trae normas incrustadas (D40, docs/24).

## Cambios del proyecto

**Comando**: un cambio del proyecto, de una lista cerrada (`base::Comando`, 17 `op` hoy). Ninguno edita
el diseño, y un `op` nuevo exige decisión de Jonnathan (D46, D49, D58).

**Sesión / canal de cambios**: la única vía para aplicar un `Comando` (`api::aplicar`, `aplicar_con`).
Si falla, deja el proyecto intacto; en la app da deshacer (D53, D55).

**Journal**: historial del proyecto. Cada entrada guarda revisión, `Comando` completo y fecha UTC; el
usuario solo si lo inyecta quien llama (D2).

**Lote** (`redes.comandos/1`): varios `Comando` aplicados todo o nada con `redes aplicar --comandos` (D58).

**Puerto**: interfaz con la que el núcleo habla con el exterior sin conocerlo: `Fuentes` (leer
entregas), `Storage` (guardar y releer lo propio) y `Clock` (la hora) (D55, D61).

## Terreno y georreferencia

**Topografía** (`redes.topografia/1`): levantamiento traducido por una skill, o nube LAS ya clasificada (D18).

**TIN**: triangulación Delaunay restringida del terreno. No inventa cota (D21).

**Superficie / superficie de referencia**: un proyecto tiene varias superficies con nombre; contra la de
referencia se miden rasante y recubrimiento (F21-07).

**Ortofoto** (`redes.ortofoto/1`): imagen georreferenciada guardada en teselas junto al `.redes`. Solo es
presentación.

**CRS**: sistema de referencia proyectado, obligatorio y nunca supuesto. Redes reproyecta al importar y
al exportar con transformaciones publicadas (D25, D37).

**Datum vertical**: se declara (EGM2008, nivelación IGM…); no se convierte entre datums (D29).

**Origen**: desplazamiento local. Las coordenadas UTM se guardan en `f64` y el render resta el origen
antes de bajar a `f32` (docs/15).

## Piezas, catálogo y biblioteca

**Catálogo del fabricante** (`redes.catalogo/1`): medidas de tubos, accesorios, juntas y bridas que elige
el ingeniero. Se asigna por tramo → zona → red; lo que el fabricante no publica es `no_publicado` (D22).

**Trazado flexible / rígido**: en uno flexible (PEAD) el tubo se curva con el radio del catálogo; en uno
rígido (PVC) el cambio de dirección necesita un codo o la deflexión de la junta.

**Receta**: guion `bpy` (`tools/blender/X.py`) con su contrato `X.receta.json`, sin valores por defecto,
que genera la pieza de una familia (D14, D15).

**Hornear**: ejecutar una receta en Blender sin ventana para producir el `.glb`, en lote y con caché por
clave. Un dato que falta no se rellena (D16).

**Pieza**: modelo `.glb` horneado o propio. **Pieza de respaldo**: geometría paramétrica de `parts.rs`
cuando falta el modelo; dibuja solo lo declarado (D36). Sus proporciones son de dibujo, no dato: el
codo, la tee, la cruz, la reducción y la unión tienen una boca por pata, algo más gruesa que el tubo
que llega, y el tubo termina en ella (VR-05); a la válvula, la llave y el hidrante el tubo llega al centro.
El codo es curvo: un sector de toro del ángulo declarado con su `radio_curvatura` o, sin él, 1 DN rotulado
en las notas, y una embocadura corta hasta cada boca. La junta del tubo de respaldo es un anillo corto
coaxial con el tubo, nunca una caja alineada con el mundo; `redes exportar blender` no los dibuja.
_Evitar_: «modelo» como sinónimo de elemento.

**Parte**: componente de una pieza (cuerpo, bonete, perno). **Subpieza**: parte con identidad propia
`<código>/<parte>/<índice>` (D114).

**Despiece** (`redes.despiece/1`): lista de partes de una pieza. `cantidades` la suma en la lista de
materiales, sin precios (D3, D24).

**Boca**: puerto de conexión de una pieza (`port_frame`). **Ancla**: punto del `.glb` donde nace el tubo.
Las anclas solo cambian el dibujo, nunca un vértice del diseño (D46 P1, D57).

**Unión**: par de bocas conectadas. La tornillería y el empaque pertenecen a la unión y se cuentan una
vez (D113).

**Elemento**: carpeta de biblioteca con `.glb`, manifiesto `redes.biblioteca/1` y componentes por
referencia, identificado como `<capa>/<familia>/<nombre>@<versión>`. Hay cinco niveles: pieza base,
equipo, sala, instalación y red (D127–D129).

**Capa de biblioteca**: oficial (de solo lectura, viene con Redes), empresa (compartida) y usuario. Gana
la más cercana (D130, D142).
_Evitar_: confundirla con las capas del DXF o con la familia.

**Fijar**: el proyecto guarda la versión y la huella BLAKE3 de cada elemento que usa, y una copia (D140).
_Evitar_: «actualizar a la última».

**Gemelo digital**: el gemelo del diseño entregado, hasta el perno. Sin estado operativo ni as-built (D112, D119).

**Explanación dibujada**: el dibujo de la plataforma a la cota de implantación del plan, rotulado «no es
diseño» (D96, D98).
