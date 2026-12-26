# Interface

```bash
fw new ma-boutique --interface serveur
```

`serveur` est la valeur sans réponse : ces pages accompagnent les comptes et l'[administration](administration.md).

| Interface | Convient à |
|---|---|
| `serveur` | Gestion, formulaires, équipe Rust sans client séparé |
| `react`, `vue`, `angular` | Équipe qui connaît déjà ce framework, écrans riches, voir [Client séparé](clients.md) |
| `aucun` | Application mobile, client existant, services |

`fw explain serveur` détaille les avantages et les contraintes. Voir la [décision](adr/012-interface.md).

## Fichiers

| Fichier de `interface` | Rôle |
|---|---|
| `styles/tokens.css` | Couleurs, espaces, textes et formes : le seul fichier à changer pour une autre apparence |
| `styles/theme.css` | Styles de la bibliothèque du [thème](themes.md), vide si le thème n'en a pas |
| `styles/base.css`, `styles/composants.css` | Mise en page et composants |
| `styles/icone.svg`, `styles/icone-nuit.svg` | Icônes des onglets clairs et sombres, à remplacer par les vôtres. Firefox affiche toujours la première. Un client Angular en a une copie dans `client/src` |
| `styles/bienvenue`, `scripts/copier.js`, `src/bienvenue.rs` | Page de bienvenue, à retirer avec elle |
| `src/project.rs` | Choix du projet, tenus à jour par `fw`, à ne pas modifier |
| `templates/composants.html` | Composants |
| `templates/gabarits/page.html` | Cadre de toutes les pages |
| `templates/accueil.html`, `templates/erreur.html` | Accueil et erreurs |
| `templates/generated` | Menu tenu à jour par `fw`, à ne pas modifier |
| `tests/contrastes.rs` | Refuse une couleur illisible, en clair ou en sombre |

Le mode sombre suit le réglage du système.

## Page de bienvenue

Un projet neuf s'ouvre sur une page qui montre ses choix et les prochaines commandes. Les choix sont relus dans `fw.toml` à chaque `fw generate wiring` : ils restent justes après une évolution.

La barre du haut n'apparaît que si elle a un lien à montrer, par exemple après `fw add auth`. Le script de la page sert seulement aux boutons « Copier ». Sans JavaScript, un clic sur une commande la sélectionne.

Pour la remplacer dans les pages du serveur :

1. Écrire la vôtre dans `templates/accueil.html`, ou `templates/accueil.vue.html`. Cela suffit : les deux étapes suivantes retirent seulement les fichiers inutilisés.
2. Retirer `mod bienvenue;` et la ligne `bienvenue::attach` de `src/lib.rs`, puis la ligne `/bienvenue/` de `templates/gabarits/page.html`.
3. Supprimer `src/bienvenue.rs`, `scripts/copier.js` et `styles/bienvenue`.

Dans un client, remplacer la page `Accueil`, supprimer `Copie`, `steps.ts` et `accueil.test.ts` à côté d'elle, puis `ui/clipboard.ts` et la ligne `bienvenue.css` de `ui/styles.css`.

Les icônes viennent de Lucide. Leur licence est dans `styles/bienvenue/LICENCE-LUCIDE.txt`.

## Écrire une page

```html
{% extends "gabarits/page.html" %}
{% import "composants.html" as ui %}

{% block titre %}Nouveau produit{% endblock %}

{% block contenu %}
<h1>Nouveau produit</h1>
<form class="formulaire" method="post">
  {% call ui::champ(form, "nom", "Nom") %}{% endcall %}
  {% call ui::bouton("Créer le produit") %}{% endcall %}
</form>
{% endblock %}
```

| Composant | Usage |
|---|---|
| `bouton`, `lien_bouton` | Action ou page à ouvrir : `principal`, `secondaire`, `danger`, `discret` |
| `champ`, `zone`, `case`, `oui_non` | Saisie avec libellé, aide et erreur |
| `choix`, `liste_deroulante` | Un élément lié, ou une valeur parmi des valeurs fixes |
| `cases` | Plusieurs éléments liés, à cocher |
| `identifiant` | Adresse du compte, cachée, pour les gestionnaires de mots de passe |
| `fichier`, `apercu` | Choix d'un fichier, et image déjà envoyée |
| `carte` | Groupe d'informations |
| `tableau` | Liste en colonnes. Sur un téléphone, chaque ligne devient un bloc |
| `alerte` | Confirmation ou problème |
| `etat_vide` | Liste sans élément, avec l'action qui la remplit |
| `pagination` | Nombre d'éléments, numéros de page, page précédente et suivante |
| `image` | Image d'un élément, ou un dessin si elle manque |
| `icone` | Dessin à côté d'un texte, comme `plus`, `pencil` ou `calendar` |

Un champ de type `password` a un bouton pour afficher le mot de passe. Un champ rempli par `one-time-code` montre six cases, et un lien passe au code de secours si une aide est donnée. Le script `interface/scripts/saisie.js` s'en charge : sans JavaScript, les deux restent des champs ordinaires.

Une page a un seul bouton principal. Le genre `danger` est réservé à ce qui détruit.

Les dessins viennent de Lucide. La planche `/icones.svg` est fournie par `imbolo_runtime::page::ICONS`, qui vient de la crate `imbolo-icons`, et chaque dessin y garde son nom d'origine.

Le menu montre cinq rubriques, chacune avec son dessin. Les suivantes passent sous « Plus ». L'administration, le compte et la déconnexion sont à droite, en icônes nommées pour les lecteurs d'écran.

Ces composants s'écrivent aussi [à la syntaxe de Vue](gabarits-vue.md), avec les noms du client Vue.

Le code qui affiche la page est décrit dans [Pages et formulaires](pages.md).

## Tableau de bord

```bash
fw add dashboard
```

La page `/tableau-de-bord` montre une carte par ressource, avec son nombre d'éléments. Une ressource créée plus tard s'y ajoute seule.

| Situation | Affichage |
|---|---|
| Ressource que la personne ne peut pas lire | Absente, titre compris |
| Service arrêté, en panne ou sans réponse après 2 secondes | « Indisponible pour le moment », les autres cartes restent |
| Liste écrite à la main sans `x-total-count` | Lien, sans nombre |

Les nombres viennent des listes de l'API, avec la session de la personne : les droits ne sont écrits qu'une fois.

Le module `auth` vérifie les sessions. S'il est lui-même un service arrêté, personne n'est reconnu et seules les ressources publiques s'affichent.

La page se modifie dans `interface/templates/tableau_de_bord.html`.

## Limite

`fw add react`, `fw add vue` ou `fw add angular` ajoute un client à un projet existant. Ajouter les pages du serveur à un projet créé sans elles n'est pas encore automatique.
