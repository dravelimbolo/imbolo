# Garder un résultat en mémoire

Un cache évite de refaire un calcul long ou une lecture très fréquente. Imbolo ne garde rien de lui-même : une valeur ancienne est un choix du projet.

## Activer

Dans le `Cargo.toml` du module :

```toml
imbolo-runtime = { workspace = true, features = ["cache"] }
```

## Employer

Dans le service, avec les cas d'usage :

```rust
pub struct ProduitService {
    repository: Arc<dyn ProduitRepository>,
    found: Cache<i64, Produit>,
}

pub fn new(repository: Arc<dyn ProduitRepository>) -> Self {
    // Au plus 1000 produits, une minute chacun.
    let found = Cache::new(1000, Duration::from_secs(60));
    Self { repository, found }
}

pub async fn find(&self, id: i64) -> Result<Produit> {
    let load = async { self.repository.find(id).await?.ok_or_else(|| missing(id)) };
    self.found.read(id, load).await
}
```

Après chaque modification et chaque suppression, oublier la valeur :

```rust
self.found.remove(&id).await;
```

| Fonction | Effet |
|---|---|
| `Cache::new(taille, durée)` | Les deux limites sont obligatoires |
| `read(clé, calcul)` | Rend la valeur gardée, ou fait le calcul |
| `remove(&clé)` | Oublie une valeur |
| `clear()` | Oublie tout |

Plusieurs demandes de la même clé attendent un seul calcul. Une erreur n'est jamais gardée.

## Pièges

1. **Une donnée qui dépend de la personne** doit avoir son identifiant dans la clé. Sinon, une personne lit la réponse d'une autre.
2. Chaque processus a ses propres valeurs. Avec plusieurs copies de l'application, `remove` agit sur une seule : les autres attendent la fin de la durée.
3. Une modification faite pendant un calcul peut laisser l'ancienne valeur, jusqu'à la fin de la durée. Ne pas garder un prix ou un stock qui sert à décider.
4. Ne pas remplir le cache depuis une transaction, qui peut encore être annulée.
5. Une page de liste a trop de variantes pour être gardée. Commencer par un index dans la base.

Les fichiers des [clients](clients.md) sont déjà gardés par le navigateur. Les [mesures](deploiement.md#mesures) montrent quelle route mérite un cache. Voir la [décision](adr/028-cache.md).
