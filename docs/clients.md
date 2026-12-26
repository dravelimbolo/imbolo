# Client séparé

```bash
fw new ma-boutique --interface react
fw add react
```

| Client | Outils |
|---|---|
| `react` | React, React Router, TanStack Query |
| `vue` | Vue, Vue Router, TanStack Query pour Vue |
| `angular` | Angular avec ses signaux, son routeur et son outil `ng`, TanStack Query pour Angular |

Les écrans, les noms des composants et les tests sont les mêmes. Chaque client s'écrit avec les conventions de son framework.

La première commande crée un projet avec un client. La seconde l'ajoute à un projet existant, avec les écrans des comptes et des ressources déjà présents. Les pages du serveur ne changent pas.

Node 22.23, 24.15, 26 ou plus récent est nécessaire. `fw doctor` le vérifie.

## Développer

```bash
npm ci --prefix client
fw generate client
fw serve
npm run dev --prefix client
```

Le client s'ouvre sur `http://localhost:5173/app/`. Une modification s'affiche sans recharger la page.

## Rester d'accord avec l'API

```mermaid
flowchart LR
    R["Routes Rust"] -- "fw generate client" --> O["client/openapi.json"]
    O -- "npm run api" --> T["Types et fonctions TypeScript"]
    T --> E["Écrans"]
```

Après une modification de l'API, lancer `fw generate client`. TypeScript signale alors chaque écran à corriger. `fw check` échoue si `openapi.json` n'est plus à jour.

## Fichiers

| Fichier de `client` | Rôle | Écrit par |
|---|---|---|
| `openapi.json` | Description de l'API, à enregistrer dans Git | `fw` |
| `src/api/generated` | Types et fonctions, absents de Git | `npm run api` |
| `src/generated` | Menu, navigation et choix des dessins | `fw` |
| `src/api` | Erreurs, session et lecture des formulaires | Le développeur |
| `src/app` | Cadre, menu et droits | Le développeur |
| `src/pages` | Écrans | Le développeur |
| `src/ui` | Composants | Le développeur |

Les couleurs et les formes restent dans `interface/styles`, comme pour les pages du serveur. Voir [Interface](interface.md).

## Composants

| Composant | Usage |
|---|---|
| `Bouton`, `LienBouton` | Action ou page à ouvrir : `principal`, `secondaire`, `danger`, `discret` |
| `Champ`, `Zone`, `Case`, `Choix`, `ListeDeroulante`, `OuiNon` | Saisie avec libellé, aide et erreur. Avec `filtre`, saisie d'une recherche, jamais obligatoire |
| `Cases` | Plusieurs éléments liés, à cocher |
| `Code` | Code à 6 chiffres dans six cases, ou code de secours |
| `Fichier`, `Apercu` | Choix d'un fichier, et image déjà envoyée |
| `Carte` | Groupe d'informations |
| `Tableau` | Liste en colonnes. Sur un téléphone, chaque ligne devient un bloc |
| `Recherche` | Champ de recherche avec sa loupe |
| `Pagination` | Nombre d'éléments, numéros de page, page précédente et suivante |
| `Vignette` | Image d'un élément, ou un dessin si elle manque |
| `Icone` | Dessin à côté d'un texte, comme `plus`, `pencil` ou `calendar` |
| `Alerte` | Confirmation ou problème |
| `EtatVide` | Liste sans élément, avec l'action qui la remplit |

En Angular, un composant est un élément comme `<app-champ>`, sauf les boutons, qui restent natifs : `<button appBouton>` et `<a appLienBouton routerLink="/">`.

Un `Champ` de type `password` a un bouton pour afficher le mot de passe, masqué de nouveau à l'envoi.

Les dessins sont les mêmes que dans les pages du serveur. La planche `icones.svg` et la licence de Lucide sont copiées dans `src/ui`. `src/api/icons.ts` choisit un dessin d'après un nom, avec la liste écrite par `fw` dans `src/generated/icons.ts`.

Les formulaires fournis lisent les saisies avec `FormData`. Un écran peut employer les formulaires de son framework : `data.ts` attend seulement un objet.

## Ajouter une ressource

`fw generate resource` crée les écrans dans `client/src/pages/<module>/<pluriel>`.

| Fichier | Rôle |
|---|---|
| `data.ts` | Appels à l'API et lecture du formulaire |
| `Champs` | Saisies, colonnes et détails, en React. En Vue et en Angular, ils sont dans chaque écran |
| `queries` | Cache des données |
| `Liste`, `Fiche`, `Formulaire`, `Suppression` | Écrans |
| `Elements` | Éléments de la liste : grille d'images, tuiles ou tableau, [selon les champs](ressources.md) |
| `Fichier`, `fichiers.ts` | Écran et appels des fichiers joints, si la ressource en a |
| `routes.ts` | Titre et dessin du menu, adresses |
| `ecrans.test` | Tests, sans serveur |

Un champ ajouté plus tard se reporte dans `data.ts` et dans les écrans, après `fw generate client`.

Pour ajouter un écran à la main, créer un dossier avec un fichier `routes.ts`, puis lancer `fw generate wiring`.

## Sécurité

L'application sert le client sous `/app/`. L'API et le client ont la même origine : la session reste dans un cookie que JavaScript ne peut pas lire, et aucun jeton n'est rangé dans le navigateur.

Masquer un bouton ne protège rien : l'API vérifie les droits à chaque requête.

## Production

L'image générée dans `deploiement` construit le client puis le copie, sans Node. Sans Docker, lancer `npm run build --prefix client` et donner le dossier `client/dist` dans `FW_CLIENT_DIR`.

## Limites

1. Un projet a un seul client séparé, en plus des pages du serveur.
2. Le client ne gère pas encore la double authentification, la connexion externe, les mots de passe à changer ni les notifications. Les URL existent, et le code de double authentification est demandé à la connexion.
3. Le tableau de bord existe seulement dans les pages du serveur.
4. Les écrans d'une ressource dont l'API a été réécrite à la main restent à créer.
5. `fw sbom` ne liste pas les paquets npm.
