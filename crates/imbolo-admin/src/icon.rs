//! Icônes proposées aux ressources, dessinées par Lucide.

/// Icône du menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Icon {
    /// Choisie d'après le nom de la ressource.
    #[default]
    Auto,
    /// Liste.
    List,
    /// Colis ou produit.
    Package,
    /// Étiquettes ou catégories.
    Tags,
    /// Marque-page.
    Bookmark,
    /// Commande.
    ShoppingBag,
    /// Panier.
    ShoppingCart,
    /// Lignes.
    Rows,
    /// Livraison.
    Truck,
    /// Plusieurs personnes.
    Users,
    /// Une personne.
    User,
    /// Groupe.
    Group,
    /// Lieu.
    MapPin,
    /// Livre.
    Book,
    /// Date ou rendez-vous.
    Calendar,
    /// Horaire.
    Clock,
    /// Document.
    File,
    /// Dossier.
    Folder,
    /// Image.
    Image,
    /// Message envoyé.
    Mail,
    /// Conversation ou commentaire.
    Message,
    /// Téléphone.
    Phone,
    /// Paiement.
    CreditCard,
    /// Facture.
    Receipt,
    /// Compte ou budget.
    Wallet,
    /// Entreprise.
    Building,
    /// Métier ou dossier client.
    Briefcase,
    /// Magasin.
    Store,
    /// Logement.
    House,
    /// Note ou favori.
    Star,
    /// Préférence.
    Heart,
    /// Étape ou signalement.
    Flag,
    /// Billet ou demande.
    Ticket,
    /// Réparation.
    Wrench,
    /// Réglage.
    Settings,
    /// Formation.
    Graduation,
    /// Repas.
    Utensils,
    /// Véhicule.
    Car,
    /// Pays ou site.
    Globe,
    /// Musique.
    Music,
    /// Article.
    News,
    /// Accès.
    Lock,
    /// Historique.
    History,
}

impl Icon {
    /// Nom dans la planche du socle, vide pour un choix automatique.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Auto => "",
            Self::List => "list",
            Self::Package => "package",
            Self::Tags => "tags",
            Self::Bookmark => "bookmark",
            Self::ShoppingBag => "shopping-bag",
            Self::ShoppingCart => "shopping-cart",
            Self::Rows => "rows-3",
            Self::Truck => "truck",
            Self::Users => "users",
            Self::User => "user-round",
            Self::Group => "users-round",
            Self::MapPin => "map-pin",
            Self::Book => "book-open",
            Self::Calendar => "calendar",
            Self::Clock => "clock",
            Self::File => "file-text",
            Self::Folder => "folder",
            Self::Image => "image",
            Self::Mail => "mail",
            Self::Message => "message-square",
            Self::Phone => "phone",
            Self::CreditCard => "credit-card",
            Self::Receipt => "receipt",
            Self::Wallet => "wallet",
            Self::Building => "building-2",
            Self::Briefcase => "briefcase",
            Self::Store => "store",
            Self::House => "house",
            Self::Star => "star",
            Self::Heart => "heart",
            Self::Flag => "flag",
            Self::Ticket => "ticket",
            Self::Wrench => "wrench",
            Self::Settings => "settings",
            Self::Graduation => "graduation-cap",
            Self::Utensils => "utensils",
            Self::Car => "car",
            Self::Globe => "globe",
            Self::Music => "music",
            Self::News => "newspaper",
            Self::Lock => "lock-keyhole",
            Self::History => "history",
        }
    }
}
