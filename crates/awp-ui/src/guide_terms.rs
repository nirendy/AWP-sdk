use crate::{tr, tr_delivery, tr_tutorial};
use awp_core::SymbolKind;

macro_rules! concepts {
    ($($name:ident $kind:expr, $label:expr, $definition:ident;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Concept { $($name),+ }

        impl Concept {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub fn kind(self) -> Option<SymbolKind> {
                match self { $(Self::$name => $kind),+ }
            }

            pub fn text(self) -> (&'static str, &'static str) {
                match self { $(Self::$name => ($label, tr_tutorial!($definition))),+ }
            }
        }
    };
}

concepts! {
    Workspace None, tr_delivery!(workspace), define_workspace;
    Module Some(SymbolKind::Module), tr!(kind_module), define_module;
    Profile Some(SymbolKind::Profile), tr!(kind_profile), define_profile;
    Loadout Some(SymbolKind::Loadout), tr!(kind_loadout), define_loadout;
    Skill Some(SymbolKind::Skill), tr!(kind_skill), define_skill;
    Overlay Some(SymbolKind::Overlay), tr!(kind_overlay), define_overlay;
    Guard Some(SymbolKind::Guard), tr!(kind_guard), define_guard;
    Premise Some(SymbolKind::Premise), tr!(kind_premise), define_premise;
    Principle Some(SymbolKind::Principle), tr!(kind_principle), define_principle;
    Outcome Some(SymbolKind::Outcome), tr!(kind_outcome), define_outcome;
    Bundle Some(SymbolKind::Bundle), tr!(kind_bundle), define_bundle;
}
