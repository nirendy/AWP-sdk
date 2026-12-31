#[derive(Debug, Hash, Clone, Copy, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    En,
    Es,
}

macro_rules! messages {
    ($($key:ident => $en:literal, $es:literal;)+) => {
        impl Locale {
            $(
                pub const fn $key(self) -> &'static str {
                    match self {
                        Self::En => $en,
                        Self::Es => $es,
                    }
                }
            )+
        }
    };
}

messages! {
    menu => "Interactive tutorial", "Tutorial interactivo";
    help_hint => "Show or hide the tutorial", "Mostrar u ocultar el tutorial";
    start => "Start interactive tutorial", "Iniciar el tutorial interactivo";
    restart => "Restart interactive tutorial", "Reiniciar el tutorial interactivo";
    palette_hint => "Try short lessons in this window", "Prueba lecciones breves en esta ventana";
    restart_hint => "Clear your progress and start over", "Borra tu progreso y vuelve a empezar";
    setting => "Tutorial", "Recorrido";
    setting_hint => "Learn to use Studio in this window", "Aprende a usar Studio en esta ventana";
    setting_start => "Start tour", "Iniciar recorrido";
    completed => "Completed", "Completado";
    not_completed => "Not completed", "Sin completar";
    click => "Where to click", "Dónde hacer clic";
    press => "What to press", "Qué teclas pulsar";
    try_now => "Try it now", "Pruébalo";
    done => "Done", "Hecho";
    back => "Back", "Atrás";
    show => "Show me", "Ver";
    show_hint => "Open this feature behind the card", "Abre esta función detrás de la tarjeta";
    next => "Next", "Siguiente";
    finish => "Finish", "Finalizar";
    close => "Close the tutorial", "Cerrar el tutorial";

    lookup => "Find help", "Buscar ayuda";
    search_hint => "Search lessons, terms, commands or sections", "Busca lecciones, términos, comandos o secciones";
    product_terms => "Product terms", "Términos del producto";
    workspace_terms => "Workspace terms", "Términos del espacio de trabajo";
    lessons => "Lessons", "Lecciones";
    commands => "Commands", "Comandos";
    sections => "Sections", "Secciones";
    language => "Language", "Idioma";
    no_results => "No matches", "Sin resultados";
    usage => "Usage: awp guide <en|es> <default|vim> <mac|linux|windows>", "Uso: awp guide <en|es> <default|vim> <mac|linux|windows>";

    show_all => "Show", "Mostrar";
    hidden_all_hint => "Show the whole workspace to see these items.", "Muestra todo el espacio de trabajo para ver estos elementos.";
    view_whole => "Whole workspace", "Todo el espacio de trabajo";
    view_search => "Find a receiver", "Buscar un destinatario";
    view_add => "Add to the view", "Añadir a la vista";
    view_remove => "Remove from the view", "Quitar de la vista";
    receives => "Receives", "Recibe";
    receives_hint => "Show everything that reaches this receiver", "Mostrar todo lo que recibe este destinatario";
    owns => "Owns", "Define";
    owns_hint => "Show only what this owner defines", "Mostrar solo lo que define este responsable";

    places_title => "Explore Places", "Explora Places";
    places_what => "Each place answers a different question about your agents.", "Cada sección responde a una pregunta sobre tus agentes.";
    places_note_1 => "Delivery, Instructions and Reasons: who gets what, where it is written and why.", "Delivery, Instructions y Reasons: quién recibe qué, dónde está escrito y por qué.";
    places_note_2 => "Projects, Findings and Changes: how work is organized, what is wrong and what you changed.", "Projects, Findings y Changes: cómo se organiza el trabajo, qué falla y qué cambiaste.";
    places_click => "Find Places at the top of the left sidebar.", "Busca Places en la parte superior de la barra lateral izquierda.";
    places_try => "Open a different place.", "Abre otra sección de Places.";

    delivery_title => "What each agent gets", "Qué recibe cada agente";
    delivery_what => "Delivery lists what reaches a receiver and whether each installed copy matches its source.", "Delivery muestra qué recibe cada destinatario y si cada copia instalada coincide con su original.";
    delivery_note_1 => "The top bar counts tokens for Our text, On demand and Runtime.", "La barra superior cuenta los tokens de Our text, On demand y Runtime.";
    delivery_note_2 => "Use the Harness buttons to see the same receiver in another harness.", "Usa los botones de Harness para ver el mismo destinatario en otro entorno.";
    delivery_note_3 => "Left out: not approved lists items awaiting approval.", "Left out: not approved muestra los elementos pendientes de aprobación.";
    delivery_click => "Choose Delivery in Places, then a profile and a table row.", "Elige Delivery en Places, luego un perfil y una fila de la tabla.";
    delivery_try => "Select another Delivery row or switch harnesses.", "Elige otra fila de Delivery o cambia de entorno.";
    delivery_without => "There is no other row. Open another item under Delivery in the sidebar.", "No hay otra fila. Abre otro elemento de Delivery en la barra lateral.";

    details_title => "Peek and the Details pane", "Vista rápida y panel Details";
    details_what => "The Details pane explains the selected row. Peek shows the same facts beside the row.", "El panel Details explica la fila seleccionada. La vista rápida muestra los mismos datos junto a la fila.";
    details_note_1 => "Why it is here lists all paths to the item without double-counting its tokens.", "Why it is here muestra todas las rutas al elemento sin duplicar el recuento de tokens.";
    details_note_2 => "Uses and Used by link to related items.", "Uses y Used by enlazan con elementos relacionados.";
    details_note_3 => "The pane starts closed in narrow windows. Use More actions to show or hide it.", "En ventanas estrechas, el panel empieza cerrado. Usa More actions para mostrarlo u ocultarlo.";
    details_click => "Select a row in the main pane. Read Details on the right.", "Selecciona una fila del panel principal. Consulta Details a la derecha.";
    details_try => "Peek at a row or toggle the Details pane.", "Abre la vista rápida de una fila o cambia la visibilidad de Details.";

    view_note_1 => "Switch between everything the receiver gets and only what it defines.", "Alterna entre todo lo que recibe el destinatario y solo lo que define.";
    view_note_2 => "Select the whole workspace to clear the filter.", "Selecciona todo el espacio de trabajo para quitar el filtro.";

    surfaces_title => "Surfaces and overlap", "Superficies y coincidencias";
    surfaces_what => "A surface is where an agent reads instructions. Look for text that different owners define.", "Una superficie es donde un agente lee instrucciones. Busca texto definido por distintos responsables.";
    surfaces_note_1 => "Who is responsible maps topics to their owners.", "Who is responsible muestra quién se encarga de cada tema.";
    surfaces_note_2 => "Overlap and drift compares texts side by side.", "Overlap and drift compara los textos en paralelo.";
    surfaces_note_3 => "Choose Keep one owner, Intended copy, Not the same or Later. The workspace file stores your choice.", "Elige Keep one owner, Intended copy, Not the same o Later. El archivo del espacio de trabajo guarda tu decisión.";
    surfaces_click => "Open Instructions, then Surfaces. Choose Overview above the page.", "Abre Instructions y luego Surfaces. Elige Overview en la parte superior.";
    surfaces_try => "Select another row in the Surfaces overview.", "Selecciona otra fila en la vista general de Surfaces.";
    surfaces_without => "There is no other surface. Switch between Group and Overview.", "No hay otra superficie. Alterna entre Group y Overview.";

    patches_title => "Skill and software patches", "Parches de habilidades y de software";
    patches_what => "A skill patch edits an external skill. A software patch records a workaround for a tool bug.", "Un parche de habilidad cambia una habilidad externa. Un parche de software registra cómo evitar un fallo de una herramienta.";
    patches_note_1 => "External skills shows each patch on its base. Delivery marks the skill as Patched.", "External skills muestra cada parche sobre su original. Delivery marca la habilidad como Patched.";
    patches_note_2 => "Software patches shows where each patch applies, why, until when and the bug premise.", "Software patches muestra dónde se aplica el parche, por qué, hasta cuándo y la premisa sobre el fallo.";
    patches_note_3 => "Review a patch for removal when its premise is false or its review is due.", "Valora retirar el parche si su premisa es falsa o llega la fecha de revisión.";
    patches_click => "Open Instructions, then External skills or Software patches.", "Abre Instructions y luego External skills o Software patches.";
    patches_try => "Open Software patches or External skills.", "Abre Software patches o External skills.";

    policies_title => "Shared policies", "Políticas compartidas";
    policies_what => "A policy groups rules that receivers share through their loadouts.", "Una política agrupa reglas que los destinatarios comparten mediante sus conjuntos de instrucciones.";
    policies_note_1 => "Each rule shows how it is enforced, its approval status and which files it covers.", "Cada regla indica cómo se aplica, su estado de aprobación y a qué archivos afecta.";
    policies_note_2 => "Expected outcomes lists test cases. An external checker runs them, not Studio.", "Expected outcomes enumera casos de prueba. Los ejecuta un verificador externo, no Studio.";
    policies_click => "Open Instructions, then Policies. Select a policy.", "Abre Instructions y luego Policies. Elige una política.";
    policies_try => "Open the Policies page or a policy.", "Abre la página Policies o una política.";
    policies_without => "No policies to show. Select Policies in the sidebar or switch between Group and Overview.", "No hay políticas que mostrar. Elige Policies en la barra lateral o alterna entre Group y Overview.";

    reasons_title => "Reasons, glossary and what-if", "Motivos, glosario e hipótesis";
    reasons_what => "Reasons groups the premises, principles and decisions behind instructions by approval status.", "Reasons agrupa las premisas, los principios y las decisiones que justifican las instrucciones según su estado de aprobación.";
    reasons_note_1 => "Sort by Priority, Confidence or Review due to see what needs attention first.", "Ordena por Priority, Confidence o Review due para decidir qué revisar primero.";
    reasons_note_2 => "Glossary groups the uses of each term. A text mention is not a dependency.", "Glossary agrupa los usos de cada término. Una mención en el texto no implica una dependencia.";
    reasons_note_3 => "What if shows what no longer holds if a premise is false.", "What if muestra qué deja de ser válido si una premisa es falsa.";
    reasons_click => "Choose Reasons in Places. Use Sort, Glossary or What if.", "Elige Reasons en Places. Usa Sort, Glossary o What if.";
    reasons_try => "Change the sort order or open a reason.", "Cambia el orden o abre un elemento de Reasons.";

    projects_title => "Projects and group pages", "Proyectos y páginas de grupo";
    projects_what => "Projects lists each project's links, findings and changes in a sortable table.", "Projects muestra los enlaces, problemas y cambios de cada proyecto en una tabla que puedes ordenar.";
    projects_note_1 => "Use pins, collections and saved views to keep your selection.", "Conserva tu selección con elementos fijados, colecciones y vistas guardadas.";
    projects_note_2 => "On the map, a solid arrow means Depends on. A dashed line shows a weaker link.", "En el mapa, una flecha continua indica Depends on. Una línea discontinua indica un vínculo más débil.";
    projects_note_3 => "Explore a group through Summary, Composition, Members and Detail.", "Explora un grupo en Summary, Composition, Members y Detail.";
    projects_click => "Choose Projects in Places, then a table row.", "Elige Projects en Places y luego una fila de la tabla.";
    projects_try => "Open a project.", "Abre un proyecto.";
    projects_without => "No projects to show. Select Projects in the sidebar or open a loadout's group page.", "No hay proyectos. Elige Projects en la barra lateral o abre la página de grupo de un conjunto.";

    tabs_title => "Tabs: compare, edit and save", "Pestañas: comparar, editar y guardar";
    tabs_what => "Pages open in tabs. An italic title marks a preview that the next page replaces.", "Las páginas se abren en pestañas. Un título en cursiva indica una vista previa que la siguiente página reemplazará.";
    tabs_note_1 => "Double-click a preview tab or edit its text to keep it open.", "Haz doble clic en la pestaña de vista previa o edita el texto para mantenerla abierta.";
    tabs_note_2 => "A star marks a tab with unsaved changes.", "Una estrella indica que la pestaña tiene cambios sin guardar.";
    tabs_note_3 => "Use the split button to compare tabs or harnesses side by side.", "Usa el botón de división para comparar pestañas o entornos en paralelo.";
    tabs_note_4 => "To edit a file, choose Source or Split above the page, then click in the text and type.", "Para editar un archivo, elige Source o Split en la parte superior. Haz clic en el texto y escribe.";
    tabs_click => "Choose a tab or the split button at the right end of the tab bar.", "Elige una pestaña o el botón de división a la derecha de la barra de pestañas.";
    tabs_try => "Switch tabs or compare them side by side.", "Cambia de pestaña o compara pestañas en paralelo.";

    search_title => "Find a name or search file contents", "Buscar por nombre o dentro de archivos";
    search_what => "The palette opens items, pages and commands by name. Search in files finds text across the workspace.", "La paleta abre elementos, páginas y comandos por nombre. Search in files busca texto en todo el espacio de trabajo.";
    search_note_1 => "Use Match case to distinguish capitals and Path contains to filter file paths.", "Usa Match case para distinguir mayúsculas y minúsculas y Path contains para filtrar rutas.";
    search_note_2 => "Open a match to go straight to its line in the file.", "Abre un resultado para ir a la línea correspondiente del archivo.";
    search_click => "Use the search button in the title bar or choose Search in files under More actions.", "Usa el botón de búsqueda de la barra de título o elige Search in files en More actions.";
    search_try => "Open the command palette or Search in files.", "Abre la paleta de comandos o Search in files.";

    workspace_title => "Workspace, findings, changes and settings", "Espacio de trabajo, problemas, cambios y ajustes";
    workspace_what => "Workspace & Sources shows the workspace file, read-only rules and output targets.", "Workspace & Sources muestra el archivo del espacio de trabajo, las reglas de solo lectura y los destinos de salida.";
    workspace_note_1 => "Findings lists problems. Changes shows edits. Publish previews token changes for each receiver.", "Findings enumera problemas. Changes muestra cambios. Publish anticipa cómo variarán los tokens de cada destinatario.";
    workspace_note_2 => "Set the theme, text size and navigation keys in Settings. Reset restores a setting.", "Configura el tema, el tamaño del texto y las teclas de navegación en Settings. Reset restablece cada ajuste.";
    workspace_click => "Click the workspace name at the top left or a count in the status bar.", "Haz clic en el nombre del espacio de trabajo arriba a la izquierda o en un contador de la barra de estado.";
    workspace_try => "Open Workspace & Sources, Findings, Changes or Settings.", "Abre Workspace & Sources, Findings, Changes o Settings.";

    key_sidebar => "Sidebar", "Barra lateral";
    key_move => "Move", "Moverse";
    key_previous_difference => "Previous difference", "Diferencia anterior";
    key_difference => "Next difference", "Siguiente diferencia";
    key_peek => "Peek", "Vista rápida";
    key_source => "Open source", "Abrir el original";
    key_details => "Details pane", "Panel Details";
    key_view => "View as", "Ver como";
    key_add => "Add another name", "Añadir otro nombre";
    key_delivery => "Delivery", "Ir a Delivery";
    key_instructions => "Instructions", "Ir a Instructions";
    key_open => "Open", "Abrir";
    key_reasons => "Reasons", "Ir a Reasons";
    key_uses => "Show uses", "Ver usos";
    key_peek_uses => "Peek at uses", "Vista rápida de usos";
    key_projects => "Projects", "Ir a Projects";
    key_compare => "Compare", "Comparar";
    key_previous_tab => "Previous tab", "Pestaña anterior";
    key_next_tab => "Next tab", "Pestaña siguiente";
    key_close_tab => "Close", "Cerrar";
    key_reopen => "Reopen", "Volver a abrir";
    key_back => "Go back", "Volver";
    key_forward => "Go forward", "Avanzar";
    key_previous_pane => "Previous pane", "Panel anterior";
    key_pane => "Next pane", "Panel siguiente";
    key_previous_mode => "Previous page view", "Vista anterior";
    key_mode => "Next page view", "Vista siguiente";
    key_save => "Save", "Guardar";
    key_save_all => "Save all", "Guardar todo";
    key_palette => "Palette", "Paleta";
    key_search => "Search in files", "Buscar en archivos";
    key_findings => "Findings", "Ir a Findings";
    key_changes => "Changes", "Ir a Changes";
    key_settings => "Settings", "Ir a Settings";
    key_tour => "This tutorial", "Este tutorial";
    key_compile => "Compile", "Compilar";
    key_import => "Import external skill", "Importar habilidad externa";
    key_refresh => "Sync", "Sincronizar";
}

