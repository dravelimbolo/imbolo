//! Écriture d'un même élément de page dans chaque client.

use super::super::Field;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Syntax {
    React,
    Vue,
    Angular,
}

impl Syntax {
    pub(super) const fn class(self) -> &'static str {
        match self {
            Self::React => "className",
            Self::Vue | Self::Angular => "class",
        }
    }

    pub(super) fn value(self, expression: &str) -> String {
        match self {
            Self::React => format!("{{{expression}}}"),
            Self::Vue | Self::Angular => format!("{{{{ {expression} }}}}"),
        }
    }

    pub(super) fn label(self, label: &str) -> String {
        self.value(&format!("t(\"{label}\")"))
    }

    /// Titre de la colonne, montré sur un téléphone.
    pub(super) fn column(self, label: &str) -> String {
        match self {
            Self::React => format!(" data-libelle={{t(\"{label}\")}}"),
            Self::Vue => format!(" :data-libelle=\"t('{label}')\""),
            Self::Angular => format!(" [attr.data-libelle]=\"t('{label}')\""),
        }
    }

    pub(super) fn icon(self, name: &str) -> String {
        match self {
            Self::React | Self::Vue => format!("<Icone nom=\"{name}\" />"),
            Self::Angular => format!("<svg appIcone nom=\"{name}\"></svg>"),
        }
    }

    /// Dessin de la ressource, donné par sa route.
    pub(super) const fn resource_icon(self) -> &'static str {
        match self {
            Self::React => "<Icone nom={screen.icon} />",
            Self::Vue => "<Icone :nom=\"screen.icon\" />",
            Self::Angular => "<svg appIcone [nom]=\"icon\"></svg>",
        }
    }

    /// Lien vers une page de l'élément.
    pub(super) fn link(self, page: &str, content: &str) -> String {
        match self {
            Self::React => format!(
                "<Link to={{`/{{{{module}}}}/{{{{plural}}}}/${{item.id}}/{page}`}}>{content}</Link>"
            ),
            Self::Vue => format!(
                "<RouterLink :to=\"`${{PATH}}/${{item.id}}/{page}`\">{content}</RouterLink>"
            ),
            Self::Angular => {
                format!("<a [routerLink]=\"[path, item.id, '{page}']\">{content}</a>")
            }
        }
    }

    /// Paragraphe montré seulement si la valeur existe.
    pub(super) fn story(self, field: &Field, shown: &str) -> String {
        let (name, value) = (&field.name, self.value(shown));
        match self {
            Self::React => {
                format!("{{item.{name} && <p className=\"fiche-recit\">{value}</p>}}")
            }
            Self::Vue => format!("<p v-if=\"item.{name}\" class=\"fiche-recit\">{value}</p>"),
            Self::Angular => {
                format!("@if (item.{name}) {{\n<p class=\"fiche-recit\">{value}</p>\n}}")
            }
        }
    }
}
