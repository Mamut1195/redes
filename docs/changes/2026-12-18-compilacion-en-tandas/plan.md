# Plan: Compilación en tandas

| # | Ticket | Bloqueado por | Cubre |
|---|---|---|---|
| 01 | Medir el antes | — | CA-01 |
| 02 | Enlazador, depuración y nextest | 01 | CA-02, parte de CA-05 |
| 03 | Un binario de integración por crate | 02 | CA-03, CA-05 |
| 04 | Cola de compilación y tandas | 02 | CA-04, CA-06 |
| 05 | Guía de Dev Drive y Defender (Jonnathan) | — | parte de CA-05 |

01 → 02 → 03 en serie (todo compila); 04 se escribe en paralelo con 03 y se prueba después; 05 es un
documento. El orden de construcción de «Respaldo visual» sigue tras el 04: 05, 06 y 07 en paralelo en
worktrees con la cola, integración en tanda y un `check` completo, y luego su 08.
