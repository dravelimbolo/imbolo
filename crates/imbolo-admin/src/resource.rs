//! Description d'une ressource, écrite par `fw generate wiring` d'après son code.

use imbolo_runtime::access::Access;

/// Ressource du projet, avec ce qu'il faut pour la présenter.
#[derive(Debug, Clone, Copy)]
pub struct Resource {
    /// Nom employé dans les réglages, comme `catalogue.produits`.
    pub name: &'static str,
    /// Titre du module, qui réunit ses ressources dans le menu.
    pub group: &'static str,
    /// Titre de la liste.
    pub title: &'static str,
    /// Adresse de la liste dans l'administration.
    pub page: &'static str,
    /// Adresse de l'API, sans sa version.
    pub api: &'static str,
    /// Règles de l'API. Elles servent à montrer ou non une action : l'API les applique.
    pub access: Rules,
    /// Champs, dans l'ordre du code.
    pub fields: &'static [Field],
    /// Colonnes que l'API sait trier.
    pub sorts: &'static [&'static str],
    /// Paramètres qui réduisent la liste, `search` compris.
    pub criteria: &'static [&'static str],
}

/// Règle de chaque action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Lire.
    pub read: Access,
    /// Ajouter.
    pub create: Access,
    /// Modifier.
    pub update: Access,
    /// Supprimer.
    pub delete: Access,
}

/// Champ d'une ressource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// Nom dans la demande envoyée à l'API.
    pub name: &'static str,
    /// Libellé.
    pub label: &'static str,
    /// Aide choisie, vide sinon.
    pub hint: &'static str,
    /// Valeur proposée à l'ajout, vide sinon.
    pub initial: &'static str,
    /// Nature de la valeur.
    pub kind: Kind,
    /// Vrai si la valeur ne peut pas manquer.
    pub is_required: bool,
    /// Plus petite valeur.
    pub minimum: Option<i64>,
    /// Plus grande valeur, ou plus grande longueur d'un texte.
    pub maximum: Option<i64>,
}

/// Nature d'un champ. Elle décide de la saisie et de l'affichage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Texte court.
    Text,
    /// Texte de plusieurs lignes.
    LongText,
    /// Adresse électronique.
    Email,
    /// Adresse d'un site.
    Url,
    /// Numéro de téléphone.
    Phone,
    /// Couleur, comme `#0f5c4a`.
    Color,
    /// Partie d'une adresse, comme `lampe-de-bureau`.
    Slug,
    /// Une valeur parmi celles-ci.
    Choice(&'static [&'static str]),
    /// Nombre entier.
    Integer,
    /// Nombre exact, avec ce nombre de chiffres après la virgule.
    Decimal(u32),
    /// Oui ou non.
    Boolean,
    /// Jour.
    Date,
    /// Heure d'une journée.
    Time,
    /// Moment précis.
    Instant,
    /// Élément d'une autre ressource. Son nom est dans le champ indiqué de la réponse.
    Link(&'static str),
    /// Éléments d'une autre ressource. Leurs noms sont dans le champ indiqué de la réponse.
    Links(&'static str),
    /// Fichier joint, envoyé à part.
    File,
    /// Type écrit à la main, que l'administration ne sait pas remplir.
    Unknown,
}

impl Resource {
    pub(crate) fn field(&self, name: &str) -> Option<&'static Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// Champs du formulaire. Un fichier s'envoie à part.
    pub(crate) fn inputs(&self) -> impl Iterator<Item = &'static Field> {
        self.fields.iter().filter(|field| field.kind != Kind::File)
    }

    pub(crate) fn input(&self, name: &str) -> Option<&'static Field> {
        self.inputs().find(|field| field.name == name)
    }

    pub(crate) fn files(&self) -> impl Iterator<Item = &'static Field> {
        self.fields.iter().filter(|field| field.kind == Kind::File)
    }

    /// Une modification remplace tout l'élément : un champ inconnu perdrait sa valeur.
    pub(crate) fn unknown(&self) -> Option<&'static Field> {
        self.fields.iter().find(|field| field.kind == Kind::Unknown)
    }

    /// Champs qui réduisent la liste. Un paramètre écrit à la main se remplit comme un texte.
    pub(crate) fn filters(&self) -> impl Iterator<Item = &'static Field> {
        let names = self.criteria.iter().filter(|name| **name != SEARCH);
        names.filter_map(|name| self.field(name))
    }

    pub(crate) fn has_search(&self) -> bool {
        self.criteria.contains(&SEARCH)
    }
}

pub(crate) const SEARCH: &str = "search";

impl Field {
    /// Un long texte se lit dans la fiche, et une couleur ne dit rien dans une liste.
    pub(crate) const fn is_listed(&self) -> bool {
        !matches!(
            self.kind,
            Kind::LongText | Kind::Color | Kind::File | Kind::Unknown
        )
    }

    /// Dessin placé devant une valeur qui se reconnaît à sa forme, vide pour les autres.
    pub(crate) const fn icon(&self) -> &'static str {
        match self.kind {
            Kind::Email => "mail",
            Kind::Url => "globe",
            Kind::Phone => "phone",
            Kind::Date | Kind::Instant => "calendar",
            Kind::Time => "clock",
            _ => "",
        }
    }

    /// Un nombre se compare plus facilement aligné à droite.
    pub(crate) const fn is_number(&self) -> bool {
        matches!(self.kind, Kind::Integer | Kind::Decimal(_))
    }

    /// Vrai pour un texte qui peut nommer l'élément.
    pub(crate) const fn is_name(&self) -> bool {
        self.is_required
            && matches!(
                self.kind,
                Kind::Text | Kind::Email | Kind::Slug | Kind::Phone | Kind::Url
            )
    }
}
