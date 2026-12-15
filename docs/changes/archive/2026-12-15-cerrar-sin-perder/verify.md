# Verify: Cerrar la app sin perder la revisión

Ronda 1 · revisor independiente de contexto limpio, solo lectura (sin compilar ni correr pruebas por
restricción de memoria de la máquina). Criterios congelados: REVIEW.md de `main` y la spec aprobada.
Diff revisado: `ce0cc3c`, `1e11b5b`, `7ca7a32`, `a0d949d`, `6ab1530`, `04e46c6` sobre `auditoria/p1`.

## Veredicto: CAMBIOS REQUERIDOS

El código y las pruebas cumplen la spec: no encontré un bloqueante de comportamiento. El veredicto
se debe a un único bloqueante de compuerta (B-1): la compuerta de `revisar` no está en verde sobre
el commit revisado y yo no pude correrla. Cuando B-1 se cierre sin cambiar el código, la ronda 2 es
solo verificar y debería salir APROBADO con las observaciones de abajo.

## Compuerta
| Paso | Estado | Evidencia |
|---|---|---|
| `check -Completo` sobre el commit revisado | NO demostrado | `progress.md` (Bitácora 15/12) y `evidencia/07-check-completo-cortado.txt`: el `-Completo` final se cortó por memoria; solo pasaron formato, documentos, registro, clippy y 16 binarios de prueba. El `-Completo` en verde (1753 pruebas) fue sobre un árbol anterior a dos retoques de `rescue_window.rs`. |
| Video de la demo con `<video>.commit` igual al commit revisado | NO cumple | `progress.md`: «hay que regrabarla sobre `6ab1530` o el commit que se revise» (grabada con el árbol sin commitear y sin los dos retoques). |
| Regresión (`regresion.py`), `documentos.py tests`, mutación sobre el diff | No corridos por mí | Sin compilar. La spec dice «Tests existentes que cambian: ninguno»; no vi tests de otra feature borrados o apagados en el diff leído. |
| `hallazgos.py validar` y líneas en `hallazgos.jsonl` | Pendiente | No escribí al registro en esta ronda (solo verify.md). |

## Criterios de aceptación × evidencia
Leído el código y el test que nombra cada CA; el «falla sin el arreglo» se apoya en las mutaciones de
`evidencia/01…06-mutar-*.txt` (el implementador las usó como rojo; no las reejecuté).

| CA | Cumple | Código | Prueba | ¿Falla sin el arreglo? |
|---|---|---|---|---|
| CA-01 | Sí | `rescue_window.rs:73` `close_window` → `api::escribir_rescate` con `saver.base()`; el núcleo nunca escribe el `.redes` (`rescue.rs:80`) | `ca01_closing_with_changes_…` (bytes del `.redes` iguales, esquema, base, proyecto) | Sí: mutaciones «no escribe», «anota la revisión de la ventana» |
| CA-02 | Sí | `if !self.dirty` / sin `path` | `ca02_…` | Sí: «cerrar sin cambios escribe» |
| CA-03 | Sí | `finish_saving()` antes de decidir | `ca03_a_save_in_flight_…` (limpio, cambios después, fallo) | Sí: «no espera el guardado» |
| CA-04 | Sí | `on_opening`/`is_current` (`rescue_window.rs:32,50`); `save`/`deshacer`/`rehacer` cortan con `rescue_pending` (`main.rs:457,1093,1106`); `Dialog` modal | `ca04_…` (texto con ambas revisiones, botones de la cinta y los tres atajos inertes) | Sí: «guardar responde antes de elegir», «se ofrece vigente/no se ofrece» |
| CA-05 | Sí | `recover_rescue` (base = `revision_base` del rescate; `mark_edited`); `remove_rescue_after_clean_save` solo si `edit == edits` | `ca05_recover_then_a_good_save…`, `ca05_recover_saves_from_the_rescues_base` (D147) | Sí: 4 mutaciones |
| CA-06 | Sí | `discard_rescue` | `ca06_…` | Sí |
| CA-07 | Sí | `RescueOffer::Old`, texto con ruta, motivo y «lo reemplaza»; `keep_rescue` no toca el archivo | `ca07_…` | Sí |
| CA-08 | Sí | `store_beside_and_serialize` compartido (escribe lo que faltaba, no borra); `remove_stale_sidecars` respeta lo que cita el rescate y no poda nada si es ilegible (`project_io.rs:84`) | `ca08_an_orthophoto_…` (app), `rescue/tests.rs` (núcleo), `redes-cli/tests/rescate.rs` (binario real) | Sí: 4 mutaciones de poda |
| CA-09 | Sí | `on_opening` → aviso con ruta; el archivo no se toca | `ca09_…` (cortado y otro esquema; contenido idéntico después) | Parcial: hay mutación de «se calla en la barra», no de «lo borra» (O-4) |
| CA-10 | Sí | `keyboard.rs:59` `review_chord` → `s.save()` (la misma función que el botón) | `ca10_ctrl_s_…` | Sí (2 mutaciones) |
| CA-11 | Sí | `deshacer`/`rehacer` (las del botón); solo Ctrl/Cmd sin Alt ni Shift | `ca11_…` | Sí (4 mutaciones) |
| CA-12 | Sí, por Rune | no hay código propio: el campo con foco recibe la tecla antes de `on_key` (`progress.md`; nota de `app.rs` del vendor) | `ca12_ctrl_z_in_the_remark_field_…` (foco real por puntero, proyecto sin cambio) | No hay mutación: si Rune cambiara el orden la prueba sí fallaría, pero ningún cambio de C5 la protege (O-4) |
| CA-13 | Sí | `saving.rs` `writer_panicked` (`E_INTERNO` con el texto); `Drop` y `close_window` no hacen `resume_unwind` | `ca13_` ×4 (saver, ventana, drop, cierre con rescate) | Sí: 3 mutaciones |
| CA-14 | Sí | el rescate serializa `Project` tal cual (`RescueOut`), sin ruta ni usuario añadidos | `a_rescue_adds_no_identity_to_the_project` | Sin mutación (O-4); no vi un campo de ruta o máquina en `RescueOut` |

