# Diseño original de X32 Control Desk

Referencia visual del usuario, conservada sin modificar. Archivos copiados de la carpeta local `Downloads/diseño x32 js`; coinciden en nombre/tamaño con los adjuntos de esta conversación (el HTML adjunto se llama index(1).html).

- index.html, x32.css y x32.js: prototipo interactivo DEMO, sin acceso a la mesa.
- No se incluyen tsconfig.tsbuildinfo (caché de compilación) ni el .gitignore del prototipo; no son requisitos visuales.
- No importar x32.js como modelo/transportes de la app real. Sus cantidades, escalas y estados no acreditan el protocolo X32.
- La migración funcional conserva jerarquía, navegación y tokens; corrige textos, branding, tamaños/contraste, responsive y controles simulados.

El HTML original usa rutas absolutas /x32.css y /x32.js. Para previsualizar, sirve este directorio como raíz HTTP (por ejemplo con el servidor HTML de Bun fijado en el proyecto), no mediante file://. La implementación productiva resuelve y empaqueta sus propios recursos en ui/.