impl Locale {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
        }
    }

    pub fn from_tag(tag: &str) -> Self {
        let language = tag.trim().split(['-', '_', '.']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case(Self::Es.code()) {
            Self::Es
        } else {
            Self::En
        }
    }

    pub fn count(self, step: usize, total: usize) -> String {
        match self {
            Self::En => format!("Step {step} of {total}"),
            Self::Es => format!("Paso {step} de {total}"),
        }
    }

    pub fn jump(self, step: usize, title: &str) -> String {
        match self {
            Self::En => format!("Step {step}: {title}"),
            Self::Es => format!("Paso {step}: {title}"),
        }
    }

    pub fn hidden(self, count: usize) -> String {
        let view = self.key_view();
        let show = self.show_all();
        match (self, count) {
            (Self::En, 1) => format!("{count} item hidden by {view} · {show}"),
            (Self::En, _) => format!("{count} items hidden by {view} · {show}"),
            (Self::Es, 1) => format!("{count} elemento oculto por {view} · {show}"),
            (Self::Es, _) => format!("{count} elementos ocultos por {view} · {show}"),
        }
    }

    pub fn hidden_all(self) -> String {
        let view = self.key_view();
        match self {
            Self::En => format!("Everything here is hidden by {view}"),
            Self::Es => format!("{view} oculta todos los elementos de esta página"),
        }
    }

    pub fn view_button(self, name: &str) -> String {
        let view = self.key_view();
        format!("{view}: {name}")
    }

    pub fn view_count(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} chosen"),
            Self::Es => format!("{count} en la vista"),
        }
    }

    pub fn view_keys(self, add: &str) -> String {
        match self {
            Self::En => format!("Use {add} to add or remove a name."),
            Self::Es => format!("Usa {add} para añadir o quitar un nombre."),
        }
    }

    pub fn tabs_note_5(self) -> String {
        let save = self.key_save();
        let all = self.key_save_all();
        let publish = crate::tr_remote!(publish);
        match self {
            Self::En => format!(
                "Use {save} for the open file, {all} for all edits and {publish} for remote files."
            ),
            Self::Es => format!(
                "Usa {save} para el archivo abierto, {all} para todos los cambios y {publish} para archivos remotos."
            ),
        }
    }

    pub fn workspace_note_3(self) -> String {
        let sources = crate::tr_studio!(sources_page);
        let compile = self.key_compile();
        let menu = crate::tr_delivery!(more_actions);
        match self {
            Self::En => format!(
                "Choose the output target in {sources}, then choose {compile} under {menu}."
            ),
            Self::Es => {
                format!("Elige el destino de salida en {sources} y luego {compile} en {menu}.")
            }
        }
    }

    pub fn patches_note_4(self) -> String {
        let import = self.key_import();
        let menu = crate::tr_delivery!(more_actions);
        match self {
            Self::En => format!("To add a skill, open {menu} and choose {import}."),
            Self::Es => format!("Para añadir una habilidad, abre {menu} y elige {import}."),
        }
    }

    pub fn view_title(self) -> String {
        let view = self.key_view();
        match self {
            Self::En => format!("Filter with {view}"),
            Self::Es => format!("Filtrar con {view}"),
        }
    }

    pub fn view_what(self) -> String {
        let view = self.key_view();
        match self {
            Self::En => format!(
                "Use {view} to hide unrelated work. Filter the window by project, adviser, profile, harness or loadout."
            ),
            Self::Es => format!(
                "Con {view}, oculta lo que no necesitas. Filtra la ventana por proyecto, asesor, perfil, entorno o conjunto."
            ),
        }
    }

    pub fn view_click(self) -> String {
        let view = self.key_view();
        match self {
            Self::En => format!("Click {view} in the title bar, then choose a name from the list."),
            Self::Es => {
                format!("Haz clic en {view} en la barra de título y elige un nombre de la lista.")
            }
        }
    }

    pub fn view_try(self) -> String {
        let view = self.key_view();
        match self {
            Self::En => format!("Choose a different name in {view}."),
            Self::Es => format!("Elige otro nombre en {view}."),
        }
    }
}
