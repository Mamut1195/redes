# 02: La cadena horneada es la misma red y se ve horneada de cerca

**Qué construir:** la prueba de que hornear la vitrina es solo presentación y de que la vista la usa.
Comparada con la cadena de `redes proyecto cadena` sin hornear, la versionada no tiene cambios de
diseño, da los mismos hallazgos de `validar` y el mismo estado de revisión de cada objeto, su
journal solo difiere en las entradas del horneado, y en `cantidades` solo gana las filas del despiece
de cada pieza, cada una con su fuente. De cerca, los tubos de VL-110 se dibujan con su segmento
horneado (campana, espiga y junta) y no con el tubo de respaldo de seis caras.

**Bloqueado por:** 01

**Modo:** AFK (sin Blender)

**Tamaño:** M

**Cubre:** CA-15, CA-16

**Dimensiones:** DAT, ING, PRU, UX

**Toca:** prueba de la CLI de la feature (`vista_de_cerca.rs`, binario real); prueba de la escena
del núcleo (`tests/escena.rs` o un archivo nuevo de la feature) que abre la cadena versionada con sus
piezas; capturas.

## Criterios de aceptación
- [ ] CA-15: `redes proyecto diff` entre la versionada y la de `redes proyecto cadena` no da cambios
      de diseño; `redes validar` da los mismos hallazgos (regla, objetos, medido); `redes proyecto
      info` da el mismo estado de revisión por objeto; el journal solo difiere en entradas
      `asignar_piezas_horneadas`; en `cantidades`, las filas de diseño son iguales y las nuevas son
      del despiece, cada una con fuente.
- [ ] CA-16: una prueba de la escena comprueba que los tubos que llegan a VL-110 se dibujan con su
      segmento horneado (F17-04) y no con el tubo estático de respaldo; captura `--snap --scene
      validar --objeto VL-110 --sin-terreno --distancia 2.5` con campana, espiga y junta, para que
      Jonnathan la apruebe.
- [ ] DAT: la comparación falla con un mensaje que nombra el objeto si la versionada y el generador
      de la cadena divergen (cadena vieja frente a `demo_cadena` nuevo).
- [ ] ING: ninguna fila nueva de `cantidades` sin fuente; lo no horneado sigue con «—» y su aviso.
- [ ] UX: la captura de aprobación lleva su `.commit` y es del binario del commit del ticket.

## Pruebas (TDD)
Las dos pruebas se escriben sobre la cadena del 01; la de escena se comprueba primero contra la
cadena sin hornear (falla: dibuja el respaldo) antes de apuntarla a la versionada.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- La escena dibuja el tubo de respaldo aunque haya segmento horneado.
Cero sobrevivientes (si el ticket no toca código de producción, se dice y la mutación se omite).

## Captura
Sí: CA-16 en `out/vista-de-cerca/` con su `.commit`.

## Documentos
docs/02 (features): la vitrina se entrega horneada.
