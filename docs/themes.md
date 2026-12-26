# Thèmes

```bash
fw new ma-boutique --interface serveur --theme galet
fw theme registre
fw theme
```

La première commande choisit le thème à la création. La deuxième le change dans un projet existant. La troisième montre les thèmes et celui du projet.

| Thème | Apparence |
|---|---|
| `riviere` | Charte d'Imbolo, sombre pour tout le monde, appliquée si rien n'est choisi |
| `neutre` | Gris et formes simples, à personnaliser |
| `registre` | Grands textes, angles discrets et bandeau foncé, pour un service ou une administration |
| `galet` | Pilules, coins très arrondis et page blanche, pour un service grand public |
| `bootstrap` | Bootstrap 5, pour une équipe qui le connaît déjà |
| `material` | Material Design 3, avec la bibliothèque de chaque client |
| `tailwind` | Classes de Tailwind CSS dans un client |

Un thème vaut pour les pages du serveur et pour le [client séparé](clients.md). Le changer ne modifie aucun écran.

## Bootstrap

Le projet contient les vrais styles de Bootstrap, reliés à `tokens.css`. Toutes ses classes sont utilisables dans les écrans. Son JavaScript n'est pas fourni : les menus et les fenêtres qui en dépendent ne s'ouvrent pas.

Un écran qui emploie directement une classe de Bootstrap reste lié à ce thème. Les composants fournis, comme `Bouton` ou `Champ`, s'adaptent seuls.

## Material

| Interface | Ce qui est employé |
|---|---|
| React | MUI |
| Vue | Vuetify |
| Angular | Angular Material |
| Pages du serveur | Les couleurs et les formes de Material, dans `tokens.css`, sans bibliothèque ni animation |

Les composants fournis, comme `Bouton` ou `Champ`, emploient la bibliothèque. Les écrans peuvent aussi utiliser ses autres composants, mais restent alors liés à ce thème. Avec Angular, les boutons ont les couleurs, la forme et l'ondulation de Material, sans être ceux de la bibliothèque : elle ne permet pas de les ajouter à un bouton existant.

Ce thème change les paquets npm : `fw theme` indique la commande à lancer. Ceux que l'équipe a ajoutés restent en place.

Ces bibliothèques créent des styles pendant la visite. L'application les autorise avec une valeur à usage unique, différente à chaque chargement. Les styles et les scripts d'une autre origine restent bloqués.

## Tailwind

Dans un client, toutes les classes de Tailwind sont disponibles. Les couleurs de `tokens.css` y portent leur nom : `bg-action`, `text-discret`, `border-separateur`. Elles suivent `tokens.css`, donc aussi son mode sombre.

Les pages du serveur reprennent les couleurs et les formes, mais pas les classes : Tailwind a besoin de Node, que ces pages évitent.

Ce thème change aussi les paquets npm.

## Personnaliser

Les couleurs, les textes, les espaces et les formes se règlent dans `interface/styles/tokens.css`. Un test refuse une couleur illisible, dans chaque mode.

Les classes des composants se règlent dans `interface/templates/composants.html` pour les pages du serveur, et dans `client/src/ui/classes.ts` pour le client.

`fw theme` ne remplace jamais un fichier personnalisé : il s'arrête, nomme ces fichiers et ne change rien.
