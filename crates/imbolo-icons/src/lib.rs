//! Dessins des pages, et choix d'un dessin d'après un nom.

/// Planche de dessins de Lucide. Chacun a son nom pour identifiant, comme `package`.
pub const ICONS: &str = include_str!("../dessins/icones.svg");

/// Licence de la planche, à garder avec elle.
pub const LICENCE: &str = include_str!("../dessins/LICENCE-LUCIDE.txt");

/// Dessin d'une ressource dont le nom ne dit rien.
pub const DEFAULT: &str = "layers";

/// Mots sans accent, au singulier, et leur dessin. Une expression passe avant ses mots.
pub const KNOWN: &[(&str, &[&str])] = &[
    (
        "hand",
        &[
            "fait main",
            "faite main",
            "handmade",
            "artisanal",
            "artisanat",
        ],
    ),
    (
        "gem",
        &[
            "limitee", "limite", "limited", "rare", "bijou", "bijoux", "jewel", "luxe",
        ],
    ),
    (
        "sparkles",
        &["nouveau", "nouvelle", "nouveaute", "new", "neuf"],
    ),
    (
        "percent",
        &[
            "promotion",
            "promo",
            "solde",
            "reduction",
            "remise",
            "sale",
            "discount",
            "tarif",
        ],
    ),
    (
        "package",
        &["produit", "product", "article", "colis", "stock", "piece"],
    ),
    (
        "shapes",
        &["categorie", "category", "type", "genre", "rayon", "famille"],
    ),
    ("tag", &["etiquette", "tag", "label", "marque", "brand"]),
    (
        "users",
        &[
            "client",
            "customer",
            "utilisateur",
            "user",
            "membre",
            "member",
            "personne",
            "people",
            "adherent",
            "abonne",
        ],
    ),
    ("users-round", &["groupe", "group", "equipe", "team"]),
    (
        "user-round",
        &["compte", "account", "contact", "profil", "profile"],
    ),
    (
        "shield-check",
        &[
            "admin",
            "administrateur",
            "administrator",
            "securite",
            "security",
            "role",
            "droit",
        ],
    ),
    (
        "shopping-bag",
        &["commande", "order", "achat", "purchase", "vente"],
    ),
    ("shopping-cart", &["panier", "cart"]),
    ("receipt", &["facture", "invoice", "devis", "quote", "recu"]),
    (
        "credit-card",
        &["paiement", "payment", "abonnement", "subscription"],
    ),
    (
        "calculator",
        &[
            "comptabilite",
            "comptable",
            "accounting",
            "finance",
            "budget",
        ],
    ),
    (
        "truck",
        &[
            "livraison",
            "livreur",
            "delivery",
            "expedition",
            "shipment",
            "fournisseur",
            "supplier",
            "transport",
        ],
    ),
    (
        "store",
        &["magasin", "store", "boutique", "shop", "vendeur", "seller"],
    ),
    (
        "building-2",
        &[
            "entreprise",
            "company",
            "societe",
            "agence",
            "bureau",
            "office",
            "service",
        ],
    ),
    (
        "briefcase",
        &[
            "employe", "employee", "emploi", "job", "offre", "metier", "contrat",
        ],
    ),
    (
        "house",
        &["maison", "house", "logement", "appartement", "bien"],
    ),
    (
        "map-pin",
        &[
            "ville", "city", "adresse", "address", "lieu", "place", "region",
        ],
    ),
    ("globe", &["pays", "country", "langue", "language", "site"]),
    (
        "book-open",
        &[
            "livre",
            "book",
            "roman",
            "bibliotheque",
            "library",
            "editeur",
            "publisher",
        ],
    ),
    (
        "pencil",
        &["auteur", "author", "redacteur", "editor", "redaction"],
    ),
    (
        "newspaper",
        &[
            "actualite",
            "news",
            "journal",
            "blog",
            "post",
            "publication",
        ],
    ),
    (
        "file-text",
        &[
            "document", "fichier", "file", "dossier", "rapport", "report", "guide", "page",
        ],
    ),
    ("folder", &["projet", "project", "collection", "archive"]),
    ("list-checks", &["tache", "task", "todo", "etape", "step"]),
    (
        "calendar",
        &[
            "evenement",
            "event",
            "reservation",
            "booking",
            "emprunt",
            "loan",
            "rendez",
            "seance",
            "conge",
        ],
    ),
    (
        "message-square",
        &[
            "message",
            "commentaire",
            "comment",
            "avis",
            "review",
            "question",
        ],
    ),
    ("headset", &["support", "assistance", "demande", "request"]),
    ("ticket", &["ticket", "billet", "incident"]),
    ("image", &["photo", "image", "galerie", "gallery"]),
    (
        "music",
        &["musique", "music", "album", "chanson", "song", "concert"],
    ),
    (
        "graduation-cap",
        &[
            "cours",
            "course",
            "formation",
            "eleve",
            "student",
            "etudiant",
            "classe",
            "ecole",
            "school",
        ],
    ),
    (
        "lamp",
        &["luminaire", "lampe", "lamp", "eclairage", "lighting"],
    ),
    (
        "armchair",
        &[
            "mobilier",
            "meuble",
            "furniture",
            "chaise",
            "chair",
            "fauteuil",
            "canape",
            "salon",
        ],
    ),
    (
        "flower-2",
        &["decoration", "decor", "fleur", "flower", "vase"],
    ),
    (
        "sprout",
        &["jardin", "garden", "plante", "plant", "potager"],
    ),
    (
        "trees",
        &["bois", "wood", "arbre", "tree", "foret", "forest", "nature"],
    ),
    (
        "leaf",
        &[
            "bio",
            "organic",
            "ecologique",
            "recycle",
            "naturel",
            "vegetal",
        ],
    ),
    (
        "shirt",
        &[
            "textile", "vetement", "clothing", "clothes", "mode", "fashion", "tissu", "linge",
        ],
    ),
    (
        "utensils",
        &[
            "table",
            "cuisine",
            "kitchen",
            "recette",
            "recipe",
            "restaurant",
            "plat",
            "repas",
            "vaisselle",
        ],
    ),
    ("coffee", &["cafe", "coffee", "boisson", "drink"]),
    ("gift", &["cadeau", "gift"]),
    ("puzzle", &["jouet", "toy", "jeu", "game", "loisir"]),
    ("trophy", &["sport", "competition", "tournoi", "match"]),
    ("baby", &["enfant", "bebe", "child", "children", "kid"]),
    ("paw-print", &["animal", "animaux", "pet", "chien", "chat"]),
    (
        "heart-pulse",
        &["sante", "health", "medecin", "doctor", "patient"],
    ),
    (
        "laptop",
        &[
            "informatique",
            "ordinateur",
            "computer",
            "logiciel",
            "software",
        ],
    ),
    ("smartphone", &["telephone", "phone", "mobile"]),
    (
        "wrench",
        &[
            "outil",
            "tool",
            "bricolage",
            "reparation",
            "maintenance",
            "technique",
        ],
    ),
    ("car", &["voiture", "car", "vehicule", "vehicle", "garage"]),
    ("plane", &["voyage", "travel", "trip", "vol", "flight"]),
    ("star", &["favori", "favorite", "note", "rating"]),
];

