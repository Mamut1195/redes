# Progreso: Cambiar el elemento o la versión de un nodo (F25-06)

Rama de integración: por definir en `plan`
Estación actual: plan (spec aprobada en la puerta 1 el 15/12: D-1, D-2 y D-3 con la opción (a))
Siguiente paso: plan y tickets · lanza: agente · puerta pendiente: 2
Ronda de revisión: 0

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|

## Notas
- D136 es la decisión de Jonnathan que exige AGENTS.md para el `op` nuevo.
- Hallazgos del código (para `plan`): `W_ELEMENTO_ALTERADO` no existe aún; la app no arma
  `LibraryRoots` (las funciones `user_library_root`, `company_library_root` y
  `official_library_root` del núcleo reciben el entorno ya leído y sirven para la app); el paso de
  deshacer por diferencias no guarda `Project.elementos` (hay que añadirlo para CA-02/CA-12);
  `asignar_modelo` hoy va por la rama de presentación de la sesión sin capas, `asignar_elemento`
  irá con las capas como `importar plan` (`aplicar_con_bibliotecas`, `apply_batch_in_layers`).
- `asignar_modelo` lo usan: la orden `biblioteca aplicar`, el selector del inspector, `hornear`
  (ayudas de ruta del manifiesto), la propiedad de proyecto, deshacer, reimportar (D64) y la
  prueba de pieza propia (ver «Tests existentes que cambian» de la spec).
- Una compilación a la vez en esta máquina.

## Bitácora
### 2026-12-15
- Hecho: spec en borrador con 19 CA y tres decisiones abiertas (D-1, D-2, D-3), con recomendación.
- Verificado: `documentos.py spec spec.md` → salida 1 con un único problema: «quedan [POR ACLARAR]»
  (D-1…D-3). Secciones, CA-NN y ARQ en orden. Al decidirlas, se quitan los marcadores y debe salir 0.
- Siguiente: puerta 1.

- 15/12: puerta 1 aprobada (D-1 a, D-2 a, D-3 a). Pendiente fuera de alcance: reimportar no traslada el `elemento` fijado; necesita ticket propio de F25 antes de la v1.
