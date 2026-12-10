# ADR 0001 — Biblioteca jerárquica por referencias, con capas y versiones fijas

- Fecha: 2026-12-10
- Estado: **aceptada** (decidida por el usuario el 10/12; D127–D134 en [docs/22](../22-decisiones.md))
- Spec: [docs/28](../28-biblioteca-jerarquica.md). Fase: F25 ([docs/18](../18-backlog.md)).

Plantilla de los ADR de este repo: Contexto, Decisión, Alternativas, Consecuencias. El registro
completo de decisiones sigue en docs/22; un ADR solo explica las que cuestan revertir.

## Contexto

Las piezas llegan hoy por tres caminos (recetas de Blender horneadas, piezas propias con despiece,
SolidCraft por el mismo camino de las propias) y todos guardan **mallas planas**: una válvula trae
copiadas las mallas de sus pernos, una planta armada copiaría cientos de piezas. No se puede
reutilizar una pieza dentro de otra, mejorarla una vez para todas, fijar qué versión usa un proyecto
aprobado ni compartir la biblioteca de una empresa sin pisar la de Redes. El usuario quiere una base
de datos de todas las piezas, de lo que se forma con ellas y de dónde van, que Redes **use** (render,
detalle, conteo) y que los usuarios amplíen.

## Decisión

1. Una sola biblioteca de **elementos** con un contrato (`redes.biblioteca/1`: modelo `.glb`, ficha,
   conexiones, despiece propio y componentes), sea cual sea la herramienta de origen.
2. Cinco niveles: pieza base, equipo, sala, instalación; la red sale del plan.
3. Un nivel **referencia** a sus componentes (identidad, versión, parámetros, instancias); no copia
   su malla. El conteo sale del árbol de referencias; la GPU instancia.
4. Tres capas (oficial de solo lectura, empresa, usuario); gana la más cercana.
5. Versiones inmutables; el proyecto **fija el árbol resuelto** con huellas y guarda copia: un
   proyecto aprobado no cambia solo y se abre sin las bibliotecas.
6. Redes solo lee: importa, valida y usa. No crea ni edita elementos. Las bibliotecas de terceros
   son datos: nada se ejecuta al importar, y las rutas quedan confinadas a la carpeta del elemento.

## Alternativas descartadas

- **Mallas planas con despiece** (lo de hoy, F20-15): no reutiliza, cuenta doble con facilidad y
  pesa en memoria; un floculador armado no cabe.
- **Base de datos con servidor** (SQLite central o servicio web): contra D23 (sin nube, versión
  gratuita con el binario) y difícil de compartir por git o unidad de red.
- **Referencias siempre a «la última versión»**: un proyecto aprobado cambiaría solo.
- **Referencias siempre exactas sin versión mayor**: mejorar un perno obligaría a republicar cada
  equipo; se admite `@<mayor>` dentro de la biblioteca y el proyecto fija la menor resuelta.
- **Editor de ensambles en la app**: contra el límite «no edita»; se arma en Blender o SolidCraft.
- **Importador STEP en el núcleo**: descartado por D123.

## Consecuencias

- Módulos nuevos en `redes-core` (`library_element`, `library_layers`, `library_assembly`,
  `library_count`) bajo la fachada `api`, sin ciclos de capas.
- El `.redes` sube de versión y el `biblioteca.json` del proyecto cambia de esquema, sin conversión
  (D10).
- Lo que el ADR dejó abierto (A38–A46) lo decidió el usuario el 10/12: D135–D143.
- Las 36 recetas y la válvula del piloto SolidCraft se publican como la primera base oficial; F24-31,
  F24-32 y F24-33 se absorben en F25.
- Cambiar el elemento o la versión de un nodo es el `op` `asignar_elemento`, que reemplaza a
  `asignar_modelo` (en la CLI, `redes biblioteca fijar`; D136).
- El `biblioteca.json` del proyecto pasa a `redes.biblioteca.proyecto/1` (D135); la versión es
  `MAYOR.MENOR` (D140); los guiones de generación de capas que no son la oficial solo corren con
  `--confiar-capa`, nunca desde la app (D138).
- Crece el trabajo de publicación (versiones, licencias, revisión de la oficial) y la caché de cada
  proyecto (copias fijadas).