## Preguntas adversariales
- Pérdida al cerrar. El `.redes` nunca se escribe al cerrar; el rescate va por `Storage::write`
  (temporal y renombrado), después de las copias de terreno. Un fallo del rescate al cerrar (disco
  lleno, solo lectura) se pierde en silencio: es el límite que la spec y D148 declaran (Rune no
  deja cancelar). No hay riesgo de rescate a medias por esa vía. Un cierre del SO, `kill` o corte de
  luz no ejecuta `on_close`: no hay rescate (sin autoguardado por decisión; está dicho en docs/04
  «no se autoguarda nada mientras se revisa»).
- Rescate viejo o de otro proyecto. «Vigente» es solo `revision_base == revisión en disco`: un rescate
  de otra revisión nunca se carga ni sobrescribe el `.redes`; Recuperar guarda desde la base del
  rescate y pasa por D147. Límite: la igualdad de revisión no identifica al proyecto (O-2).
- `Descartar` borra solo `<nombre>.redes.rescate` (`remove_rescue_in`); no toca terreno ni ortofoto
  (la poda posterior respeta lo vivo). Si el borrado falla lo dice y sigue. Correcto.
- Rescate dañado: se abre el `.redes`, la barra dice dónde está, no se borra y no se poda ningún
  sidecar. Salida del usuario: abrirlo a mano; el siguiente cierre con cambios lo reemplaza (O-1).
- Pánico del guardado como `E_INTERNO`: la sesión queda coherente (`dirty` y `edits` intactos, la base
  del saver no se mueve, el candado de C4 se suelta al desenrollar, el siguiente Guardar entra: probado
  en `ca13_a_panicking_save_…`). La excepción a STANDARDS (FIA) se justifica: la spec aprobada la
  pide (FIA-06), D148 la registra y STANDARDS se actualizó en el mismo commit con la excepción acotada
  al guardado de la app. Sin objeción.
- Cerrojo de C4 y D2: el rescate escribe un archivo aparte y no toma ni salta el cerrojo del
  `.redes`; no añade identidad (CA-14).
- Atajos = cinta: los tres llaman a las mismas funciones que los botones, con los mismos avisos.
- Documentos: docs/04 (líneas 78 y 80, y la fila de `E_PROJ_CAMBIO_EN_DISCO`) y D148 dicen lo que
  hace el código, incluido el límite del cierre y que un rescate de otra revisión no se recupera.

## Bloqueante
- **B-1 (compuerta, PRU/ING).** Criterio: `revisar` §1, compuerta. Sin `check -Completo` en verde sobre
  el commit revisado y sin el video de la demo grabado sobre ese commit, no hay revisión cerrada.
  Evidencia: `progress.md` y `evidencia/07-check-completo-cortado.txt`. Cambio mínimo: correr
  `scripts/check.ps1 -Completo` (con memoria libre) y `scripts/demo.ps1 rescate` sobre el HEAD
  definitivo y dejar el video con su `.commit`; no requiere cambiar código. Clase `pru/criterio-sin-test`
  no aplica: es de proceso, no de código.

## Observaciones (máximo 5)
- **O-1 (UX/DAT, media). Dos rescates quedan sin salida desde la app.**
  `rescue_window.rs:54` y `main.rs:3111`. Un rescate dañado, y el que queda tras `E_PROJ_CAMBIO_EN_DISCO`
  (se abre como «otra revisión»), no se pueden cargar; el aviso de `changed_on_disk_notice` dice que
  los cambios «quedan en el rescate», lo que suena a recuperable. Escenario: el revisor guarda mal por
  D147, cierra, reabre: solo puede Conservar o Descartar y rehacer a mano; el aviso de un rescate
  dañado además se reemplaza en el próximo cierre sin otra pregunta. Es lo que la spec acepta (CA-07,
  «fusionar» fuera de alcance) y lo reconoce A47; destino: ROADMAP / A47 (opción c: recargar
  conservando el rescate). Sugerencia mínima ya: que el aviso diga «quedan en el rescate, que la app no
  recupera sola».
