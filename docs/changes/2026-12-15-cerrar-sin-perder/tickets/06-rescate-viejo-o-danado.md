# 06: Un rescate viejo o dañado no se carga y la app dice por qué

**Qué construir:** si el rescate junto al `.redes` tiene otra revisión base (alguien guardó después),
la app no lo carga y ofrece Descartar o Conservar, diciendo dónde está, por qué no se recupera y que el
próximo cierre con cambios lo reemplaza. Si el rescate no se puede leer (JSON cortado u otro esquema),
la app abre el `.redes`, la barra dice que el rescate no se puede leer y dónde está, y no lo borra.

**Bloqueado por:** 05

**Modo:** AFK

**Cubre:** CA-07, CA-09

**Dimensiones:** UX, SEG, DAT, PRU

## Criterios de aceptación
- [ ] Con un rescate de otra revisión base, abrir no lo carga y ofrece Descartar o Conservar con su
  ubicación, el motivo y el aviso de reemplazo; Conservar lo deja en disco y Descartar lo borra (CA-07).
- [ ] Con un rescate de JSON cortado o de otro esquema, la app abre el `.redes`, la barra lo dice con
  su ubicación y el rescate sigue en disco (CA-09).
- [ ] SEG: un rescate dañado nunca produce un pánico ni carga nada a medias; DAT: ningún camino de este
  ticket borra un rescate sin que el revisor lo elija.
- [ ] UX/PRU: los mensajes dicen qué hacer; mutación de la etiqueta `rescate-viejo` sin
  sobrevivientes.
