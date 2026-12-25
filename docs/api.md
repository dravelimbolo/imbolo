# API et formulaires

## Version

Toutes les URL de l'API commencent par `/api/v1`. Le préfixe est posé au démarrage : le code d'un module écrit seulement `/produits`.

| Adresse | Contenu | Version |
|---|---|---|
| `/api/v1/catalogue/produits` | API, pour un programme | Oui |
| `/catalogue/pages/produits` | Page du serveur, pour une personne | Non |
| `/notifications/flux` | Connexion WebSocket | Non |
| `/health` et `/sante` | Sonde de surveillance, qui répond `ok` | Non |

Dans la version 1, une réponse peut recevoir un champ de plus. Retirer un champ, changer son type ou rendre un champ obligatoire demande une nouvelle version. La [décision 030](adr/030-version-de-l-api.md) explique ce choix.

## Documentation

| Adresse | Contenu |
|---|---|
| `/docs` | Interface Swagger, pour lire et essayer les URL. `/documentation` mène à la même page |
| `/openapi.json` | Document OpenAPI 3.1 |

Ces adresses existent en développement. En production, elles sont absentes sauf avec `FW_DOCUMENTATION=1`, à définir pour tous les processus.

`fw openapi --output openapi.json` écrit le document sans configurer quoi que ce soit.

Méthodes, chemins et droits viennent des routes : une URL ne peut pas être oubliée. Les types se décrivent à la suite de la route.

```rust
Routes::new()
    .about("Articles du journal")
    .post("/articles", Access::Role("redacteur"), create)
    .summary("Article : ajouter")
    .description("L'article reste invisible jusqu'à sa publication.")
    .accepts::<NewArticle>()
    .returns::<Article>(StatusCode::CREATED)
```

| Appel | Dans Swagger |
|---|---|
| `about` | Phrase à côté du nom du module |
| `summary` | Titre court de l'URL |
| `description` | Explication, en Markdown. La règle d'accès s'y ajoute seule |
| Commentaire `///` d'un champ | Description du champ |

Le nom et la version affichés sont ceux du projet, dans `app/Cargo.toml` et `Cargo.toml`. Un commentaire `///` placé sur un type reçu ou rendu est donc public.

`fw generate resource` écrit ces lignes. Après une extraction, l'application réunit les documents de ses services. Si l'un d'eux ne répond pas, une erreur est rendue plutôt qu'un document incomplet.

## Lire une requête

`Input<T>` accepte du JSON ou un formulaire HTML et rend toutes les erreurs en une fois.

```json
{
  "kind": "invalid",
  "message": "certains champs sont incorrects",
  "fields": {
    "nom": "est obligatoire",
    "prix": "valeur incorrecte"
  }
}
```

La lecture vérifie d'abord les types. Les règles du domaine sont ensuite vérifiées, toutes ensemble elles aussi. Une valeur refusée n'est jamais recopiée dans la réponse.

Dans un formulaire, une case décochée vaut faux et un champ facultatif vide est considéré comme absent.
