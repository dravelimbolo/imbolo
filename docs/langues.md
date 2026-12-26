# Proposer plusieurs langues

```toml
schema = 1
langues = ["fr", "en"]
```

Lancer ensuite `fw generate wiring`. La première langue est celle par défaut. Sans ce réglage, l'application garde les phrases écrites dans le code.

## Choix de la langue

```mermaid
flowchart LR
    A["Langue du compte"] -- "copiée à la connexion" --> C["Cookie langue"]
    C -- absent --> N["Langue du navigateur"]
    N -- non déclarée --> P["Première langue du projet"]
```

Une langue que le projet ne déclare pas est ignorée.

## Choix gardé dans le compte

Avec `fw add auth`, chaque personne choisit sa langue et son fuseau dans « Mon compte », à l'adresse `/auth/pages/preferences`. Un client emploie l'API :

| Adresse | Effet |
|---|---|
| `GET /api/v1/auth/preferences` | Lire le choix |
| `PUT /api/v1/auth/preferences` | L'enregistrer, par exemple `{"language": "en", "zone": "Europe/Paris"}`. `null` le retire |

Le choix vaut sur tous les appareils après la connexion. Il est effacé du navigateur à la déconnexion, pour ne pas s'appliquer à la personne suivante. Un compte sans choix suit le navigateur pour la langue, et le projet pour le fuseau.

La connexion remplace aussi un cookie `langue` ou `fuseau` écrit par votre propre code.

Un courriel suit la langue du compte. Une adresse encore inconnue reçoit la langue de sa demande.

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

## Dans une page du serveur

Les pages créées par `fw` sont déjà prêtes. Dans les vôtres, `frame` donne la langue de la personne :

| Écriture | Résultat |
|---|---|
| `{{ frame.t("Ajouter un élément") }}` | Texte traduit |
| `{{ frame.t("Modifier l'élément " ~ item.id) }}` | Traduit avec la clé `Modifier l'élément {id}` |
| `{{ frame.count(total, "élément", "éléments") }}` | Nom accordé, puis traduit |
| `{{ frame.shown(item.content.sortie) }}` | Date, oui ou non, ou valeur absente |
| `{{ frame.long_date(item.content.sortie) }}` | « 4 juillet 2026 » |
| `{{ frame.ago(item.content.envoi) }}` | « il y a 3 jours », « dans 2 heures » |
| `{{ frame.money(item.content.prix, "€") }}` | « 1 250,00 € », et « €1,250.00 » en anglais |
| `{{ frame.number(total) }}` | « 1 234 567 » |
| `{{ frame.excerpt(item.content.resume, 80) }}` | Début du texte, coupé entre deux mots |

La syntaxe de Vue s'écrit de la même façon : `:titre="frame.t('Accueil')"`. Avant un `~`, entourer l'appel de parenthèses : `(frame.t(TITLE)) ~ " : "`. Ne jamais traduire une donnée enregistrée : afficher `{{ item.content.nom }}`.

## Dans un client Angular, React ou Vue

Les trois clients emploient la même fonction et les mêmes fichiers `traductions/<langue>.toml` :

```ts
import { t } from "../api/language";

t("Ajouter un élément");
t("Modifier l'élément {id}", { id: item.id });
```

Le nom entre accolades est le même dans le code et dans la traduction. Dans un composant Angular, ajouter `protected readonly t = t;` pour employer `t` dans son gabarit.

Après un changement dans `traductions/`, lancer `fw generate wiring` : les textes sont copiés dans `client/src/generated/translations.ts`. La langue est choisie comme sur le serveur, au chargement de la page. Pour en changer, écrire le cookie `langue`, puis recharger la page.

## Trouver les textes oubliés

`fw check` cherche les textes de page et d'écran sans traduction :

```text
modules/catalogue/templates/produit/liste.html:22 : « Prix » n'est pas traduit dans modules/catalogue/traductions/en.toml
```

L'ordre du jour et du mois se traduit aussi, avec les clés `%d/%m/%Y` et `%d/%m/%Y %H:%M`.

## Limites

1. Les clients Angular, React et Vue affichent les heures dans le fuseau de l'appareil, et n'ont pas encore d'écran pour ce choix.
2. Les données enregistrées ne sont pas traduites. Un message d'erreur nomme une ressource comme dans le code.
3. Une autre langue que l'anglais demande de traduire aussi les messages d'Imbolo, listés dans `crates/imbolo-runtime/traductions/en.toml`.

Voir la [décision](adr/021-langues.md).
