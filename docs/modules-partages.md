# Partager un module

Une équipe peut reprendre un module écrit dans un autre projet `fw`. Il n'y a aucun format à apprendre : le module se développe et se teste dans son projet, avec les commandes habituelles.

```bash
fw add module https://exemple.test/equipe/catalogue.git --version v1.2.0
fw add module ../autre-projet --module catalogue
```

| Option | Rôle |
|---|---|
| `--module <nom>` | Module à prendre, si le projet en contient plusieurs |
| `--version <version>` | Tag, branche ou commit du dépôt Git |
| `--yes` | Installe sans poser de question |

## Déroulement

```mermaid
flowchart TD
    A["Lire le module, sans exécuter de code"] --> B["Vérifier qu'il convient au projet"]
    B --> C["Montrer les fichiers, les crates, la base et le commit"]
    C --> D{"Accord ?"}
    D -- Non --> E["Rien ne change"]
    D -- Oui --> F["Copier, contrôler les règles, compiler"]
    F -- Échec ou Ctrl+C --> G["Projet remis dans son état initial"]
    F -- Réussite --> H["Module installé"]
```

Sans terminal et sans `--yes`, la commande montre le contenu et s'arrête. Elle indique le commit à demander ensuite, pour installer exactement ce qui a été lu.

Le code copié appartient ensuite au projet : il se modifie comme les autres modules.

## Ce qui est refusé

| Situation | Raison |
|---|---|
| Organisation du code différente | Un projet n'en suit qu'une |
| Module appelé ou écouté absent | L'installer d'abord |
| Pages, dans un projet sans pages serveur | Elles emploient les composants du serveur |
| Contrat gardé dans un module de monolithe, pour un projet qui les sépare | Faire d'abord évoluer le projet d'origine |
| Nom de ressource qui n'est pas un simple nom | Il sert à construire des chemins |
| Lien ou fichier binaire | Son contenu ne peut pas être montré |
| Crate prise dans un dossier ou un dépôt Git | L'audit ne contrôle que le registre de Cargo |
| Table inconnue dans le `Cargo.toml` du module | Elle pourrait apporter une crate sans la montrer |

## Sécurité

Avant l'accord, `fw` signale les fichiers qui ouvrent des adresses à tous, sans compte.

Compiler un module exécute du code : ses macros, ses crates et son éventuel `build.rs`. La compilation ne commence donc qu'après l'accord. `fw` ne juge pas ce code : installer seulement un module de confiance, puis lancer `fw check`, qui contrôle aussi les vulnérabilités connues.

## Limites

1. Une version de crate déjà choisie par le projet est gardée. Si elle ne convient pas au module, la compilation échoue et rien n'est installé.
2. Un module installé ne se met pas à jour seul.
3. Les tests placés dans `app/tests` du projet d'origine ne sont pas copiés, ni les écrans personnalisés de son client. Les écrans des ressources sont créés de nouveau.
4. Une nouvelle architecture ne s'ajoute pas de cette façon.
