# 04: `redes biblioteca fijar` y el `op` en los lotes

**Qué construir:** el revisor o un agente corre `redes biblioteca fijar --elemento <ref> (--codigo
C… | --familia F [--subtipo S])`, con `--sin-oficial` y `--dry-run` como las demás órdenes que
escriben. La CLI arma las capas con la función del núcleo que recibe el entorno ya leído (la misma
que usará la app), aplica `asignar_elemento` por el canal y guarda en su único `save`, bajo el
cerrojo (D147), con las copias. El sobre `redes.envelope/1` dice cuántos nodos cambiaron, cuáles, la
referencia completa, su huella y los avisos de las capas; un rechazo es `ok:false`, salida ≠ 0, el
código, y la pista `biblioteca lista --versiones` cuando la referencia no está. `redes aplicar
--comandos` acepta el `op` en un lote todo o nada. `redes esquema` publica la orden.

**Bloqueado por:** 02

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-01, CA-04, CA-05, CA-06, CA-07, CA-08, CA-09, CA-11, CA-13, CA-14

**Dimensiones:** ARQ, SEG, DAT, UX, PRU

**Toca:** la CLI (`main.rs`: orden nueva y despacho; `layers`: raíces por la función del núcleo),
`library_layers` (función de raíces), `api`; prueba nueva con el binario real `fijar_elemento.rs`;
golden de `redes esquema` (solo la orden nueva).

## Criterios de aceptación
- [ ] CA-01: con el binario real sobre capas de prueba en una carpeta temporal (variables de capas
      fijadas, sin `APPDATA`), el sobre, el `.redes`, la carpeta de copias, la revisión y el journal
      quedan como dice CA-01.
- [ ] CA-04: el lote con la entrada de CA-01 deja el proyecto igual que CA-01; un lote cuyo segundo
      comando falla da `ok:false` nombrando el segundo y el `.redes` idéntico.
- [ ] CA-05: la entrada del journal copiada a un lote para otro proyecto fija lo mismo; con los bytes
      de esa versión cambiados en la capa, `ok:false`, salida ≠ 0, las dos huellas y el proyecto igual.
- [ ] CA-06, CA-07, CA-08, CA-09, CA-11 y CA-14 con el binario real; en CA-07 y CA-08 el `.redes`,
      su carpeta de copias y su journal quedan idénticos byte a byte.
- [ ] CA-13: el proyecto de CA-01 copiado a otra carpeta y abierto con `--sin-oficial` y sin
      variables de capas da las mismas `cantidades`.
- [ ] ARQ: la CLI solo llama a la fachada; `run` sigue con un solo `save` (`canal.rs` en verde); las
      raíces de capas salen de la función del núcleo y `layers::roots` solo lee el entorno.
- [ ] SEG: la orden con entradas hostiles (referencia con `..`, código repetido, familia vacía) da
      `ok:false` ⇔ salida ≠ 0 y no escribe nada.
- [ ] UX: el mensaje nombra la referencia y el nodo; la pista dice `biblioteca lista --versiones`.
- [ ] El golden de `redes esquema` cambia solo en la orden `biblioteca fijar`.

## Pruebas (TDD)
Archivo nuevo de la feature con los ayudantes de capas de `tests/comun` (como
`biblioteca_jerarquica.rs`); primero CA-07/CA-08 (fallan: la orden no existe), después el resto.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- `--sin-oficial` ignorado al armar las capas.
- `--dry-run` que guarda.
- Sobre `ok:true` en un rechazo.
Cero sobrevivientes.

## Documentos
docs/04 (guía): la orden `biblioteca fijar`, sus flags, el sobre y el `op` en los lotes.