- **O-2 (DAT, baja). «Vigente» no identifica al proyecto.** `rescue_window.rs:50`. Un `.redes` distinto
  con el mismo nombre y la misma revisión que el rescate (copia restaurada, proyecto regenerado) haría
  ofrecer Recuperar un rescate de otro proyecto. Recuperar pasa por D147 al guardar, pero no verifica
  identidad. Destino: ROADMAP (comparar un identificador o hash del `.redes` además de la revisión; la
  spec fijó la revisión como criterio, así que no bloquea).
- **O-3 (DAT, baja). Carrera cierre contra CLI.** `rescue.rs:80`, `project_io.rs:84`. Entre escribir las
  copias de terreno nuevas y el archivo del rescate no hay cerrojo: un `save` de la CLI en ese
  instante puede podar las copias aún no citadas y dejar un rescate con terreno faltante (se
  rechazaría al leerlo, sin dañar el `.redes`). Ventana muy corta; los dos escritores a la vez es el
  caso de C4. Destino: ROADMAP.
- **O-4 (PRU, baja). Tres CA sin mutación que los guarde.** CA-09 («no lo borra»), CA-12 (guardia de
  foco, depende del orden de teclas de Rune) y CA-14 (sin identidad). Tienen prueba pero no sé si
  fallan sin el arreglo; el implementador no lo midió. Destino: ticket de seguimiento en
  `scripts/mutar.ps1`.
- **O-5 (UX, baja, ya anotada). Modal bajo la leyenda con detalle Alto.** `progress.md`: con el detalle
  **Alto** la leyenda «Cota del terreno» se pinta encima del diálogo y el velo no se ve (pase de luz,
  `lighting.rs`). No es de C5 pero afecta a la elección que debe bloquear la revisión; no vi la captura.
  Destino: ROADMAP (luz sobre modales).

## Fuera de la lista «Bloquea»
Sin números de ingeniería (ING no aplica), sin `op` nuevo de `Comando` (la app llama a
`escribir_rescate`, `leer_rescate`, `borrar_rescate`, `ruta_de_rescate` de la fachada; sin `std::fs` nuevo
en la app fuera de pruebas), sin cambio de código `E_*`.

## Ronda
Ronda 1 de 3. Siguiente: cerrar B-1 y una ronda 2 que solo verifique el bloqueante y mire el diff
del arreglo.

## Ronda 2

Revisor independiente de contexto limpio, solo lectura (sin compilar ni correr pruebas).

### Veredicto: APROBADO

B-1 queda cerrado. Verificado:
- `git diff 18ca052 HEAD -- crates/` está vacío: el código de C5 de HEAD es el de `18ca052`. Los
  commits posteriores (`0890194`, `ebd5ef7`) solo tocan docs, evidencia y `hallazgos.jsonl`.
- `evidencia/07-check-completo.txt` declara `scripts/check.ps1 -Completo sobre 18ca052` y termina en
  `check -Completo: VERDE`; todos los binarios de prueba listados salen `ok`, sin fallos.
- El `.commit` del video de la demo (`rescate.mp4.commit`) nombra `18ca052dc7203ffca87e7876e345cbdb3c34074c`,
  el mismo commit. Las capturas `07-demo-rescate-*.png` están en la evidencia (no se reabrieron aquí).
- No hay cambios de código de C5 sin revisar posteriores a la ronda 1 salvo `18ca052`, que es de C4
  (ronda 3, ver `2026-12-15-un-solo-escritor/verify.md`).

### Observación nueva (1 de 5, baja, UX/texto)
- **O-6. Concordancia del aviso.** `crates/redes-app/src/rescue_window.rs:182` compone «Al cerrar
  quedaron {} sin guardar» con `changes_said`, que da «1 cambio»: sale «quedaron 1 cambio», con el verbo
  en plural. La prueba lo fija en `rescue_window.rs:500` (`"quedaron 1 cambio sin guardar"`). Cierre
  mínimo: «Al cerrar quedó/quedaron» según el número (o «Al cerrar: {} sin guardar») y ajustar esa
  aserción. No bloquea (no es de la lista «Bloquea»); va a ROADMAP o al siguiente toque del archivo.

Las observaciones O-1 a O-5 de la ronda 1 siguen como destino ROADMAP; ninguna bloquea.

## Ronda
Ronda 2 de 3. Cierra el cambio: APROBADO. Siguiente: `/entregar` (lo lanza Jonnathan, puerta 3).
