# *Silver and the Last Meridian* — Game Design & Technical Specification (GDD/TDD)

**Género:** Acción-aventura 3D con elementos de RPG de acción

**Estética:** Anime estilizado de alta fidelidad (cel-shading moderno estilo *Genshin Impact* / *Wuthering Waves* con materiales PBR en metales y agua)

**Motor y stack base:** Rust + SDL3 + Backend gráfico moderno (`wgpu` o Vulkan/DX12/Metal vía `ash`/`wgpu`)

**Plataformas objetivo:** Windows y Linux (Fase 1) · macOS y Android (Fase 2) · iOS (Fase 3)

---

## 1. Visión General y Lore

### El mundo de Aetheris

Hace siglos, una civilización que unía la ingeniería de piedra con cristales de **éter azul** construyó **El Último Meridiano**, una red de cinco núcleos que estabiliza la gravedad de Aetheris. Sus anillos aún se ven en el cielo sobre montañas, valles fluviales y pueblos prósperos. Los templos se alzan sobre riscos y los acueductos salvan gargantas profundas. Las islas se encuentran en ríos, lagos y mares.

Sin embargo, el Meridiano ha comenzado a desestabilizarse. Ciudades prósperas, bosques de árboles colosales y llanuras de césped alto conviven ahora bajo la amenaza de una catástrofe inminente (**La Fractura**): si los cinco núcleos primarios colapsan, el cielo se desplomará sobre el mundo habitado.

### Protagonista: Silver

* **Origen:** Última heredera de la **Orden de las Valquirias Plateadas**, antigua guardia encargada de calibrar el Meridiano. Tras una traición interna décadas atrás, fue colocada en estasis, preservando su juventud.
* **Diseño y lore funcional:** Su *armorkini* plateada con filigrana dorada es un **traje de enlace ligero**. Los conductos de éter en la armadura requieren contacto directo con la piel para sincronizarse con su sistema nervioso, otorgándole reflejos sobrehumanos y agilidad extrema sin el peso de una armadura completa. Su cabello plateado con degradado pastel celeste y lavanda es consecuencia directa de la exposición prolongada al éter de la cápsula de estasis.
* **Objetivo:** Recorrer tanto ciudades habitadas que aún pueden salvarse como ruinas milenarias olvidadas para recalibrar o recuperar los **5 Fragmentos del Corazón Celestial** antes de que ocurra la Fractura.

### Antagonista: Soren Halberg (Comandante del Sindicato del Hierro)

* **Perfil:** Ex-arquitecto jefe e ingeniero de éter de brillante intelecto. Concluyó que los pueblos libres y la vieja Orden son incapaces de evitar el colapso. Su plan no es destruir el mundo, sino provocar una **"fractura controlada"** para monopolizar toda la energía del Meridiano bajo un régimen militarizado.
* **Estética:** Abrigo táctico oscuro con placas de acero mate, detalles en cobre industrial y una lanza-rifle alimentada por éter rojo inestable (contraste cromático directo con la plata y el azul celeste de Silver).
* **Filosofía:** Respeta a Silver como una reliquia extraordinaria de otra era, pero la considera ingenua por intentar salvar a todos sin aceptar sacrificios.

### Los 3 Enfrentamientos Progresivos con Soren

1. **Encuentro 1 — El Duelo del Puente (Final del Acto 1):** *Táctica y evasión.* Soren usa cobertura y disparos de precisión con su rifle-lanza. Obliga a usar el gancho de energía y la esquiva. Al romperle el primer escudo, detona los soportes del puente para retirarse con los datos que ya recolectó.
2. **Encuentro 2 — La Falla del Hierro (Final del Acto 2):** *Duelo de velocidad.* Soren equipa un exoesqueleto ligero que iguala la agilidad de Silver. Combate puro estilo *Stellar Blade* (combos de lanza con *parry* obligatorio) intercalado con fases donde salta a vigas elevadas y obliga a usar las *dual pistols*. Termina en empate técnico cuando el núcleo colapsa parcialmente.
3. **Encuentro 3 — El Último Meridiano (Clímax):** *Prueba integral.*
* *Fase 1:* Tiroteo con cobertura y parkour entre plataformas flotantes en movimiento.
* *Fase 2:* Combate cuerpo a cuerpo frenético con ventanas de *parry* estrechas mientras Soren canaliza éter rojo.
* *Fase 3:* Secuencia cinemática/jugable en caída controlada alternando gancho, espada y pistolas dobles en el aire.



