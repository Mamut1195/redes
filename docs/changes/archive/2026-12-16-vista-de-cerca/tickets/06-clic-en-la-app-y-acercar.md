# 06: Clic en la app y «Acercar» en la tarjeta

**Qué construir:** en la app, un clic sobre el trazo de un tubo que se ve lo selecciona, de cerca o de
lejos (la selección nueva del 05). Con algo seleccionado, la tarjeta del inspector ofrece
**Acercar** (`btn-acercar`), que hace lo mismo que **Foco** y que elegir el objeto en la búsqueda:
la vista de revisión del objeto. Sin selección no aparece. Un guion `--script` lo pulsa por su clave.

**Bloqueado por:** 05

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-06, CA-09, CA-11

**Dimensiones:** UX, ARQ, PRU

**Toca:** app: tarjeta del inspector (botón **Acercar** que llama a la acción de foco existente),
pruebas de la app sin ventana con `--script` y `--tree`; capturas.

## Criterios de aceptación
- [ ] CA-06: cadena demo con `--scene validar --objeto VL-111 --distancia 2.5 --azimut 200
      --elevacion 30`; la prueba proyecta un punto de TB-112 a 1 m de VL-111 y el guion hace clic
      allí: `--tree` da `inspector-codigo` = `TB-112`.
- [ ] CA-09 (app): en `--scene iso`, un clic sobre el medio del trazo de CL-403 da `CL-403`; sobre la
      marca de PZ-403, `PZ-403`; un clic que no toca nada deselecciona; un objeto oculto por el filtro
      no se elige.
- [ ] CA-11: tras elegir TB-112 con el clic de CA-06, pulsar **Acercar** deja la cámara (azimut,
      elevación, distancia y objetivo de la barra de estado) igual que `--seleccion TB-112` y que
      elegir TB-112 en la búsqueda; sin selección la tarjeta no muestra **Acercar**; un objeto sin
      nada que encuadrar da «no hay nada que encuadrar».
- [ ] UX: capturas `--snap` de la tarjeta con **Acercar** y sin selección, cada una con su
      `.commit`; el botón se alcanza con teclado como los demás de la tarjeta.
- [ ] ARQ: la app solo importa de `api`; **Acercar** reutiliza la acción de foco existente (no
      duplica el encuadre); ninguna función de la app pasa de 150 líneas.

## Pruebas (TDD)
Primero la prueba de CA-06 con el guion (con el 05 ya integrado debe pasar; si no, hay una causa más
y se para), luego CA-11 (falla: no hay botón) y CA-09.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- **Acercar** aparece sin selección.
- **Acercar** no llama al encuadre de revisión (deja la cámara como estaba).
Cero sobrevivientes.

## Captura
Sí: tarjeta con **Acercar** (TB-112 elegido de cerca) y sin selección, en `out/vista-de-cerca/` con
su `.commit`.

## Documentos
docs/04 (guía): el clic elige por el trazo dibujado y la clave `btn-acercar` para guiones.
