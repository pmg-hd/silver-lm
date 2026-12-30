# Personajes de Aurelia

Cada lámina original contiene dos diseños. A ocupa la fila superior y B la inferior.
Conservamos las dos filas, de frente, tres cuartos, espalda y retrato. La selección
corresponde al dibujo. La aprobación del personaje 3D es un paso posterior.

| Lámina | Elección del autor | Claves de lectura |
| --- | --- | --- |
| [Mara](mara-options.png) | **A** | Cobre, capa petróleo, llama y farol en el bastón |
| [Teo](teo-options.png) | **B** | Pañuelo con cenefa, chaleco verde, compás y mandil |
| [Alba](alba-options.png) | **A** | Rizo marfil, trigo, cuello vino y delantal crema |
| [Inés](ines-options.png) | **A** | Trenza, lentes, pluma y cartas lacradas sobre pliegues |
| [Iria](iria.jpeg) | Referencia previa | [Estudio del modelo](../../.claude/skills/character-art-direction/references/iria.md) |

[approved.json](approved.json) fija las selecciones, las huellas SHA-256 de las láminas
y los rasgos que hay que cotejar. Al aprobar una revisión, guardar una lámina nueva con
nombre propio y conservar la anterior. Registrar a qué revisión reemplaza y quién
la eligió. Guardar las tomas del motor fuera de esta carpeta.

[Cómo comparar el resultado en el juego](../../.agents/skills/concept-fidelity/SKILL.md)

## Objetivo de acabado

Compará el [retoque y los estudios en cuatro vistas](turnarounds/README.md) con la
[guía de aceptación visual](../../.agents/skills/turnaround-review/SKILL.md).
La primera serie fue rechazada por su acabado. La semejanza de los rostros entre sí,
las terminaciones geométricas del pelo y los contactos de manos y objetos merecen
una nueva revisión en cada iteración. Un cambio de paleta por sí solo no resuelve esos problemas.

[Evaluación de la segunda serie y defectos por personaje](turnarounds/revision-02.md)

## Primera serie de modelos 3D

La primera serie queda como **antecedente rechazado**. La referencia para identidad y ropa sigue
siendo la lámina. Para juzgar la pose y el contacto, abrir también el diálogo real
y las tomas de movimiento de la galería.

| Diseño | Qué se cambió tras comparar con el dibujo | Qué revisar antes de aprobar |
| --- | --- | --- |
| Mara A | Separación de los mechones de la nuca, ceja levantada, agarre y gancho adelantado. Se abrió el plano para incluir el farol. | En el juego sostiene el bastón en lugar de apoyar el codo. El pie del bastón acompaña la cadera. Comprobar los apoyos y la lectura de la llama al girar. |
| Teo B | El pañuelo tiene cenefa y nudo. El gesto de hablar conserva el compás visible y la palma libre. | Comparar el volumen del flequillo con el de la lámina y la caída de las dos cintas desde atrás. |
| Alba A | La mecha nace en la raya. Se añadieron el lazo trasero y el cuenco con espigas sujeto con ambas manos. Se ajustaron mandíbula y mejillas. | Confirmar la edad que comunica el rostro y la sonrisa con la luz cálida de la posada. |
| Inés A | Aros bajos, pluma, trenza en bucle, medalla y sobres anclados a los pliegues. Se ajustaron la tapa y el apoyo de la mano. | La vista de tres cuartos del dibujo guía el lado del libro. Comprobar los dedos y el canto en ambos perfiles y al hablar. |

La carrera es una prueba de estrés para estos vecinos. En las tomas de prueba,
el cuenco de Alba puede cruzar el delantal y una bota de Inés puede asomar por
la falda. Antes de habilitar esas acciones para ellas hay que corregir esos contactos
y volver a revisar el ciclo. En la posada, el puente, el taller y la escribanía
los cuatro usan reposo y conversación.

Para reproducir la revisión, seguir los comandos de captura y galería del
[skill de fidelidad](../../.agents/skills/concept-fidelity/SKILL.md). El índice HTML
se abre localmente en el navegador. Las imágenes de prueba y las fichas individuales
se generan en target y los bocetos quedan versionables en esta carpeta.
