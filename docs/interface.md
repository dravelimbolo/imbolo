# Interface

```bash
fw new ma-boutique --interface serveur
```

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
| `styles/icone.svg` | Icône de l'onglet, à remplacer par la vôtre. Un client Angular en a une copie, `client/src/icone.svg` |
| `templates/composants.html` | Composants |
| `templates/gabarits/page.html` | Cadre de toutes les pages |
| `templates/accueil.html`, `templates/erreur.html` | Accueil et erreurs |
| `templates/generated` | Menu tenu à jour par `fw`, à ne pas modifier |
| `tests/contrastes.rs` | Refuse une couleur illisible, en clair ou en sombre |

Le mode sombre suit le réglage du système.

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
| `champ`, `case`, `oui_non` | Saisie avec libellé, aide et erreur |
| `identifiant` | Adresse du compte, cachée, pour les gestionnaires de mots de passe |
| `fichier`, `apercu` | Choix d'un fichier, et image déjà envoyée |
| `carte` | Groupe d'informations |
| `tableau` | Liste, qui défile dans son cadre sur un petit écran |
| `alerte` | Confirmation ou problème |
| `etat_vide` | Liste sans élément, avec l'action qui la remplit |

Une page a un seul bouton principal. Le genre `danger` est réservé à ce qui détruit.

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
