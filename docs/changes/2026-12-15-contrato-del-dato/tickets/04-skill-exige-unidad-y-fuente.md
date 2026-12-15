# 04: La skill de ingesta exige unidad y fuente en cada `dato`

**Qué construir:** el agente que traduce una entrega con la skill `redes-ingesta` lee en la
referencia del plan que `unidad` y `fuente` son obligatorias en cada `dato` (nodos y tramos), que un
adimensional declara `"unidad": "-"`, y en sus trampas del contrato el `E_FMT_CAMPO` que da faltar
una, con el mensaje tal como sale. La regla dura «Conserva la procedencia» dice que un `dato` sin
unidad o sin fuente rechaza el plan entero, y la sección de etapa constructiva dice que la etapa es
texto o entero y que otra cosa sale avisada en el IFC. La referencia del GeoJSON SIG no cambia. Una
prueba recorre los ejemplos JSON de la skill y garantiza que ninguno trae un `dato` incompleto. Solo
texto en la skill, sin scripts (D5).

**Bloqueado por:** 01 (el mensaje que la skill cita es el que deja el ticket 01)

**Modo:** AFK

**Cubre:** CA-12

**Dimensiones:** ING, UX, PRU

## Criterios de aceptación
- [ ] Un test que nombra CA-12 recorre los bloques JSON de la skill que son planes o traen `datos`,
      comprueba unidad y fuente no vacías en cada `dato` e importa en seco los planes completos; falla
      si se siembra un ejemplo incompleto.
- [ ] ING: la referencia del plan declara obligatorias `unidad` y `fuente` y el `"unidad": "-"` del
      adimensional; ningún ejemplo de la skill trae un `dato` incompleto.
- [ ] UX: el mensaje de error citado en la skill coincide con el que da la CLI (objeto, clave, qué
      falta) y la pista de la CLI apunta a la sección que lo explica.
- [ ] PRU: `check` en verde; la referencia del GeoJSON SIG queda igual.
