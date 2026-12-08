# Protocolo v2 — Fase 0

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
