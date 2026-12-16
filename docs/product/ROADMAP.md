# Roadmap

El backlog fino por ticket sigue en [docs/18](../18-backlog.md) (§Orden de fases vigente) y el estado y
los traspasos en [docs/23](../23-estado-y-pendientes.md). Esta tabla es el nivel de épica que usa la
fábrica; cada épica nueva entra a la línea (entrevista → spec → plan → construir → revisar → entregar)
con su carpeta en `docs/changes/`.

| # | Épica | Por qué | Estado | Cambio |
|---|---|---|---|---|
| 1 | F14 Rendimiento | Métricas de rendimiento de VISION | entregada | anterior a la fábrica |
| 2 | F17 Familias paramétricas en Blender (D14) | Gemelo: piezas reales | entregada [POR CONFIRMAR: la cabecera de docs/18 aún dice «en curso»] | anterior a la fábrica |
| 3 | F20 Familias de referencia (D20) | Gemelo; ingesta guiada | entregada en lo esencial [POR CONFIRMAR] | anterior a la fábrica |
| 4 | F21 Topografía (D21) | Terreno real sin inventar cota | entregada en lo esencial [POR CONFIRMAR] | anterior a la fábrica |
| 5 | F15 Arquitectura y mantenibilidad (fachada, `Comando`, puertos) | Reduce el riesgo de todo lo demás | entregada salvo F15-13d (cerrar la visibilidad de los módulos) [POR CONFIRMAR] | anterior a la fábrica |
| 6 | F18 Revisión completa en la app y salidas que faltan | Revisar por objeto | entregada en lo esencial [POR CONFIRMAR] | anterior a la fábrica |
| 7 | F19 Entregables: Blender, IFC, planta y perfil (D19) | Entregar al CAD y al BIM | entregada en lo esencial [POR CONFIRMAR] | anterior a la fábrica |
| 8 | F23 Implantación de estructuras y recorrido (D96–D103) | Revisión en contexto | en curso | anterior a la fábrica |
| 9 | F24 Realismo y detalle: gemelo hasta el perno (D104–D120) | Gemelo; vitrinas A y C | en curso (fases 1 y 2 antes de F16) | anterior a la fábrica |
| 10 | F25 Biblioteca jerárquica (D127–D143) | Biblioteca con capas y versiones | en curso: hechos F25-01…05 y F25-12; F25-06 construido el 15/12 (falta revisar y la puerta 3); faltan F25-07, F25-21 y F25-24 (reimportar conserva el `elemento` fijado) para la v1 | anterior a la fábrica |
| 11 | F22 Idiomas: inglés y portugués (D54) | Usuarios de otros países | pendiente | — |
| 12 | F16 Release v1, con la prueba final F16-14 | Métrica de éxito de la v1 | pendiente | — |
| 13 | Auditoría de adopción, P1: C1–C6 (datos, seguridad, ingesta, contrato del `dato`, un solo escritor, cerrar sin perder) | Bloqueantes de la [auditoría](../audits/2026-12-15-adopcion/auditoria.md) | entregada el 15/12 (D146–D148 ratificadas) | `docs/changes/archive/2026-12-15-contrato-del-dato`, `…-un-solo-escritor`, `…-cerrar-sin-perder` |
| 14 | Auditoría de adopción, P2 y P3: C7–C15 | Observaciones de la auditoría | pendiente. Criterio: A47 (salir de un rechazo `E_PROJ_CAMBIO_EN_DISCO` sin cerrar la ventana) entra como cambio pequeño; observaciones abiertas del registro (SEG-09, UX-12, DAT-13, ING-09, C4-R1, C5-R1, C6-R2) | — |

Orden: un frente cerrado antes de abrir el siguiente, salvo F23, F24 y F25, que corren en paralelo
en archivos distintos (docs/18). Los frentes transversales (ordenar código, rendimiento,
Codegraph/Archify, guía de agentes, flujos deterministas, inventario de features) se revisan al cerrar
cada ticket.

Desde el 14/12 (decisión de Jonnathan), lo que queda de F23, F24 y F25 entra a la línea de la fábrica:
sus tickets pendientes se agrupan en cambios con spec y puertas, cada uno en su carpeta de
`docs/changes/`. Lo ya hecho queda como «anterior a la fábrica».
