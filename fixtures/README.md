# Fixtures de protocolo

Fase 1: no hay capturas reales. Las fixtures sintéticas se construyen en
`crates/x32-core/tests/protocol.rs` y el simulador loopback inyecta pérdida,
duplicación y reordenación. `x32-cli --probe IP:PUERTO --capture archivo.osc`
captura explícitamente sin sobrescribir archivos; la procedencia debe adjuntarse
al incorporar una captura. Nunca clasificar una respuesta del sim como real.

Fase 0: no había capturas reales ni fixtures inventadas que aparentaran hardware.
Las pruebas actuales comprueban rechazo de versión y ausencia de capacidad
de escritura, no validan OSC.

En Fase 1, separar capturas hardware de mensajes sintéticos. Registrar por
fixture: fuente documental/captura, modelo y firmware si se conocen, fecha,
tipo OSC, unidad, longitud, resultado esperado y datos anonimizados. Incluir
paquetes truncados, tipos incorrectos y tamaños anómalos. No incorporar IPs
privadas identificables, credenciales ni datos de usuario sin necesidad.
