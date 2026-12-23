# Thèmes

```bash
fw new ma-boutique --interface serveur --theme galet
fw theme registre
fw theme
```

La première commande choisit le thème à la création. La deuxième le change dans un projet existant. La troisième montre les thèmes et celui du projet.

| Thème | Apparence |
|---|---|
| `neutre` | Gris et formes simples, à personnaliser |
| `registre` | Grands textes, angles discrets et bandeau foncé, pour un service ou une administration |
| `galet` | Pilules, coins très arrondis et page blanche, pour un service grand public |
| `bootstrap` | Bootstrap 5, pour une équipe qui le connaît déjà |

Un thème vaut pour les pages du serveur et pour le [client séparé](clients.md). Le changer ne modifie aucun écran.

## Bootstrap

Le projet contient les vrais styles de Bootstrap, reliés à `tokens.css`. Toutes ses classes sont utilisables dans les écrans. Son JavaScript n'est pas fourni : les menus et les fenêtres qui en dépendent ne s'ouvrent pas.

Un écran qui emploie directement une classe de Bootstrap reste lié à ce thème. Les composants fournis, comme `Bouton` ou `Champ`, s'adaptent seuls.

## Personnaliser

Les couleurs, les textes, les espaces et les formes se règlent dans `interface/styles/tokens.css`. Un test refuse une couleur illisible, en clair ou en sombre.

Les classes des composants se règlent dans `interface/templates/composants.html` pour les pages du serveur, et dans `client/src/ui/classes.ts` pour le client.

`fw theme` ne remplace jamais un fichier personnalisé : il s'arrête, nomme ces fichiers et ne change rien.
