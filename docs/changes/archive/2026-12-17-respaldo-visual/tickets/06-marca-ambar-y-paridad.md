# 06: Marca ámbar del tubo de costado, inspector y PARIDAD

**Qué construir:** en la vista GPU y en el pintor, el último tramo recto del tubo que entra de
costado en una válvula puesta en un quiebre sin codo se tiñe con el ámbar de aviso de la app, sin
inventar codo. La marca sale de la misma función del núcleo que el aviso del 05, así que se ve sin
haber pulsado Validar y marca exactamente los tramos de esos avisos; se calcula al armar la escena,
no por cuadro. El color de selección gana al ámbar; con la capa del tubo apagada no hay marca. El
inspector de la válvula muestra la nota de dibujo del 05, igual que `objeto ver`. La marca tiene su
clave en `--tree` y su fila «presentación» en `PARIDAD` con el motivo (D154).

**Bloqueado por:** 05

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-12, CA-13, CA-14

**Dimensiones:** UX, ARQ, PRU, REN

**Zona sensible:** escena GPU y `redes-app/src/` → adversario corto al terminar (sonda: guardia PARIDAD
con el `redes.exe` recompilado, capa apagada, selección, tubo con varios vértices).

**Toca:** núcleo: geometría estática (color del tramo marcado en los tres niveles), pintor (`view`,
antes del color de selección); app: clave de la marca en `--tree`, fila en `PARIDAD`, filas de nota
del inspector si hace falta (la nota ya llega por `drawing_notes`); pruebas del núcleo y de la app.

## Criterios de aceptación
- [ ] CA-12: en la escena GPU y en el dibujo del pintor de la cadena sin hornear, el último tramo recto
      del tubo de costado en VL-108 y en VL-109 lleva el ámbar de aviso y el otro tubo no; en toda la
      cadena los tramos marcados son exactamente los de los avisos de CA-10; con el tubo marcado
      seleccionado lleva el color de selección (plan, Dudas 1); con la capa del tubo apagada no hay
      marca.
- [ ] CA-13: con `--seleccion VL-108 --tree` la nota de dibujo del inspector nombra el tramo de
      costado y dice que la válvula es recta y el diseño no trae codo, texto a texto igual que
      `redes objeto ver --codigo VL-108`; capturas `--snap --scene validar --objeto VL-108 --sin-terreno
      --distancia 3` en iso y en planta con el tubo en ámbar, con su `.commit`, para que Jonnathan las
      apruebe.
- [ ] CA-14: las pruebas de la guardia PARIDAD (con el `redes.exe` que recompila `check`) pasan: la
      marca tiene su clave en `--tree` y su fila «presentación» con el motivo «marca del aviso
      `cambio_direccion` de `validar`», la nota coincide con `objeto ver`, ninguna fila pendiente; el
      golden de `redes esquema` no cambia.
- [ ] REN: la marca se calcula una vez al armar la escena; el banco sigue dentro de los topes del 01.
- [ ] UX: el ámbar es el de aviso de la app y se lee sobre el fondo de `--scene validar`; la nota dice
      qué tramo y por qué, sin códigos internos.
- [ ] ARQ: la marca usa la función del 05, sin arista de `view` hacia `validar`; guardias en verde.

## Pruebas (TDD)
Primero CA-12 en la escena del núcleo (falla: hoy no hay marca), luego el pintor y la selección,
luego `--tree` y PARIDAD, luego las capturas.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Se marca el tubo alineado en vez del de costado.
- La marca gana al color de selección.
- Se marca con la capa apagada.
Cero sobrevivientes.

## Captura
Sí: VL-108 iso y planta con la nota, en `out/respaldo-visual/` con su `.commit`.

## Documentos
docs/25 (o donde viva la tabla de paridad) si lista las filas «presentación»; docs/04 en el 08.
