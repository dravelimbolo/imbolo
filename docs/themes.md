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

Un thème vaut pour les pages du serveur et pour le [client séparé](clients.md). Le changer ne modifie aucun écran.

## Personnaliser

Les couleurs, les textes, les espaces et les formes se règlent dans `interface/styles/tokens.css`. Un test refuse une couleur illisible, en clair ou en sombre.

`fw theme` ne remplace jamais un fichier personnalisé : il s'arrête, nomme ces fichiers et ne change rien.
