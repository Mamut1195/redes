# 05: Selector «Elemento» en la app

**Qué construir:** con un nodo seleccionado, la sección «Elemento» del inspector muestra un selector
con los elementos de las capas encendidas de la familia del nodo, cada uno con sus versiones, y el
actual marcado. Elegir uno aplica `asignar_elemento` por `State::apply` con las capas, como la CLI;
`Ctrl Z` lo deshace y `Ctrl Y` lo rehace. La app arma las capas al arrancar como la CLI (mismas
variables y la oficial junto al programa) con la función del núcleo, y lee la biblioteca la primera
vez que se abre el selector, no al abrir el proyecto (D-1 (a)). Estados: con capas; sin ninguna capa
encendida («No hay bibliotecas encendidas» con la pista de las variables); hay capas pero ningún
elemento de la familia del nodo; rechazo (la barra de estado da el mensaje del error y el proyecto no
cambia). Reemplaza al selector «Modelos de la biblioteca», que se quita junto con la función de la
app que aplicaba `asignar_modelo`.

**Bloqueado por:** 03, 04

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-02, CA-13, CA-16

**Dimensiones:** UX, ARQ, FIA, REN, PRU

**Toca:** la app (`State`: raíces, biblioteca perezosa, `fijar_elemento`; inspector: sección
«Elemento»; etiquetas del journal en el inspector), escenas de `--snap`; prueba
`cli_equals_app.rs` («selector de modelos igual a `biblioteca aplicar`» pasa a «selector Elemento
igual a `biblioteca fijar`», listado en la spec).

## Criterios de aceptación
- [ ] CA-02: en la prueba de la app sin ventana, elegir `@1.1` en VL-111 deja el proyecto igual que
      la CLI de CA-01 (misma entrada del journal salvo fecha y usuario); `Ctrl Z` vuelve a `@1.0`,
      quita el árbol y la entrada, y guardar da el mismo `.redes` que antes de elegir; `Ctrl Y`
      vuelve a `@1.1`.
- [ ] CA-13 (app): el proyecto de CA-01 copiado a otra carpeta y abierto sin capas dibuja VL-111 con
      la copia de `@1.1` (captura `--snap`).
- [ ] CA-16: capturas `--snap` sobre una red realista de cada estado: lista con capas y el actual
      marcado, sin capas con la pista, sin elementos de la familia, rechazo con el mensaje en la barra
      y el proyecto sin cambio, y tras `Ctrl Z`.
- [ ] ARQ: la app solo importa de `api`; el cambio pasa por `State::apply` (guardia de la app en
      verde); la app no abre el disco desde un archivo nuevo (`fs-en-los-bordes`).
- [ ] FIA: una capa ilegible da el estado de error con su mensaje, no un pánico ni una lista vacía
      muda.
- [ ] REN: tiempo de la primera lectura de las capas con la oficial (36 elementos) medido en release;
      la cifra va al 08 para docs/21.

## Pruebas (TDD)
Primero la prueba de CLI igual a app (falla: no hay selector), luego las escenas de `--snap`.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- El selector lista elementos de otra familia.
- Elegir no pasa las capas al canal.
Cero sobrevivientes.

## Captura
Sí: los cinco estados de CA-16 más CA-13, en `out/f25-06/` (plantilla de capturas del repo).

## Documentos
docs/04 (guía): el selector «Elemento» y de dónde salen las capas en la app.