/// Dessin qui convient à un nom, en français ou en anglais. `None` si aucun mot n'est connu.
///
/// ```
/// use imbolo_icons::icon;
///
/// assert_eq!(icon("Catégories"), Some("shapes"));
/// assert_eq!(icon("Fait main"), Some("hand"));
/// assert_eq!(icon("Awa Diallo"), None);
/// ```
#[must_use]
pub fn icon(name: &str) -> Option<&'static str> {
    let words = words(name);
    let phrase = words.join(" ");
    let is_named = |known: &str| known == phrase || (known.contains(' ') && phrase.contains(known));
    find(is_named).or_else(|| words.iter().find_map(|word| find(|known| known == word)))
}

/// Dessin qui convient à un nom, sinon [`DEFAULT`].
#[must_use]
pub fn icon_or_default(name: &str) -> &'static str {
    icon(name).unwrap_or(DEFAULT)
}

fn find(is_wanted: impl Fn(&str) -> bool) -> Option<&'static str> {
    let mut known = KNOWN.iter();
    let found = known.find(|(_, names)| names.iter().any(|name| is_wanted(name)));
    found.map(|(icon, _)| *icon)
}

/// Mots en minuscules, sans accent ni marque du pluriel.
fn words(name: &str) -> Vec<String> {
    let plain: String = name.to_lowercase().chars().map(plain).collect();
    let words = plain.split(|letter: char| !letter.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(singular).collect()
}

/// `cours` et `avis` s'écrivent déjà ainsi au singulier.
fn singular(word: &str) -> String {
    if find(|known| known == word).is_some() {
        return word.to_owned();
    }
    if let Some(start) = word.strip_suffix("ies") {
        let english = format!("{start}y");
        if find(|known| known == english).is_some() {
            return english;
        }
    }
    word.strip_suffix(['s', 'x']).unwrap_or(word).to_owned()
}

const fn plain(letter: char) -> char {
    match letter {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_dessin_existe_et_chaque_nom_n_en_a_qu_un() {
        let mut seen = std::collections::HashSet::new();
        for (icon, names) in KNOWN {
            assert!(ICONS.contains(&format!("id=\"{icon}\"")), "{icon}");
            for name in *names {
                assert!(seen.insert(name), "{name} est écrit deux fois");
                assert_eq!(
                    words(name).join(" "),
                    *name,
                    "{name} n'est pas au singulier"
                );
            }
        }
        assert!(ICONS.contains(&format!("id=\"{DEFAULT}\"")));
    }

    #[test]
    fn choisit_un_dessin_d_apres_le_nom() {
        for (name, expected) in [
            ("Étiquettes", Some("tag")),
            ("categories", Some("shapes")),
            ("Categories", Some("shapes")),
            ("Art de la table", Some("utensils")),
            ("Édition limitée", Some("gem")),
            ("Cours", Some("graduation-cap")),
            ("ligne_commandes", Some("shopping-bag")),
            // Un mot plus long ne contient pas un mot connu par hasard.
            ("Cartes", None),
            ("Main", None),
            ("", None),
        ] {
            assert_eq!(icon(name), expected, "{name}");
        }
    }
}