---

## 2. Diseño de Niveles y Biomas

El juego combina **zonas vivas y habitadas** con **ruinas clásicas de exploración**.

* **Los Templos del Alba (Ruinas):** Santuarios de piedra en lo alto de las sierras, muros escalables, acertijos ambientales con el gancho de energía y guardianes mecánicos de piedra y plata.
* **[Camino del Acueducto](AURELIA.md#the-aqueduct-road):** Después del título, Silver salta desde el balcón, se balancea con el gancho y aterriza sobre el acueducto. El jugador recupera el control al terminar la voltereta. En la esclusa ya puede leer la cartelera, hablar con Iria y aceptar dos encargos opcionales en la cantera. Cada objetivo se marca por separado y las recompensas se cobran al regresar. Desde la cantera, la senda baja por la garganta hasta el molino, donde quedan cuatro soldados del Sindicato. Pasado el molino, el camino se abre entre las huertas y el puente sur.
* **[Aurelia](AURELIA.md) (Pueblo central del Acto 1):** En el barrio sur, Silver guarda las armas. Al verla con armadura y espada, Mara da por hecho que es cazarrecompensas y le pregunta cuánto cobra por recuperar el correo. Silver puede aclarar que solo busca alojamiento, ayudarla con el farol o hacerse cargo de las cartas. Alba, en la posada del mercado, ve la luz desde el otro lado del canal. Si las cartas llegan al muelle, Teo recibe noticias de su hermana y responde por Silver ante Inés, la escribana. Se gana un lugar en el pueblo por lo que hace por los vecinos. Para más adelante quedan el comercio, las mejoras de equipo y los accesos oeste, este y del Observatorio.
* **Barrios altos de Aurelia.** Tres escalinatas conectan la plaza con los telares del oeste y los jardines colgantes del este. En la posada, Alba sirve sopa y ofrece *La cometa de la posada*. Su nieta quiere que el padre pueda reconocer la casa desde el río. Silver busca el hilo en el taller y la cometa bajo la pérgola, en cualquier orden. Al volver, Alba le entrega un vial y cuelga la cometa reparada sobre el mostrador.
* **Valle de las Corrientes:** Al oeste de Aurelia, una zona independiente de praderas, bosques y aldeas amenazadas por los temblores y el Sindicato. Los primeros encargos de los vecinos llevan a buscar objetos, cazar criaturas, rastrear desaparecidos y recuperar pertenencias. La hierba alta permite cubrirse y acercarse con sigilo.
* **La Ciudadela Sumergida:** Ruinas medio inundadas con lagos detallados y secciones de **buceo** donde Silver explora cámaras submarinas, resuelve puzles de corriente y combate entre columnas.
* **La Falla del Hierro:** Complejo industrial y minero controlado por el Sindicato. Escenario de tiroteos intensos con cobertura y secuencias de escape/derrumbe estilo *Uncharted*.

---

## 3. Mecánicas de Juego (Gameplay Loop)

### Combate Híbrido (Fluido y sin fricciones)

* **Cuerpo a cuerpo estilo *Stellar Blade* (sin castigo *Souls*):** Centrado en **Parry Perfecto** (con destello y efecto de *hitstop*) y **Esquiva Perfecta** (ralentización breve del tiempo para contraatacar). Sin pérdida de progreso al morir ni barras de resistencia punitivas.
* **Dual Pistols estilo *Tomb Raider: Legend*:** Alternancia instantánea en medio de los combos sin guardar el arma. Podés elevar a un enemigo con la espada, hacer *parry* a un ataque lateral y rematarlo en el aire con una ráfaga de pistolas dobles.
* **Cobertura y tiroteos estilo *Uncharted*:** En áreas abiertas o frente a enemigos con armas de fuego, Silver puede deslizarse entre muros bajos, columnas y zonas de **césped alto**. Permite disparar a ciegas, apuntar con precisión a puntos débiles y destruir elementos del escenario (cristales inestables, pilares agrietados).

### Exploración y Movilidad

* **Parkour ágil:** Saltos encadenados, carrera breve por paredes, agarre automático de cornisas, deslizamiento por pendientes de piedra y volteretas de aterrizaje.
* **Soga y Gancho de Energía:** Integrado en sus brazales plateados (proyecta un haz de energía celeste).
* *En exploración:* Cruzar gargantas de un balanceo, escalar salientes altos y tirar de mecanismos.
* *En combate:* Atraerse rápidamente hacia enemigos distantes para iniciar un combo cuerpo a cuerpo, o arrancar escudos.


* **Natación y Buceo:** Animaciones fluidas en superficie e inmersión completa en zonas profundas (gestión de oxígeno diegética mediante un anillo sutil alrededor de la cadera/espalda o en el borde de la UI). Interacción con corrientes marinas y reliquias sumergidas.

### Misiones y Progresión RPG

* **Misiones principales:** Capítulos cinematográficos de ritmo alto que combinan exploración, puzles, combate y *set-pieces* de escape.
* **Misiones secundarias:** Contratos de cacería de guardianes élite, rescates en zonas amenazadas, carreras de parkour y recuperación de reliquias opcionales.
* **Árbol de habilidades (3 ramas):**
1. **Filo (Espada y Parry):** Amplía la ventana de *parry*, añade ondas de corte de éter y remates cinemáticos.
2. **Balística (Dual Pistols):** Munición elemental (hielo/rayo para aturdir), recarga automática tras esquiva perfecta y disparo en cámara lenta durante el parkour.
3. **Éter (Movilidad y Armorkini):** Mayor alcance del gancho, escudo temporal al esquivar y mejoras en la eficiencia de las placas plateadas (absorción de energía, velocidad de nado).


* **Sistema de Gemas y Equipo:** Engarce de cristales en la armadura y las armas que modifican estadísticas y efectos visuales.

---

## 4. Dirección de Arte y Físicas Visuales (Nivel AAA Anime)

El objetivo es combinar la limpieza cromática del anime (*Genshin Impact*) con un nivel técnico de materiales, iluminación y físicas de primer nivel.

### Silver: Materiales, Física y Reacción Ambiental

* **Pelo con físicas dinámicas:** Simulación de cadenas de huesos/resortes (*Verlet* o *Spring-Damper* por *compute shader*) aplicada a los mechones largos, moños laterales y cintas de la armadura. Reacciona al viento local, la inercia del parkour, las ondas de choque de combate y la flotabilidad bajo el agua.
* **Armorkini plateada (Híbrido Anime + PBR Metálico):**
* Mientras la piel y las telas usan *cel-shading* suave con rampa de color personalizada y *rim light* controlado, las **placas plateadas y filigranas doradas** utilizan un shader híbrido PBR metálico de alta reflectividad (`metallic = 1.0`, `roughness` mapeado con micro-detalles).
* Incorpora reflejos del entorno (combinación de *cubemaps* prefiltrados, *SSR* y, en calidad Ultra, reflejos en tiempo real o *ray-traced* si la GPU lo permite) para que el metal brille y refleje el cielo, el agua y los destellos de las pistolas.


* **Sistema de humedad y empapado (*Wetness System*):**
* Un parámetro de estado (`wetness: 0.0..1.0`) que aumenta al nadar, bucear, atravesar cascadas o bajo lluvia, y decae gradualmente al sol o con el viento.
* Al empaparse: la piel adquiere un brillo especular húmedo con gotas deslizándose; las telas (faldones azules y traje negro) oscurecen su albedo y reducen su rugosidad; el cabello se agrupa ligeramente reduciendo el rebote; y las placas metálicas muestran condensación y reflejos más nítidos.



### Entorno: Agua, Césped y Vegetación

* **Césped y Cobertura de Césped Alto:**
* Instanciado masivo en GPU (*GPU-driven instancing* con *compute shaders* y *culling* por frustum/distancia).
* **Interacción física:** Un *render target* de desplazamiento centrado en el jugador y enemigos aplasta y separa las briznas de césped al caminar, rodar o deslizarse.
* **Césped alto táctico:** Al agacharse dentro de él, la cámara ajusta sutilmente el ángulo, Silver reduce su silueta y un efecto de transparencia/dithering evita que las hojas tapen el centro de la pantalla.


* **Agua detallada y buceo:**
* Renderizado con olas de Gerstner, mapa de normales multicapa en movimiento, refracción en tiempo real, *caustics* proyectados sobre el fondo, espuma de contacto en orillas/rocas y *absorption* de color según profundidad.
* Transición visual limpia bajo el agua: niebla volumétrica acuática, partículas en suspensión, rayos de luz solar (*god rays*) y refracción en la superficie vista desde abajo.



---

## 5. Arquitectura Tecnológica (Rust + SDL3)

```text
[ Aplicación Principal (Rust) ]
   ├── core / ecs (hecs o bevy_ecs standalone)
   ├── window & input (SDL3 vía crate sdl3)
   ├── audio (kira / rodio o SDL3_audio + DSP espacial)
   ├── physics (rapier3d + solver propio de telas/pelo)
   ├── ui (sistema propio GPU-accelerated con vectores SDF / animaciones spring)
   └── renderer (wgpu sobre Vulkan / DX12 / Metal)
         ├── Pass 1: Compute (Césped culling, partículas, físicas de pelo/agua)
         ├── Pass 2: G-Buffer / Depth Prepass + Shadow Cascades
         ├── Pass 3: Forward+ Stylized PBR (Anime skin/cloth + PBR metals)
         ├── Pass 4: Water, Transparency & Subsurface/Volumetrics
         ├── Pass 5: Post-Process (Bloom, Tone Mapping, SSR, TAA/Upscaling)
         ├── Pass 6: Frame Generation Nativo (Motion Vectors + Optical Flow)
         └── Pass 7: Animated Vector UI Overlay

```

### Detalles del Stack

* **Lenguaje:** **Rust** (garantía de memoria segura sin *garbage collector*, excelente paralelismo con `rayon` para streaming de mundo y carga de assets).
* **Capa de sistema:** **SDL3** para gestión de ventanas, *input* unificado (teclado/ratón, mando PlayStation/Xbox con vibración háptica y eventos táctiles en Android/iOS) y detección de monitores/frecuencias de refresco.
* **Backend gráfico:** **`wgpu`** (abstracción moderna que compila nativamente a **Vulkan** en Windows/Linux/Android, **DirectX 12** en Windows y **Metal** en macOS/iOS). Permite escribir shaders una sola vez en **WGSL**.
* **ECS (Entity Component System):** Un ECS liviano en Rust para desacoplar lógica, renderizado y streaming de niveles.
* **Físicas:** **`rapier3d`** para colisiones del entorno, cápsula del personaje, *raycasts* de cobertura y gancho, complementado con un solver ligero propio para pelo, cintas y faldones.

### Estrategia Multiplataforma

| Plataforma | Backend Gráfico | Notas de Portabilidad |
| --- | --- | --- |
| **Windows (Fase 1)** | DirectX 12 / Vulkan | Objetivo principal de desarrollo y máximo nivel visual. |
| **Linux (Fase 1)** | Vulkan | Soporte nativo y optimización para Steam Deck (preset específico). |
| **macOS (Fase 2)** | Metal | Soporte nativo para Apple Silicon (Unified Memory). |
| **Android (Fase 2)** | Vulkan | Controles táctiles opcionales en UI + soporte nativo para mandos Bluetooth; escalado automático de resolución y simplificación de *compute shaders* de césped. |
| **iOS (Fase 3)** | Metal | Misma ruta de código que macOS con perfil térmico adaptado. |

---

## 6. UI y Sistema de Menús Animado

* **Estética:** Moderna, minimalista y geométrica, con tonos blanco perlado, azul éter (`#4FC3F7`), plata y acentos dorados sutiles. Transparencias tipo cristal esmerilado (*frosted glass* con desenfoque de fondo en tiempo real).
* **Renderizado GPU:** Dibujada mediante primitivas vectoriales **SDF (Signed Distance Fields)** para que los iconos, fuentes y marcos se vean completamente nítidos en 1080p, 4K o pantallas Retina/móviles.
* **Animaciones fluidas:** Todas las transiciones usan interpolación de resorte (*spring physics*), con entrada escalonada de elementos, paralaje sutil al mover el ratón/stick y **la propia Silver en 3D** reaccionando en tiempo real cuando abrís el menú (por ejemplo, gira para mirar sus pistolas al entrar al menú de Balística o se ajusta la armadura al entrar a Equipo).
* **HUD Diegético y Limpio:** Durante el combate o la exploración no invasiva, la interfaz se reduce al mínimo. Las recargas, el oxígeno bajo el agua y la energía del éter se muestran de forma integrada y desaparecen suavemente fuera de combate.

---

## 7. Opciones Gráficas y Rendimiento

El motor está diseñado desde cero para escalar desde GPUs integradas/móviles hasta PCs de gama alta.

### Panel de Opciones Gráficas

* **Presets globales:** *Bajo (Móvil / Integrada)*, *Medio*, *Alto*, *Ultra*, *Personalizado*.
* **Resolución y Escalado:** Nativa, Escalado Dinámico de Resolución (DRS), FSR / TAAU integrado.
* **Calidad de Materiales Metálicos y Reflejos (Armorkini):**
* *Bajo:* Cubemaps estáticos y especular estilizado.
* *Medio:* Cubemaps dinámicos de baja frecuencia + reflejo de entorno básico.
* *Alto:* Screen-Space Reflections (SSR) en placas metálicas y agua.
* *Ultra:* SSR de resolución completa + reflejos dinámicos de alta precisión y micro-normal mapping en metales.


* **Calidad de Agua:** Desde superficie estilizada simple (Bajo) hasta refracción completa, *caustics* y espuma física (Ultra).
* **Densidad y Física de Césped:** Control de distancia de dibujado, densidad de instancias y activación de interacción física con el personaje.
* **Físicas de Pelo y Ropa:** Tasa de actualización ajustable (completa / media / simplificada para ahorro de batería en móvil).
* **Efectos de Humedad (Wetness):** Básico (oscurecimiento simple) o Completo (gotas animadas + rugosidad dinámica).
* **Iluminación y Sombras:** Sombras en cascada (resolución y distancia), Oclusión Ambiental (SSAO/GTAO), *Bloom* y *God Rays*.

### Frame Generation Nativo y Performance

* **Pipeline de Frame Generation integrado:** El renderizador genera un buffer de **Vectores de Movimiento (*Motion Vectors*)** y **Profundidad** por frame de forma obligatoria (necesario tanto para TAA como para *motion blur*).
* **Interpolación propia:** Un pase en *compute shader* ejecuta estimación de flujo óptico ligero combinada con los vectores de movimiento del motor para sintetizar un fotograma intermedio entre dos frames reales.
* **Desacoplo de UI:** La interfaz vectorial se dibuja **después** de la generación de frames para evitar artefactos visuales (*ghosting* en textos e iconos).
* **Ventaja:** Permite que hardware de gama media o incluso dispositivos móviles alcancen una fluidez de 60–120 FPS percibidos sin depender exclusivamente de SDKs propietarios cerrados (NVIDIA/AMD), manteniendo además compatibilidad opcional con ellos en Windows si se desea.
* **Presupuesto de memoria y GPU:** Streaming asíncrono de texturas y geometría (mallas con LOD automático), *texture compression* (BC7 en escritorio, ASTC en móviles/macOS) y *pipeline cache* persistente para eliminar tirones de compilación de shaders (*shader stuttering*).

---

## 8. Hoja de Ruta Sugerida (Milestones)

1. **Prototipo Base (Vertical Slice Técnica):** Ventana SDL3 + `wgpu` en Rust, carga del modelo 3D de Silver con *cel-shading* anime, shader metálico PBR en su armadura, físicas básicas de pelo y escenario de prueba con césped interactivo y un lago con agua detallada.
2. **Core Gameplay Loop:** Controles de movimiento, parkour, soga/gancho de energía, transición fluida entre espada (*parry*/esquiva) y *dual pistols* + cobertura básica y sistema de humedad (*wetness*).
3. **UI Moderna y Opciones Gráficas:** Menú animado con SDF, panel completo de configuración gráfica (incluyendo el ajuste de reflejos metálicos) y primera versión del *Frame Generation* nativo.
4. **Contenido y Lore (Acto 1):** Tras el *Templo del Alba*, construir primero el camino de llegada y el pueblo de *Aurelia*. Después, abrir el *Valle de las Corrientes* para los primeros encargos. El acto culmina con el duelo contra Soren Halberg.
5. **Portabilidad y Pulido:** Optimización de memoria/LODs, pruebas en Linux, compilación para macOS (Metal) y adaptación de UI/controles táctiles para Android.

# *Silver and the Last Meridian* — Addendum a la Spec (GDD/TDD)

Acá tenés las nuevas secciones y condiciones integradas a la especificación del juego, manteniendo la misma estructura técnica y de diseño.

---

## 9. Sistema de Diálogos, Comercio e Ítems

### Sistema de Conversaciones (Dialogue System)

* **Formato visual:** Interfaz estilo RPG moderno / anime. Durante las charlas importantes, la cámara se acerca con un encuadre cinematográfico y **los modelos 3D** ejecutan animaciones faciales (*blendshapes*), gestos corporales y sincronización labial (*lip-sync*). Para diálogos breves o de exploración, se muestran cuadros compactos semitransparentes en la parte inferior con retratos 2D/3D dinámicos.
* **Estructura de datos:** Los diálogos se definen en archivos externos (JSON o RON) desacoplados del código, con soporte para:
* **Árboles de decisión y respuestas múltiples** (sin romper el ritmo de la historia, permitiendo indagar en el *lore* de Aetheris o elegir el tono de respuesta de Silver).
* **Banderas de estado (*flags*):** Las conversaciones registran decisiones, misiones aceptadas/completadas y reacciones de los NPCs al progreso de la Fractura.
* **Diálogos contextuales (*barks*):** Comentarios breves de Silver en tiempo real al explorar ruinas, esquivar ataques, bucear o enfrentarse a Soren Halberg.



### Comercio y Economía

* **Moneda del juego:** *Fragmentos de Éter* o *Aureos* (obtenidos al derrotar enemigos, completar misiones secundarias, abrir cofres en ruinas o vender reliquias).
* **Tiendas en *Aurelia* y puestos de avanzada:** Mercaderes especializados (Herrero de Éter, Botica/Alquimista, Coleccionista de Reliquias) con menús animados integrados en la UI vectorial.
* **Catálogo de compras:**
* **Pociones y consumibles:** Viales de curación (vida instantánea y regeneración en el tiempo), viales de éter (recarga rápida de energía para el gancho/combos), tónicos de resistencia elemental y ampollas de oxígeno extra para secciones de buceo largas.
* **Munición y utilidades:** Cargas elementales para las *dual pistols* (hielo/rayo), kits de mejora de armadura y cebos/señuelos tácticos para el sigilo en césped alto.
* **Gemas y planos:** Cristales pasivos para engarzar en la *armorkini* plateada y planos para desbloquear variantes estéticas.


* **Acceso rápido en combate:** Rueda o cruceta de acceso rápido (*quick-slots*) para consumir pociones sin pausar la acción o con una ralentización sutil.

---

## 10. Música Dinámica y Reactiva (`tono`)

En lugar de pistas estáticas pregrabadas que cortan bruscamente entre exploración y combate, el juego implementará un motor de **música dinámica y adaptativa** utilizando [`https://github.com/marmikshah/tono`](https://github.com/marmikshah/tono).

* **Adaptación al contexto en tiempo real:** El sistema de audio escuchará el estado del ECS del juego (nivel de amenaza, estado de sigilo en césped alto, inmersión bajo el agua, vida baja de Silver o fase actual del jefe) para transicionar capas, intensidad, tempo o arreglos musicales sin cortes perceptibles.
* **Estados musicales principales:**
* *Exploración tranquila:* Instrumentación ligera y atmosférica en ciudades como *Aurelia* o llanuras abiertas.
* *Exploración en ruinas / Misterio:* Capas más reverberantes y sutiles al adentrarse en los *Templos del Alba* o la *Ciudadela Sumergida*.
* *Sigilo / Cobertura:* Pulso rítmico contenido cuando Silver está agachada en césped alto cerca de patrullas.
* *Combate estándar / Jefe:* Transición hacia percusión, cuerdas y metales intensos, escalando en las 3 fases de los enfrentamientos contra Soren Halberg.
* *Inmersión / Buceo:* Aplicación automática de filtrado acústico (paso bajo) y capas ambientales subacuáticas cuando la cámara se sumerge.



---

## 11. Licencia, Assets Libres y Créditos

* **Licencia del proyecto:** **MIT License**. Todo el código fuente original del motor y del juego se distribuye bajo los términos permisivos de MIT.
* **Política de assets de terceros (Audio, Voces, Modelos, Texturas, Fuentes):**
* Todos los recursos externos (efectos de sonido, bancos de audio, voces libres, texturas PBR, *skyboxes*, fuentes tipográficas y *assets* de soporte) se obtendrán de fuentes de **libre distribución** (por ejemplo: Creative Commons CC0 / CC-BY, dominios públicos o licencias permisivas explícitas) **estrictamente compatibles con la licencia MIT**.
* Se llevará un registro obligatorio (`ASSETS_LICENSE.md` o similar en el repositorio) documentando la URL de origen, autor, licencia exacta y cualquier modificación realizada a cada recurso.


* **Pantalla de Créditos integrada:** El juego incluirá una sección de Créditos accesible desde el menú principal (y al finalizar la campaña) donde se listarán y agradecerán automáticamente todos los autores de assets, audio, voces, librerías open-source y herramientas (como SDL3, `wgpu`, `rapier3d`, y `tono`).

---

## 12. Estándares de Desarrollo y Localización (i18n)

* **Código y documentación en inglés:** Como regla estricta del proyecto, **todo el código fuente** (nombres de variables, funciones, structs, commits, shaders WGSL, archivos de configuración), los comentarios técnicos y la **documentación** (README, arquitectura, guías de contribución y `ASSETS_LICENSE.md`) estarán escritos exclusivamente en **inglés**.
* **Idiomas soportados en el juego (Texto / UI / Diálogos / Subtítulos):**
1. **English** (Inglés — idioma base de referencia para *keys* de traducción).
2. **Español (neutro)** (sin modismos regionales marcados, redactado para ser natural en toda Hispanoamérica y España).
3. **日本語 (Japanese)** (con soporte completo de fuentes CJK en el renderizador SDF vectorial de la UI).


* **Arquitectura de localización:** Ningún texto visible en el juego estará *hardcodeado* en Rust. Toda la interfaz, descripciones de ítems, árboles de habilidades y diálogos se cargarán mediante tablas de claves (ej. JSON/Fluent/RON) intercambiables en caliente desde el menú de opciones.

---

## 13. Actualización de la Hoja de Ruta (Milestones)

* **En el Milestone 2 (Core Gameplay):** Sumar la base del **sistema de diálogos e ítems/pociones** junto con la integración inicial de **`tono`** para pruebas de audio reactivo entre exploración, sigilo en césped alto y combate.
* **En el Milestone 3 (UI y Opciones):** Integrar el motor de **localización (EN / ES neutro / JA)** en la UI SDF con carga de fuentes japonesas, la interfaz de tiendas/inventario y la **pantalla de créditos**.
* **En el Milestone 4 (Contenido):** Redactar los primeros diálogos del Acto 1 en inglés (y traducir a español neutro y japonés) e incorporar los primeros assets y efectos de sonido libres debidamente registrados en `ASSETS_LICENSE.md`.
