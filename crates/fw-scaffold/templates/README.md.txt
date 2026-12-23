# {{name}}

| Dossier | Contenu |
|---|---|
| `app` | Démarrage et tests HTTP |
| `modules` | Métier, cas d'usage et adaptateurs |
| `contracts` | Ce que chaque module montre aux autres |
| `generated` | Câblage produit par `fw`, à ne pas modifier |

```bash
cargo run
cargo test --workspace
fw check
```
