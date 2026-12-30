# Aurelia · Revisión de ojos y pelo

**En revisión.** Los diseños elegidos son Mara A, Teo B, Alba A e Inés A. El
[retoque del autor](author-paintover.png) fija el nivel de acabado. Los cuatro
residentes se arman en Silver desde el kit de personas. Las pruebas de un GLB
en un visor externo no demuestran cómo se ven estos cuatro en el juego.

## Cambios observados

| Pasada | Problema y corrección | Dónde contrastar |
| --- | --- | --- |
| Materiales | La misma franja de brillo se repetía en cada rizo. Cambiaron las coordenadas de cada mechón, el dibujo del reflejo y su intensidad en los bordes. El iris conserva un borde oscuro y dos zonas de color. | Retrato de frente y ambos giros de 45°. Seguir la franja mientras se mueve la cámara. |
| Expresión | Algunas pestañas desaparecían contra la sien y el párpado cerrado dejaba una marca de tinta gruesa. Los extremos acompañan la animación del párpado. Se suavizó el pliegue y se separó la luz de la nariz y del labio del color de piel. | Comparar retrato, sonrisa, parpadeo y diálogo a resolución nativa. |
| Volumen | El flequillo claro de Alba recibía el material de tela. Ahora conserva la textura de pelo. Se ensancharon las ondas de Inés y se enderezó la punta central del flequillo de Teo. | Girar en ambos sentidos. Vigilar que los mechones conserven la caída y la separación en la nuca. |
| Contacto | En la serie 04 se cortaban un mechón de Mara y dos raíces de Teo, el aro de Inés pisaba el iris y los pulgares de Alba entraban en la sopa. Se alargó la curva de Mara, se afinaron las raíces sobre la oreja, se bajaron los anteojos y se abrió el agarre del cuenco. | Serie 05 en portrait_reverse, portrait_profile, portrait_right y la posada a los 86 segundos, respectivamente. |

## Diferencias que siguen abiertas

- En el perfil derecho de Mara, la vuelta del pelo junto al cuello sigue formando un ángulo. El farol compite con la silueta del flequillo en tres cuartos.
- En Teo las cintas todavía parecen rígidas de frente. En el retrato de tres cuartos el flequillo se funde con una ceja.
- En la posada los dedos de Alba ya quedan fuera de la sopa. Los dos pulgares se ven rígidos y el resplandor cálido reduce el contraste de las pestañas.
- La onda de Inés en tres cuartos aún pesa más que en el retoque. Las puntas que caen hacia el cuello necesitan mayor separación.

## Reproducir la prueba

Desde la raíz del juego, con un directorio de destino nuevo, ejecutar

~~~powershell
python -X utf8 .agents/skills/concept-fidelity/scripts/review.py capture target/aurelia-review-05
python -X utf8 .agents/skills/concept-fidelity/scripts/gallery.py target/aurelia-review-05
~~~

Abrir `index.html` en esa carpeta. La captura reúne 16 láminas y un recorrido de
95 segundos a 30 cuadros por segundo con una imagen guardada por segundo. Las
conversaciones de Mara, Teo, Inés y Alba se ven a los 4, 60, 72 y 86 segundos.
Las capturas y las fichas de revisión se generan localmente. El repositorio
conserva las fuentes del modelo, el kit y las referencias.
