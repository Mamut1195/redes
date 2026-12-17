# 09: `proyecto rescate`: mirar el rescate sin tocarlo

**Qué construir:** `redes proyecto rescate` dice si hay un `.rescate` junto al `.redes` abierto, de qué
revisión partió, la del `.redes`, si la ventana lo ofrecería para Recuperar (parte de la revisión en
disco) y qué cambia por objeto frente al `.redes`, con la forma de `proyecto diff`. Lo lee con la
misma validación y el mismo límite que un `.redes`; nunca lo carga en el proyecto, ni lo borra, ni lo
cambia. Recuperar, Descartar y Conservar siguen siendo de la ventana. D148 se enmienda en docs/22
(D-2 (a)) en el mismo commit.

**Bloqueado por:** Ninguno (en serie se recomienda tras el 08)

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-21, CA-26, CA-27

**Dimensiones:** DAT, SEG, FIA, ARQ, PRU

**Toca:** CLI: suborden `rescate` de `proyecto` (solo lectura, también en la lista de órdenes que
escriben archivos); la comparación de dos proyectos del módulo `diff` se separa de la lectura de dos
archivos para comparar el proyecto con el rescate en memoria. Núcleo: la regla «recuperable» que hoy
use la ventana de rescate, en `api` si aún no lo está. El golden. docs/22 (enmienda de D148).

## Criterios de aceptación
- [ ] CA-21: con un rescate escrito por la fachada (`api`) partido de la revisión en disco, con una
      observación y una aprobación sin guardar: `ok:true`, `existe:true`, ambas revisiones,
      `recuperable:true` y los cambios por objeto con la forma de `proyecto diff`; rescate y `.redes`
      idénticos byte a byte. Partido de otra revisión → `recuperable:false`. Sin rescate →
      `existe:false`, `ok:true`. Ilegible → `ok:false` con el código de leerlo, salida ≠ 0, el archivo
      sigue ahí.
- [ ] CA-26 (parte): el golden gana `proyecto rescate`; `ok:false` ⇔ salida ≠ 0.
- [ ] CA-27 (parte): en carpeta de solo lectura → `ok:true` con `W_SIN_CERROJO`.
- [ ] SEG: la ruta del rescate se deriva del `.redes` (no hay opción para darla); un rescate más
      grande que el límite de un `.redes` se rechaza sin leerlo entero.
- [ ] DAT: ninguna escritura ni borrado del rescate (prueba de huella antes y después).
- [ ] ARQ: `proyecto diff` conserva su sobre (sus pruebas en verde); la regla «recuperable» es la misma
      de la ventana, no una copia.
- [ ] docs/22: D148 enmendada: la CLI lee el rescate solo para mostrarlo con `proyecto rescate`.

## Pruebas (TDD)
Primero CA-21 en rojo con el binario real (el archivo de pruebas de rescate de la CLI existe), luego
la separación de `diff`, luego la orden.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- `recuperable` ignora la revisión base.
- Un rescate ilegible da `ok:true` con `existe:false`.
- El diff compara el rescate consigo mismo.
Cero sobrevivientes.

## Captura
No.

## Documentos
docs/22 (enmienda de D148); docs/04 (`proyecto rescate`; la frase «la CLI nunca lo lee» cambia).
