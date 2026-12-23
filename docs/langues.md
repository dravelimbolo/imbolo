# Proposer plusieurs langues

```toml
schema = 1
langues = ["fr", "en"]
```

Lancer ensuite `fw generate wiring`. La première langue est celle par défaut. Sans ce réglage, l'application garde les phrases écrites dans le code.

## Choix de la langue

```mermaid
flowchart LR
    C["Cookie langue"] -- absent --> N["Langue du navigateur"]
    N -- non déclarée --> P["Première langue du projet"]
```

Une langue que le projet ne déclare pas est ignorée.

## Traduire

La phrase française du code sert de clé. Les messages d'Imbolo sont déjà traduits en anglais. Les vôtres vont dans deux endroits, lus dans cet ordre :

| Fichier | Contenu |
|---|---|
| `traductions/en.toml` | Phrases communes au projet |
| `modules/catalogue/traductions/en.toml` | Phrases du module, qui le suivent dans un autre projet ou un service |

```toml
"ce produit n'est plus vendu" = "this product is no longer sold"
"il reste {nombre} places" = "{nombre} seats left"
```

Un nom entre accolades reprend une valeur du message. Dans le code, `format!("il reste {nombre} places")` suffit. La valeur reste du texte, même si elle contient des accolades.

Une phrase sans traduction s'affiche en français. Après l'ajout d'un fichier, relancer `fw generate wiring`.

## Limites

1. Seules les erreurs de l'API et leur message dans les pages sont traduits. Les autres textes des pages, les clients et les courriels restent en français.
2. Les noms de champs et les données ne sont pas traduits.
3. Une autre langue que l'anglais demande de traduire aussi les messages d'Imbolo, listés dans `crates/fw-runtime/traductions/en.toml`.

Voir la [décision](adr/021-langues.md).
