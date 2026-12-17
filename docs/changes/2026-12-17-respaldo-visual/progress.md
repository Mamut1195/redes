# Progreso: Respaldo visual (VR-04, VR-05, VR-06, VR-07)

Rama de integración: `cambio/respaldo-visual` (se crea en `construir`)
Estación actual: construir (puerta 2 aprobada el 17/12: desglose tal cual, dudas 1–5 según la recomendación)
Siguiente paso: ticket 01, malla cercana solo cerca de la cámara · lanza: agente · puerta pendiente: ninguna hasta revisar
Ronda de revisión: 0

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | en curso (detenido: topes) | cambio/respaldo-visual | 418562cf |
| 02 | listo | — | — |
| 03 | listo | — | — |
| 04 | listo | — | — |
| 05 | listo | — | — |
| 06 | listo | — | — |
| 07 | listo | — | — |
| 08 | listo | — | — |

## Notas
- Entrada: `out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2b, 3 y 4) y docs/18 §VR.
- La cadena versionada de `demo/` está horneada (VR-03): las pruebas y capturas de los respaldos
  usan la cadena de `redes proyecto cadena` sin hornear (en el núcleo, la cadena sin biblioteca).
- Puntos del código vistos al escribir la spec: los tubos estáticos de la GPU tienen dos niveles
  (seis caras y tres), el pintor ya tiene el de 12 caras con junta; el recorte en accesorios,
  válvulas, llaves e hidrantes es 0 y en la reja el de un pozo redondo; el respaldo de accesorio es
  más delgado que el diámetro exterior del tubo; `cambio_direccion` da `no_evaluable` en una válvula
  sin catálogo; el respaldo de la reja es un marco sin canal.
- Las notas de dibujo de accesorios tienen pruebas con igualdad exacta: la spec no añade notas a
  los accesorios, solo a la válvula en un quiebre y a la reja.

## Bitácora
### 2026-12-17
- Hecho: spec en borrador con 20 CA y dos decisiones abiertas (D-1 umbral del aviso, D-2 largo del
  canal de la reja).
- Verificado: `python tools/fabrica/documentos.py spec docs/changes/2026-12-17-respaldo-visual/spec.md` → «documentos en orden», salida 0.
- Siguiente: puerta 1.
- Bloqueos: ninguno.
- Puerta 1 aprobada (D-1 (a), D-2 (a); la marca ámbar se ve siempre).
- Hecho (plan): `plan.md` y 8 tickets en serie (01 tubo cercano GPU · 02 normales lisas · 03 accesorio
  con bocas · 04 rótula · 05 aviso de la válvula · 06 marca ámbar y PARIDAD · 07 reja en su canal ·
  08 cierre); zonas sensibles marcadas para un adversario corto por ticket; 5 dudas para la puerta 2.
- Verificado: `python tools/fabrica/documentos.py spec … --tickets …/tickets/` → «documentos en orden», salida 0.
- Siguiente: puerta 2.
- 17/12, decisión de Jonnathan: los tickets que tocan zonas sensibles (los marca el plan) llevan un adversario corto con el binario real al terminar, antes del siguiente ticket (skill `construir`, paso 3).
- 17/12, TRASPASO (contexto lleno): ticket 01 a medias, en commit de traspaso (NO pasa check: el banco de 20k supera 4 000 B/objeto —7 625— y el primer cuadro +26,5%; ver evidencia/01-antes.md y 01-despues.md). Pendiente decisión de Jonnathan. Recomendación del orquestador: (1) malla cercana solo con tubos (no repetir calles/manzanas) y medir; (2) si no alcanza, malla cercana solo en celdas cerca de la cámara (cargar al acercarse); corregir CA-01 «a 200 m seis caras» a «~40 m» sin tocar umbrales F21-12. Faltan en el 01: mutar -Solo de 4 mutaciones nuevas, check, captura --snap, adversario corto. Huella del .glb distinta en debug y release: una constante por perfil.
- 17/12, RETOMA (sesión nueva): el orquestador lanza el paso (1) de la recomendación, que no toca ningún umbral ni la spec: la malla cercana lleva solo los tubos (lo que no es tubo se guarda una vez por celda) y se vuelve a medir. El paso (2) y la corrección de CA-01 (200 m → ~40 m) siguen pendientes de Jonnathan.
- 17/12, resultado del paso (1), commit `418562cf`: NO alcanza. El banco no trae calles ni manzanas, así que lo repetido pesaba 0 B; todo el exceso son los tubos cercanos (5 430 B por tramo: pared de 12 caras 2 016 B, ~3,3 juntas a 1 008 B). Banco: 7 625 B/objeto (tope 4 000, falla) y primer cuadro 3 117,30 ms (+29,6 %, tope +20 %); armar 727,3 ms y 146,9 MB cumplen. Cifras en `evidencia/01-despues.md`. Niveles reales de la celda de TB-110/TB-111: cercano ↔ seis caras a ~27 m, seis ↔ tres a ~71 m (a 200 m ya dibuja tres caras). Verde: `respaldo_visual` (CA-01 a 40 m, CA-05) y `scene3d`. Sin correr: check, mutar -Solo, captura, adversario corto.
- 17/12, DECISIÓN de Jonnathan: (a) la malla cercana se arma solo en las celdas cerca de la cámara; CA-01 pasa de «200 m» a «40 m» en la spec y en el ticket 01 (los umbrales de F21-12 no se tocan). Avisa que quizá los topes no sean alcanzables: si (a) tampoco los cumple, se vuelve a preguntar con cifras.
- (Resuelto) Bloqueo anterior: decisión de Jonnathan (plan, Dudas 5): (a) malla cercana solo en celdas cerca de la cámara, o (b) junta instanciada y pared con vértices compartidos (estimado sin medir ~3 500 B/objeto); y corregir CA-01 de 200 m a ~40 m.
