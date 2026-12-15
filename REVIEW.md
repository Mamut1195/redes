# Revisión: Redes

Contrato de revisión del repo. Lo leen los revisores de la fábrica y cualquier revisor de PR.
No repite reglas: las reglas están en `docs/fabrica/determinismo.md` y `docs/STANDARDS.md`.

## Alcance
Solo el diff contra la rama principal, juzgado contra la spec del cambio.
Lo que ya estaba antes del diff es preexistente: se registra y va a `auditar`; no bloquea.

## Bloquea (lista cerrada)
La lista base de bloqueantes y la definición de cada severidad están en `fabrica/dimensiones.md`,
sección Severidades. Este repo añade:
- **Número sin fuente**: un número que se muestra, se exporta o se cuenta sin `Dato` con fuente; un
  valor rellenado, supuesto o «por defecto»; un «—» que desaparece; una discrepancia que se corrige en
  vez de marcarse (límite duro D4).
- **Proyecto dañado**: un `.redes`, archivo de terreno u ortofoto o journal que puede quedar a medias o
  con NaN; un cambio del proyecto fuera de `api::aplicar`/`aplicar_con`; un `Comando` fallido que deja
  el proyecto cambiado.
- **Contrato roto**: cambio no pedido por la spec en el sobre `redes.envelope/1`, en un código `E_*` o
  su salida, en un esquema `redes.*`, en `COMMAND_SPECS` o en el DXF de ida y vuelta; o un golden que
  cambia sin que el ticket lo pida.
- **Cruzar un límite duro**: calcular hidráulica, hidrología, movimiento de tierras o presupuesto;
  verificar normativa; editar el diseño; un `op` nuevo sin decisión de Jonnathan.
La lista base ya incluye la regresión: una feature entregada que deja de funcionar, o un test de
otra feature borrado, apagado o cambiado sin estar en la spec (`regresion.py`).
Lo que no está en la lista base ni aquí no bloquea.

## No comentar
- Lo que ya decide `check`: formato, clippy, guardias de arquitectura, largo de funciones.
- Estilo o preferencias que no están escritas en STANDARDS.md.
- Decisiones cerradas en un ADR o en una D# de docs/22.
- Alcance que la spec no pidió.
- Identificadores en español que el cambio no toca (la migración al inglés es gradual, D13).

## Formato de un hallazgo
Criterio violado (CA-NN, regla o cláusula) + `archivo:línea` + cambio mínimo que lo cierra.
Si es de comportamiento, el comando que lo reproduce y su salida.
Sin criterio violado y sin evidencia, es una observación.

## Severidades
Bloqueante, observación y preexistente, como las define `fabrica/dimensiones.md`.
Propio de este repo: máximo 5 observaciones por ronda.

## Revisión adversarial
Aplica a: tickets ING, DAT y SEG, y a todo cambio que toque una zona sensible (abajo).
Sondas (deterministas, pesan más que el juez):
- `check -Completo`;
- casos de validación de `docs/DOMINIO.md` que el implementador no vio;
- `scripts/mutar.ps1 -Solo` sobre las mutaciones del código tocado (0 sobrevivientes);
- las propiedades `comando-fallido-intacto` y `guardar-abrir-identidad` con más casos;
- para la CLI: la orden con entradas hostiles (archivo truncado, NaN, CRS ausente, código repetido) y
  la comprobación de `ok:false` ⇔ salida ≠ 0.
Adversario: subagente de contexto limpio que intenta romper el cambio; entrega comando, salida
obtenida y salida esperada.
Juez: Claude Sonnet 5.5 (el implementador es Opus 5.5), contexto limpio y a ciegas: ve la spec y el
diff con etiquetas neutras, nunca la transcripción del implementador.
Un hallazgo adversarial sobrevive solo si su comando se vuelve a correr y reproduce.
Límite conocido: adversario, juez e implementador son de la misma familia de modelos y comparten
puntos ciegos. Lo que importa de verdad se convierte en sonda.

## Rondas
- Los criterios se congelan en la ronda 1: este archivo en la rama principal y la spec aprobada.
- Las rondas 2 y 3 solo verifican que cada bloqueante se cerró y miran el diff del arreglo.
  Un hallazgo nuevo entra solo si está en la lista "Bloquea".
- Máximo 3 rondas. Después, ESCALAR a Jonnathan.

## Veredicto
APROBADO | CAMBIOS REQUERIDOS | ESCALAR

## Zonas sensibles de este repo
- `model.rs`, `base/`, `cantidades`, `breakdown`, `joint_breakdown`, `catalogue`, `validar`: un caso
  con «sin dato» y la fuente de cada número que se muestra (número sin fuente).
- `project_io`, `atomic_file`, `storage`, `terrain_file`, `ortho_file`, `session`, `undo`: prueba de
  guardado y apertura y de `Comando` fallido (proyecto dañado).
- `error.rs`, `envelope.rs`, `base/command*.rs`, `export.rs`, `ingest.rs`, `redes-cli/src/`: golden o prueba
  de contrato con el binario real (contrato roto).
- `crs.rs`, `terrain`, `survey`, `las`: caso de validación con tolerancia; coordenadas en `f64` con origen.
- `redes-app/src/` (pantallas, paneles, avisos, búsqueda): cada estado que el cambio toca (carga, vacío,
  error con su pista, lista cortada) tiene su criterio en la spec y su captura `--snap`; el que falta es
  observación `ux/estado-faltante` (retro del 15/12).
