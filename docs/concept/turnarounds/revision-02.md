# Evaluación de la segunda serie

**Devuelta para correcciones.** El objetivo visual sigue siendo el
[retoque aportado por el autor](author-paintover.png). La revisión externa y la
de modelado coincidieron en que la ropa y los accesorios todavía identifican
mejor al elenco que las caras. Las diferencias siguen visibles en los primeros
planos del motor. Los controles de malla y el límite de tamaño se cumplen.

| Modelo | Cambio comprobable respecto de la primera serie | Motivo por el que se devuelve | Prueba que debe superar |
| --- | --- | --- | --- |
| Mara A | El bastón deja ver el ojo en tres cuartos. El iris es verde y la estrella tiene cinco puntas. Las pecas acompañan los gestos. | Los brillos paralelos y la anchura repetida de los mechones endurecen el perfil. El flequillo oculta el ojo desde un lado. | En portrait_profile y portrait_reverse, seguir la ceja y el ojo sin que los tape la masa de pelo. Cotejar las dos siluetas del farol en left y right. |
| Teo B | Se distingue la cenefa naranja sobre la sien. La mandíbula es más ancha y una comisura se eleva antes que la otra. | Las cejas pesan demasiado para su gesto tranquilo. Las cintas parecen rígidas de perfil y las patas del compás se superponen al girar. | Comparar portrait, portrait_right, three_right y la charla a 60 segundos. Comprobar la expresión sin recurrir al pañuelo para identificarlo. |
| Alba A | Las mejillas ganaron volumen, se modeló el escote festoneado y el torso mantiene el cuenco más nivelado en carrera. | La madurez del rostro depende en exceso de los dos trazos a los lados de la boca. El lazo se ve plano de espaldas y el contacto de los dedos con el borde del cuenco sigue dudoso. | Revisar sonrisa y párpados en la posada. Exigir dedos apoyados por fuera del cuenco en right, talk y moving_front y volumen real en el lazo. |
| Inés A | Mirada elevada, aro más bajo, ondas asimétricas y más holgura entre muñeca y falda. | En left el agarre del registro sigue rígido. La capa de sobres corta los pliegues en escalones y el pendiente queda adelantado en portrait_reverse. | Revisar por separado nudillos y cantos del libro. Comprobar dónde nace cada pliegue y dónde se fija el pendiente. |

El clip genérico de agacharse omite la pose de residente. En la prueba de estrés
anterior el libro de Inés y el cuenco de Alba atravesaban el cuerpo o la ropa.
Esa animación sigue fuera de las acciones habilitadas para estas dos vecinas.
La captura de reposo, conversación y carrera no certifica ese movimiento.

Las tomas de la serie se generan en target/aurelia-review-02 mediante
[la herramienta de revisión](../../../.agents/skills/concept-fidelity/SKILL.md).
El índice permite abrir el PNG de cada toma al tamaño original. Para una nueva
versión, conservar esta evaluación y usar otra carpeta.

## Comprobación posterior al ajuste de cámara

En target/aurelia-review-03 se amplió el campo visual del diálogo de Mara. La toma
de los cuatro segundos muestra el farol entero y mantiene la cara fuera del panel a
1280 × 720. También se redujo la inclinación del párpado de Teo y se elevó una ceja.
Ambos cambios requieren mantener las objeciones anteriores abiertas hasta una nueva
revisión independiente. En la galería se señalan los defectos pendientes.
