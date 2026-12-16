# 04: Discrepancia apoyo–eje en `validar` y en el inspector

**Qué construir:** cuando un elemento fijado trae `apoyo` y la altura que pediría no es la que ponen
sus bocas en el eje, `redes validar` lo informa con la regla nueva de elementos `elemento_apoyo`
(aviso, `medido` en m, `umbral` del usuario con su fuente; por omisión 0,01 m, referencia de Redes y
no norma, ajustable con `--reglas` y guardable en el proyecto, D6, D-1 (a)), y nunca lo corrige. El
inspector de un nodo con elemento fijado deja las notas de la pieza de respaldo y dice cómo está
colocado el elemento (en el eje de qué tramos, sobre su apoyo o en la solera) y, si pasa el umbral, la
discrepancia con su valor. Un nodo sin elemento fijado conserva las notas de hoy.

**Bloqueado por:** 03

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-03, CA-04

**Dimensiones:** ING, DAT, ARQ, UX, PRU

**Toca:** núcleo `base` (umbral nuevo en las reglas de validación, `comprobar` y `claves`),
`validar` (regla `elemento_apoyo` en la lista de reglas y en las de elementos, fuente del umbral),
notas de dibujo del nodo (función nueva, reexportada en `api::escena`); app: las notas de dibujo del
inspector llaman a la nueva; prueba de la CLI con el binario real; prueba de la app sin ventana.

## Criterios de aceptación
- [ ] CA-03: sobre VL-111 fijada, `redes validar` da un hallazgo `elemento_apoyo` de severidad aviso
      sobre VL-111 con `medido` 0,50 m (± 1 mm), `umbral` con su fuente, unidad «m» y un mensaje que
      dice que no se corrige; un nodo cuyo apoyo coincide con el eje cuenta como «cumple»; sin
      `--guardar` el `.redes` no cambia; `ok:true` con hallazgos.
- [ ] CA-04: `--seleccion VL-111 --tree` sobre VL-111 fijada: ninguna nota dice «centrado en el eje
      dibujado de los tramos conectados»; una dice que las bocas van en el eje de TB-111 y TB-112 y
      otra da la discrepancia en m; con VL-110 (sin elemento) las notas de respaldo siguen como hoy.
      Captura `--snap` de cada caso.
- [ ] ING: el umbral sale de las reglas del usuario o de la referencia de Redes con su fuente; un
      `--reglas` con otro valor nombra el archivo; el inspector y `validar` usan el mismo umbral.
- [ ] DAT: un `.redes` con reglas guardadas sin la clave nueva abre con el valor por omisión;
      `guardar-abrir-identidad` en verde; un umbral negativo o no finito se rechaza en `comprobar`.
- [ ] ARQ: la app obtiene las notas por `api`; ningún literal de nota en la app.
- [ ] UX: tres estados con su captura y `.commit`: elemento en el eje sin discrepancia, con
      discrepancia, y respaldo.

## Pruebas (TDD)
Primero la regla en el núcleo (falla: no existe), luego la de la CLI con el binario real sobre VL-111
fijada, luego la de la app con `--tree`.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La regla compara con `>=` en vez de `>` (o al revés) contra el umbral.
- La regla usa 0 en vez del umbral del usuario.
- El inspector muestra las notas de respaldo para un elemento fijado.
Cero sobrevivientes.

## Captura
Sí: los tres estados de CA-04 en `out/vista-de-cerca/` con su `.commit`.

## Documentos
docs/04 (guía): la regla `elemento_apoyo` y su umbral `elemento_apoyo_tolerancia_m` en `--reglas`.
