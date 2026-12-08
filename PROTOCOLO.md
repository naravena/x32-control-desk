# Protocolo v2 — Fase 0

4A: no se activan rutas headamp/AES50/Card/User Routing sin mapa por firmware
y procedencia. Atención: el código legacy llama XLR a `/outputs/main/NN`,
pero no se da por demostrada su correspondencia física XLR; debe verificarse
el parcheo de salidas antes de etiquetarlo así en v2. La vista v2 permanece
deshabilitada. No se convierte una etiqueta histórica en evidencia de hardware.

No se introducen rutas OSC nuevas ni se habilita protocolo en v2 en esta fase.
El código OSC funcional permanece sin modificaciones en legacy.
Fuente futura: [Patrick-Gilles Maillot](https://github.com/pmaillot/X32-Behringer)
y capturas reales con procedencia registrada.

| Elemento dudoso heredado | Tipo/unidad | Fuente/estado |
|---|---|---|
| `/-stat/talk/{A|B}` | Int; valores pulsación/liberación por verificar | Candidato histórico; deshabilitado, requiere captura/documentación |
| `/config/talk/{A|B}/destmap` | Int; bits de destinos por verificar | Referencia Maillot citada en histórico; v2 deshabilitado |

No se manipula hardware ni se acredita lectura/escritura por la simulación.
La tabla documenta dudas existentes, no rutas verificadas nuevas. La Fase 1
deberá registrar tipo, unidad y fuente de cualquier ruta nueva/dudosa añadida.
# Revisión de procesado (2026-12-09)

Fuente consultada: Maillot, revisión `73870aa103bde6d7f5fe6898e837188b1107b3ea`,
[X32Channel.h](https://github.com/pmaillot/X32-Behringer/blob/73870aa103bde6d7f5fe6898e837188b1107b3ea/X32Channel.h),
[X32Bus.h](https://github.com/pmaillot/X32-Behringer/blob/73870aa103bde6d7f5fe6898e837188b1107b3ea/X32Bus.h) y
[SetSceneParse.c](https://github.com/pmaillot/X32-Behringer/blob/73870aa103bde6d7f5fe6898e837188b1107b3ea/SetSceneParse.c).

La ruta heredada `/ch/NN/eq/B/on` (y equivalente bus) no aparece en esos
catálogos: **por verificar, excluida de consultas/escritura v2**, no simulada como
capacidad real. El bypass global `/eq/on` sí existe. Legacy no se modifica.
Las escalas float normalizadas conocidas se presentan en core: EQ frecuencia
20–20000 Hz/log, ganancia −15…15 dB, Q 10…0,3/log inversa; trim −18…18 dB;
HPF 20–400 Hz/log; Gate umbral −80…0/rango 3…60 dB; Dynamics umbral −60…0,
knee 0…5, makeup 0…24 dB; ataque 0…120 ms, hold 0,02…2000/log y release
5…4000 ms/log. No acredita la respuesta DSP ni hardware: coeficientes/tipos
Vintage y corte exactos requieren otra fuente/captura; curva exacta pendiente.
