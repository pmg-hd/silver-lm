---
name: concept-fidelity
description: Diseñar, modelar, iterar o evaluar NPC originales de Silver LM contra bocetos aprobados. Usar antes de cambiar una receta de Look, el vestuario, los gestos, la cámara de diálogo o de presentar a un personaje como terminado. Exige comparación visual en el motor, evidencia por rasgo y revisión independiente.
---

# Fidelidad de personajes

Para los NPC con referencia de acabado, aplicá también [turnaround-review](../turnaround-review/SKILL.md).
Leé primero [dirección de arte](../../../.claude/skills/character-art-direction/SKILL.md).
Trabajá desde la raíz de silver-lm. Distinguí cuatro estados en cada entrega. Un dibujo
puede estar elegido, la malla en revisión, el personaje listo para mostrar o aprobado
por el autor. Sólo el autor concede el último estado.

## Fijar la referencia

1. Leé [approved.json](../../../docs/concept/approved.json) y abrí el PNG original completo.
   En estas láminas A es la fila superior y B la inferior. Marcá la fila en la ficha.
   No mezcles peinado, accesorios ni paleta de otra variante. Conservá las alternativas
   y el original byte por byte. Si falta la decisión, presentá los bocetos y pedí la elección.
2. Para un personaje nuevo guardá todas las opciones en docs/concept, registrá el nombre,
   archivo, SHA-256, variante y rasgos imprescindibles. Registrá cualquier ambigüedad entre
   vistas, por ejemplo qué mano lleva el libro. Explicá la elección al autor. Una excepción
   requiere aprobación explícita. Conservá el historial cuando haya una nueva lámina.
3. Anotá las proporciones observables del cuerpo en alturas de cabeza y las distancias
   entre ojos, mentón, cejas y nacimiento del pelo en anchos del rostro. Compará vistas
   del mismo lado, alineando pupilas en retrato y apoyo de pies en cuerpo entero. No
   deformes la referencia ni el render para simular coincidencia.

## Iterar en el motor

Hacé por lo menos tres pasadas, conservando las tomas anteriores en carpetas distintas.
En cada una anotá la diferencia, la zona, el cambio y la vista que lo demuestra. Un
defecto de una pasada bloquea la siguiente como candidata final. Podés probar hipótesis
en borradores. Usá los comandos de [tools/people](../../../tools/people/README.md).

1. **Silueta y rostro.** A 100 píxeles de alto identificá al personaje sin texto,
   escenario ni color. A tamaño nativo cotejá forma de mandíbula, edad, inclinación
   de párpados, brillo y degradado del iris, cejas, boca y gesto. Revisá ambos perfiles,
   frente y los dos tres cuartos. Una cara de plantilla o una emoción distinta exige rehacer.
2. **Corte y materiales.** Seguí desde la raya cada mechón que define la silueta.
   Verificá volumen detrás de la cabeza, puntas libres y masa de pelo contra Silver.
   Cotejá costuras, grosor, patrón, color dominante, luces, forro, pliegues y el reverso
   de cada prenda. Revisá todos los rasgos de la lista, incluso los que se vean sólo de
   espaldas. Exigí una pieza propia de pelo, prenda y objeto. Una textura plana sobre
   la cara o una imagen que sustituye geometría suspende la revisión.
3. **Actuación.** Compará reposo, parpadeo, sonrisa, habla, giro, arranque, zancada y
   frenada desde ambos lados. Comprobá dónde agarran los dedos y apoyan los objetos.
   Rechazá manos que desaparecen, cabello rígido, huecos, contacto perdido, parpadeo
   de superficies, bordes rotos, tela atravesada o ropa que corta la piel. Mirá además
   la escena de encuentro y el diálogo real. Rechazá luces que borren la expresión,
   recortes de la silueta distintiva y objetos tapados por la interfaz. Probá cualquier
   animación adicional que se vaya a habilitar. Registrá por separado las pruebas de
   estrés de movimientos que el personaje aún no realiza en el juego.

## Capturar y calificar

La herramienta sirve para los vecinos registrados que aparecen en el recorrido de
Aurelia. Para sumar una región, extendé el recorrido y sus comprobaciones antes de dar
por verificado un nuevo NPC. Generá el kit final y detené las ediciones mientras se
captura. Elegí una carpeta nueva para cada intento.

~~~powershell
$review = '.agents/skills/concept-fidelity/scripts/review.py'
python $review capture target/review-01
python .agents/skills/concept-fidelity/scripts/gallery.py target/review-01
python $review verify target/review-01 --only mara
python $review verify target/review-01
~~~

El comando de captura controla la geometría, prueba el vestuario, genera dieciséis hojas con
el render del juego, recorre Aurelia y crea dos fichas vacías por personaje. El segundo crea index.html junto a las tomas
para contrastar el retrato anterior, el retoque, el render actual, la lámina y el diálogo. Las
columnas siguen el orden del registro. Silver encabeza los grupos donde aparece.
Abrí los PNG al tamaño original. Buscá el encuentro y la charla en game/. Los segundos
4, 60, 72 y 86 son pistas para Mara, Teo, Inés y Alba. Confirmá visualmente cada cuadro.

- Entregá a otra persona o a un agente independiente la lámina, las capturas y esta
  rúbrica, sin adelantar tus opiniones. Cada uno completa sólo su propia ficha
  (artist o reviewer), con su identificador en by. Si falta un segundo revisor queda
  pendiente. No inventes nombres, valoraciones ni observaciones.
- En views y landmarks escribí una observación concreta por vista y por rasgo. En scene
  indicá dos rutas distintas como game/frame_00120.png. Para cada eje de scores elegí
  value de 1 a 5 y citá en view la vista o el fotograma que justifica why. No edites la
  huella de la captura. Anotá todos los defectos, incluidos los tres más importantes,
  en defects con zona y evidencia. Sólo si no quedan defectos usá [] y verdict pass.
  Dejá verdict revise ante diferencias y unreviewed si faltan imágenes.
- Completá comparison según [turnaround-review](../turnaround-review/SKILL.md). En cada
  rasgo fijá el objetivo, describí lo que muestra cada toma y dejá parity en false si
  hay una diferencia de calidad o en null si falta evidencia. No reutilices texto entre
  revisores. La comparación también es obligatoria con resultados técnicos perfectos.
- Para un NPC con nombre exigí **5 en silueta, cara, ojos, pelo, ropa, acabado, concepto
  y coherencia con el elenco**, y al menos 4 en color y actuación. Aplicá el mínimo
  por eje entre ambos revisores. Una diferencia de edad, una cara de plantilla, una
  prenda atravesada, una mano sin apoyo o cualquier otro defecto pendiente bloquean
  la entrega. Nunca compenses un defecto con una media alta.
- verify controla integridad y consistencia documental. La calidad visual requiere
  inspección. Rechazá comentarios genéricos, repetidos, inventados o contradictorios
  aunque el comando pase. Si cambia código, modelo, receta, lámina o evidencia,
  recapturá y cotejá de nuevo. No marques como aprobado ni publiques automáticamente.
