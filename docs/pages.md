# Pages et formulaires

Un module peut servir des pages HTML à côté de son API. Elles fonctionnent sans JavaScript et suivent le module quand il devient un service.

```rust
Routes::new()
    .page("/pages/produits", Access::Authenticated, list)
    .action("/pages/produits", Access::Role("admin"), create)
```

| Méthode | Usage |
|---|---|
| `page` | Lire une page |
| `action` | Traiter un formulaire |
| `asset` | Servir un fichier public contenu dans le programme |

La règle d'accès reste obligatoire. Une page n'apparaît pas dans la documentation de l'API et aucun cache ne la garde.

## Traiter un formulaire

```mermaid
flowchart LR
    F["Formulaire"] --> L{"Saisie correcte ?"}
    L -- non --> R["Même page, avec la saisie et une erreur par champ"]
    L -- oui --> E["Écriture"] --> D["Redirection vers la page de confirmation"]
```

```rust
async fn create(frame: Frame, Form { state, content }: Form<ProductRequest>) -> Result<Response> {
    let created = match content {
        Ok(product) => service.create(product.into()).await,
        Err(error) => Err(error),
    };
    match created {
        Ok(_) => Ok(done("/catalogue/pages/produits", "cree")?.into_response()),
        Err(error) if error.kind == ErrorKind::Invalid => {
            let form = state.refused(error);
            Ok((StatusCode::UNPROCESSABLE_ENTITY, Page(FormPage { frame, form })).into_response())
        }
        Err(error) => Err(error),
    }
}
```

| Type | Rôle |
|---|---|
| `Form<T>` | Lit le même type que l'API et garde la saisie refusée |
| `FormState` | Donne au gabarit chaque valeur et son erreur |
| `Frame` | Donne la personne connectée, la page ouverte et l'action terminée |
| `Page` | Rend un gabarit |

Un champ secret ne doit jamais être réaffiché.

## Erreurs dans un navigateur

| Situation | Réponse |
|---|---|
| Connexion requise | Page de connexion, puis retour à la page demandée |
| Droit insuffisant, adresse absente, panne | Page d'erreur du projet |
| Client de l'API | JSON, sans changement |

La distinction se fait sur l'en-tête `Accept` : un navigateur qui ouvre une adresse annonce `text/html`.

Le retour après connexion n'accepte qu'une adresse de l'application. Une adresse extérieure est refusée.
