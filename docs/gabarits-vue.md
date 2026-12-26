# Pages du serveur à la syntaxe de Vue

```bash
fw new ma-boutique --interface serveur --gabarits vue
```

L'accueil et les pages créées par `fw generate resource` s'écrivent alors avec les balises et les directives de Vue. `fw` les traduit pour Askama pendant la compilation.

**Ce n'est pas Vue.** La page est produite par le serveur, sans JavaScript : ni `ref`, ni `@click`, ni mise à jour sans recharger. Pour cela, choisir le [client Vue](clients.md).

## Écrire une page

Le fichier se place dans le dossier `templates` du module, avec la fin `.vue.html`.

```html
<template>
  <Page titre="Produits">
    <h1>Produits</h1>
    <EtatVide v-if="items.is_empty()" titre="Aucun produit" message="Ils apparaîtront ici." />
    <ul v-else>
      <li v-for="item in items" :key="item.id" :title="item.nom">{{ item.nom }}</li>
    </ul>
    <LienBouton to="/catalogue/pages/produits/ajout">Ajouter un produit</LienBouton>
  </Page>
</template>
```

```rust
#[imbolo_template::vue("produit/liste.vue.html")]
struct ListPage {
    frame: Frame,
    items: Vec<Row>,
}
```

`<Page>` place le contenu dans le cadre commun, qui utilise le champ `frame`. Le titre s'écrit `titre`, `:titre` ou `<template #titre>`.

## Ce qui est accepté

| Écriture | Rôle |
|---|---|
| `{{ valeur }}` | Afficher une valeur, toujours protégée |
| `v-if`, `v-else-if`, `v-else` | Choisir un élément |
| `v-for="item in items"`, `"(item, index) in items"` | Répéter un élément |
| `:attribut="valeur"` | Calculer un attribut. `:disabled` et ses semblables disparaissent si la valeur est fausse |
| `class` et `:class` | Assemblées. `:class` attend un texte |
| `<template v-if>`, `<template v-for>` | Grouper sans ajouter de balise |
| `:key` | Accepté et sans effet |

| Composant | Propriétés | Contenu |
|---|---|---|
| `Bouton` | `genre` | Texte |
| `LienBouton` | `to`, `genre`, `icone` | Texte |
| `Alerte` | `genre` | Texte |
| `Champ` | `nom`, `libelle`, `type`, `aide`, `step`, `facultatif`, `autocomplete` | Aucun |
| `Case` | `nom`, `libelle` | Aucun |
| `Cases` | `nom`, `libelle`, `choix` | Aucun |
| `Zone` | `nom`, `libelle`, `aide`, `facultatif` | Aucun |
| `ListeDeroulante` | `nom`, `libelle`, `valeurs`, `aide`, `facultatif`, `filtre` | Aucun |
| `OuiNon` | `nom`, `libelle`, `filtre` | Aucun |
| `Choix` | `nom`, `libelle`, `choix`, `facultatif`, `filtre` | Aucun |
| `Recherche` | `libelle` | Aucun |
| `Fichier` | `nom`, `libelle` | Aucun |
| `Apercu` | `adresse`, `libelle` | Aucun |
| `Icone` | `nom` | Aucun |
| `Image` | `adresse` | Aucun |
| `Pagination` | `etendue` | Aucun |
| `Carte` | `titre` | Éléments |
| `Tableau` | `legende` | Éléments |
| `EtatVide` | `titre`, `message` | Éléments |

Les champs lisent leur valeur et leur erreur dans `form`, un champ de la structure de type [`FormState`](pages.md).

Un composant ajouté par le projet est une macro de `interface/templates/composants.html` : `<FicheClient :nomComplet="nom" />` appelle `fiche_client(nom_complet)`.

## Expressions

Elles suivent les règles d'Askama, proches de Rust.

| JavaScript | Ici |
|---|---|
| `a === b`, `a !== b` | Accepté, traduit en `a == b`, `a != b` |
| `items.length` | Accepté pour une liste. Refusé pour un texte, que Rust mesure autrement |
| `actif ? 'Oui' : 'Non'` | Accepté dans `{{ }}` et dans un attribut. Dans une propriété de composant, entre deux textes fixes |
| `` `Page ${page}` `` | `'Page ' ~ page` |
| `if (texte)` | `v-if="!texte.is_empty()"` : une condition est vraie ou fausse, jamais un texte |
| `note ?? 'Non renseigné'` | Un texte préparé en Rust |

Les pages créées par `fw` préparent ces textes dans la structure `Row`.

## Erreurs

| Erreur | Ce qu'indique la compilation |
|---|---|
| Directive ou balise refusée | Fichier, ligne, colonne et remplacement conseillé |
| Expression mal écrite | Ligne du gabarit |
| Variable absente de la page, comme `titel` | Fichier, ligne, colonne et variables disponibles |
| Champ inconnu, comme `item.notte` | Nom du champ et structure de la page. `fw check` et `fw serve` ajoutent la ligne du gabarit |

`v-html`, `<script>`, `<style>`, `style`, les attributs comme `onclick` et les filtres d'Askama sont refusés, car ils contourneraient la protection de la page.

Une adresse calculée n'est pas contrôlée : ne pas placer dans `:href` une adresse complète saisie par une personne.

## Mélanger les deux syntaxes

Chaque page choisit la sienne. Un module garde la syntaxe avec laquelle il a été créé. Pour les prochains modules, changer `gabarits` dans `fw.toml`. Dans un projet créé avec Askama, ajouter d'abord `imbolo-template` à `[workspace.dependencies]`, au même endroit que `imbolo-runtime`.

## Limite

Le cadre des pages, la page d'erreur, les pages de compte et le tableau de bord restent écrits avec Askama.
