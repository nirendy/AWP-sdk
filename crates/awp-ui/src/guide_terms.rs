use crate::Locale;
use awp_core::SymbolKind;

macro_rules! concepts {
    ($($name:ident $kind:expr, $en:literal, $definition:literal, $es:literal, $translation:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Concept { $($name),+ }

        impl Concept {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub fn kind(self) -> Option<SymbolKind> {
                match self { $(Self::$name => $kind),+ }
            }

            pub fn text(self, locale: Locale) -> (&'static str, &'static str) {
                match self {
                    $(Self::$name => match locale {
                        Locale::En => ($en, $definition),
                        Locale::Es => ($es, $translation),
                    }),+
                }
            }
        }
    };
}

concepts! {
    Workspace None, "Workspace", "The modules and other sources that Studio loads and checks together.", "Espacio de trabajo", "Los módulos y las demás fuentes que Studio carga y comprueba en conjunto.";
    Module Some(SymbolKind::Module), "Module", "A source unit whose name identifies the symbols it defines.", "Módulo", "Una unidad de código cuyo nombre identifica los símbolos que define.";
    Profile Some(SymbolKind::Profile), "Profile", "Selects which harnesses receive a set of loadouts and sets a budget for permanent instructions.", "Perfil", "Elige qué entornos reciben los conjuntos de instrucciones y fija el presupuesto de instrucciones permanentes.";
    Loadout Some(SymbolKind::Loadout), "Loadout", "A selection of skills and bundles that apply together.", "Conjunto", "Una selección de habilidades y paquetes que se aplican juntos.";
    Skill Some(SymbolKind::Skill), "Skill", "An instruction unit that compiles to a SKILL.md file.", "Habilidad", "Una unidad de instrucciones que se compila en un archivo SKILL.md.";
    Overlay Some(SymbolKind::Overlay), "Overlay", "Changes to an external skill that track the source version and intentional omissions.", "Adaptación", "Cambios de una habilidad externa que conservan la versión de origen y las omisiones deliberadas.";
    Guard Some(SymbolKind::Guard), "Guard", "An automatic check linked to the principles it enforces or conflicts with.", "Control", "Una comprobación automática que indica qué principios aplica o contradice.";
    Premise Some(SymbolKind::Premise), "Premise", "A claim that can be disproved. It explains why a principle applies.", "Premisa", "Una afirmación que se puede refutar. Explica por qué se aplica un principio.";
    Principle Some(SymbolKind::Principle), "Principle", "A rule for choosing between alternatives, based on one or more premises.", "Principio", "Una regla para elegir entre alternativas a partir de una o varias premisas.";
    Outcome Some(SymbolKind::Outcome), "Outcome", "An observable result that shows whether a skill or workflow succeeded.", "Resultado", "Un efecto observable que indica si una habilidad o un flujo de trabajo tuvo éxito.";
    Bundle Some(SymbolKind::Bundle), "Bundle", "A named set of principles and outcomes that skills and loadouts can share.", "Paquete", "Un grupo de principios y resultados que se puede reutilizar por nombre.";
}
