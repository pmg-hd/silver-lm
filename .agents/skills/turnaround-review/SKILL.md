---
name: turnaround-review
description: Generar, archivar y contrastar referencias de personajes en cuatro vistas. Usar al adaptar un boceto, recibir una imagen corregida, retocar rostros o pelo, revisar ropa y agarres, o decidir si el modelo 3D de un NPC está a la altura del diseño elegido.
---

# Revisión de personajes en cuatro vistas

Usá [concept-fidelity](../concept-fidelity/SKILL.md) para las capturas y la ficha.
La unidad de revisión es un personaje en una versión concreta del motor.

## Fijar qué debe conservarse

1. Abrí la fila elegida de [la lámina original](../../../docs/concept/approved.json).
   Anotá la edad aparente, el gesto, el perfil, la forma del pelo y los objetos que lo
   identifican. Nombrá los lados desde el personaje. Compará la misma orientación.
2. Abrí [el retoque entregado por el autor](../../../docs/concept/turnarounds/author-paintover.png)
   junto al [render anterior](../../../docs/concept/turnarounds/engine-before.png).
   Tomá del retoque el acabado exigido. Si cambia una mano, un emblema o una prenda,
   mantené la decisión de la lámina elegida y registrá la discrepancia.
3. Abrí el [estudio de giro](../../../docs/concept/turnarounds/README.md). Usalo para
   estudiar los volúmenes. Señalá de antemano los ángulos dudosos y no los utilices
   para justificar cambios de identidad. Nunca presentes un retoque como captura del juego.

## Crear otra lámina cuando haga falta

- Guardá una captura genuina del motor y el boceto aprobado. Usá imagegen con esas dos
  entradas. Nombrá al personaje, su posición en la captura y la fila exacta. Aislá un
  solo personaje por lámina. Reutilizá los [pedidos guardados](../../../docs/concept/turnarounds/prompts.md).
- Pedí retratos grandes arriba y cuerpos enteros abajo a la misma escala, de frente,
  perfil, tres cuartos y espalda. Indicá nariz hacia el mismo lado, pies alineados,
  pose fija, colores locales planos, fondo liso, sin luces nuevas ni sombras proyectadas.
- Antes de usarla, compará las ocho figuras. Marcá cambios de proporción, lateralidad,
  apoyo, facciones, luz o material. Descartá la vista que contradiga al original.
  Si falla la identidad, repetí la generación desde el modelo y el original. Conservá
  cada intento, la petición exacta, las entradas y el motivo del descarte en una carpeta
  de revisión. No sobrescribas un original. Registrá el SHA-256 de cada referencia activa
  en references.json y repetí la captura tras actualizar el catálogo.

## Prueba visual previa a la puntuación

Abrí el índice generado por gallery.py. Primero observá las tres caras al mismo tamaño,
luego abrí los originales al 100 %. Compará el contorno a 100 px y el mismo retrato
en el diálogo. Alineá pupilas con escala uniforme y medí en anchos del rostro. Compará el
ángulo de los párpados, la distancia entre cejas y ojos, la anchura de mandíbula y la
altura entre boca y mentón. No estires la captura ni cambies la cámara para ocultar un defecto.

En las fichas artist y reviewer, cada persona registra su propia evidencia en comparison.
Para cada fila, escribí en target el rasgo visible en la referencia. En observed describí
qué se ve en cada toma requerida. Para meeting y dialogue usá los fotogramas de scene.
Fijá parity en true sólo si la intención y el acabado se sostienen en todas esas tomas.

| Campo | Qué observar | Qué obliga a volver al modelo |
| --- | --- | --- |
| identity | Frente y ambos tres cuartos, primero ocultando accesorios y pelo | El revisor sólo distingue al personaje por el vestuario, el color o el peinado. Se repiten boca, iris, mandíbula y edad. |
| expression | Reposo, sonrisa, parpadeo y diálogo | Ojo lejano cortado, mirada perdida, brillo que se despega, boca turbia, dientes en reposo o cejas sin intención. |
| hair | Raya, masas, huecos entre mechones, nuca y puntas vistas desde ambos lados | Tubos del mismo grosor, escalones, cortes rectos, cráneo expuesto o silueta de casco. |
| profile | Ambos perfiles sin espejar | Doble mentón dibujado, punta nasal plana, línea de pestañas rota, pelo o utilería que borra la expresión. |
| tailoring | Frente, reverso, ambos giros y gesto de hablar | Paños planos, placa en el escote, costura flotante, ribete roto, accesorio que cambia de lado. |
| contact | Marcha y carrera de frente y espalda, encuentro y charla | Dedos rígidos que cruzan el objeto, tela que atraviesa el cuerpo, talón que asoma, agarre perdido o prop suspendido. |

## Cerrar o devolver la revisión

- Un bloqueo alcanza para devolver el modelo. Dejá parity en false, verdict en revise
  y registrá en defects la zona, la toma, el problema y el cambio que debe probarse.
  Si falta una toma dejá parity en null y verdict en unreviewed.
- Compará con el objetivo elegido en cada pasada. La mejora relativa, el presupuesto
  de triángulos y una captura frontal bonita son insuficientes para cerrar la ficha.
- Hacé revisar los mismos archivos por otra persona sin comunicarle tus notas.
  Conservá el peor resultado en cada eje. El comando verify controla la evidencia y
  los umbrales. Sólo el autor aprueba el resultado artístico.
