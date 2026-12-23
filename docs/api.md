# API et formulaires

## Documentation

| Adresse | Contenu |
|---|---|
| `/documentation` | Interface Swagger, pour lire et essayer les URL |
| `/openapi.json` | Document OpenAPI 3.1 |

Ces deux adresses existent en développement. En production, elles sont absentes sauf avec `FW_DOCUMENTATION=1`, à définir pour tous les processus.

`fw openapi --output openapi.json` écrit le document sans configurer quoi que ce soit.

Méthodes, chemins et droits viennent des routes : une URL ne peut pas être oubliée. Les types se décrivent à la suite de la route.

```rust
Routes::new()
    .post("/articles", Access::Role("redacteur"), create)
    .accepts::<NewArticle>()
    .returns::<Article>(StatusCode::CREATED)
```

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

## Limites

1. Les titres et les descriptions longues des URL ne se règlent pas encore.
2. L'affichage des erreurs dans une page HTML arrive avec le frontend, au jalon J6.
