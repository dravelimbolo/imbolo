//! Stockage des liens : clés, tables de liaison et noms des éléments liés.

use std::collections::BTreeMap;

use super::super::{Resource, files};
use super::{Link, each, join_constant, join_table, pascal, when};

/// Lecture d'un seul élément, complété comme ceux d'une liste.
const FOUND: &str = "        let found = found.map_err(|e| imbolo_data::error(&e))?;\n        Ok(self.complete(found.into_iter().collect()).await?.pop())\n";

pub(super) fn values(resource: &Resource, links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let mut values = vec![completed(resource, links)];
    values.extend(if links.iter().any(Link::is_many) {
        transaction(links)
    } else {
        stored(resource, links)
    });
    // Deux champs peuvent viser la même ressource.
    let targets: BTreeMap<_, _> = links.iter().map(|link| (link.constant(), link)).collect();
    let names = targets.into_iter().map(|(constant, link)| {
        let table = link.table();
        let (order, shown) = link.target.shown().map_or_else(
            || ("Id".to_owned(), "row.id.to_string()".to_owned()),
            |field| (pascal(&field.name), format!("row.{}", field.name)),
        );
        format!(
            "/// Lien vers {}, avec le nom affiché pour chaque élément.\nconst {constant}: Target<{table}::Entity> = Target {{\n    id: {table}::Column::Id,\n    order: {table}::Column::{order},\n    name: |row| (row.id, {shown}),\n}};\n\n",
            link.target.name
        )
    });
    values.push((
        "{{links_names}}",
        names.collect::<String>() + &constants(resource, links),
    ));
    values.extend(migration(links));
    values
}

fn many<'a>(links: &'a [Link<'a>]) -> impl Iterator<Item = &'a Link<'a>> {
    links.iter().filter(|link| link.is_many())
}

/// Tables de liaison employées par ce stockage.
fn constants(resource: &Resource, links: &[Link<'_>]) -> String {
    let joins = many(links).map(|link| {
        format!(
            "/// Liens vers {}, dans leur propre table.\nconst {}: Join = Join::new(\"{}\");\n\n",
            link.target.name,
            join_constant(link.field),
            join_table(resource, link.field)
        )
    });
    joins.collect()
}

/// Clés, index et tables ajoutés par la migration.
fn migration(links: &[Link<'_>]) -> [(&'static str, String); 5] {
    let created = many(links).map(|link| {
        let target = link.resource();
        format!(
            "?;\n        {}.create(manager, TABLE, \"{}_{}\").await",
            join_constant(link.field),
            target.module,
            target.plural
        )
    });
    let dropped = many(links).map(|link| {
        format!(
            "        {}.drop(manager).await?;\n",
            join_constant(link.field)
        )
    });
    let has_many = many(links).next().is_some();
    let has_one = links.iter().any(|link| !link.is_many());
    let import = match (has_one, has_many) {
        (false, false) => "",
        (true, false) => "use imbolo_data::links::{self, Target};\n",
        (false, true) => "use imbolo_data::join::Join;\nuse imbolo_data::links::Target;\n",
        (true, true) => "use imbolo_data::join::Join;\nuse imbolo_data::links::{self, Target};\n",
    };
    let keys = each(links, |link| {
        if link.is_many() {
            return String::new();
        }
        let target = link.resource();
        format!(
            "\n.foreign_key(&mut links::key(TABLE, \"{}\", \"{}_{}\"))",
            link.field.name, target.module, target.plural
        )
    });
    let indexes = each(links, |link| {
        if link.is_many() {
            return String::new();
        }
        format!(
            "?;\n        links::create_index(manager, TABLE, \"{}\").await",
            link.field.name
        )
    });
    [
        ("{{target_import}}", import.to_owned()),
        ("{{keys}}", keys),
        ("{{indexes}}", indexes + &created.collect::<String>()),
        ("{{joins_down}}", dropped.collect()),
        (
            "{{transaction_trait}}",
            if has_many { "TransactionTrait, " } else { "" }.to_owned(),
        ),
    ]
}

/// Lecture des noms d'une page, une fois par lien et non par ligne.
fn names_read(links: &[Link<'_>]) -> String {
    each(links, |link| {
        if link.is_many() {
            return format!(
                "let mut {}_linked = {}.read(&self.database, rows.iter().map(|row| row.id), &{}).await?;\n",
                link.name(),
                join_constant(link.field),
                link.constant()
            );
        }
        let field = &link.field.name;
        let ids = if link.field.optional {
            format!("filter_map(|row| row.{field})")
        } else {
            format!("map(|row| row.{field})")
        };
        format!(
            "let {}_names = {}.names(&self.database, rows.iter().{ids}).await?;\n",
            link.name(),
            link.constant()
        )
    })
}

/// Noms de chaque ligne, repris dans ce qui vient d'être lu.
fn names_placed(links: &[Link<'_>]) -> String {
    if links.is_empty() {
        return String::new();
    }
    let placed = each(links, |link| {
        let (name, field) = (link.name(), &link.field.name);
        if link.is_many() {
            format!("{name}: {name}.names,\n")
        } else if link.field.optional {
            format!("{name}: row.{field}.and_then(|id| {name}_names.get(&id).cloned()),\n")
        } else {
            format!("{name}: {name}_names.get(&row.{field}).cloned(),\n")
        }
    });
    let linked = many(links).map(|link| {
        format!(
            "let {0} = {0}_linked.remove(&row.id).unwrap_or_default();\n",
            link.name()
        )
    });
    let linked: String = linked.collect();
    format!("{linked}            let links = {{{{Name}}}}Links {{\n{placed}            }};\n")
}

/// Éléments d'une page, avec ce qui vient d'autres tables.
fn completed(resource: &Resource, links: &[Link<'_>]) -> (&'static str, String) {
    let member = if links.is_empty() { "" } else { "links, " };
    let read = names_read(links) + &files::described(resource);
    let placed = names_placed(links) + &files::placed(resource);
    let members = format!("{member}{}", files::completed(resource));
    // Les identifiants liés ne sont pas dans la ligne : ils complètent son contenu.
    let ids = many(links)
        .map(|link| format!("item.content.{} = {}.ids;\n", link.field.name, link.name()));
    let ids: String = ids.collect();
    let item = format!("{{{{Name}}}} {{ {members}..row.into() }}");
    let item = if ids.is_empty() {
        item
    } else {
        format!("let mut item = {item};\n{ids}item")
    };
    let text = format!(
        "\nimpl Database{{{{Name}}}}Repository {{\n    /// Ajoute ce qui est lu dans d'autres tables, en une requête par champ.\n    async fn complete(&self, rows: Vec<Model>) -> imbolo_runtime::Result<Vec<{{{{Name}}}}>> {{\n{read}        Ok(rows.into_iter().map(|row| {{\n{placed}            {item}\n        }}).collect())\n    }}\n}}\n"
    );
    let is_simple = links.is_empty() && resource.files.is_empty();
    (
        "{{links_complete}}",
        if is_simple { String::new() } else { text },
    )
}

/// Lecture des noms d'un élément et des choix proposés.
fn reading(links: &[Link<'_>]) -> (&'static str, String) {
    let one = each(links, |link| {
        if link.is_many() {
            return format!(
                "{}: {}.names(&self.database, content.{}.iter().copied()).await?.into_values().collect(),\n",
                link.name(),
                link.constant(),
                link.field.name
            );
        }
        format!(
            "{}: {}.name(&self.database, {}).await?,\n",
            link.name(),
            link.constant(),
            link.wanted("content")
        )
    });
    let choices = each(links, |link| {
        format!(
            "\n    async fn {}_choices(&self, current: {}) -> imbolo_runtime::Result<Vec<imbolo_runtime::input::Choice>> {{\n        {}.choices(&self.database, current).await\n    }}\n",
            link.name(),
            link.current_type(),
            link.constant()
        )
    });
    (
        "{{links_storage}}",
        when(
            links,
            &format!(
                "\n    async fn links(&self, content: &{{{{Name}}}}Content) -> imbolo_runtime::Result<{{{{Name}}}}Links> {{\n        Ok({{{{Name}}}}Links {{\n{one}        }})\n    }}\n{choices}"
            ),
        ),
    )
}

/// Écriture d'un élément et de ses liens, dans une seule transaction.
fn transaction(links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let kept = many(links).map(|link| {
        let field = &link.field.name;
        format!("        let {field} = content.{field}.clone();\n")
    });
    let start = kept.collect::<String>()
        + "        let transaction = self.database.begin().await.map_err(|e| imbolo_data::error(&e))?;\n";
    let replaced = |id: &str| {
        let lines = many(links).map(|link| {
            let (join, field) = (join_constant(link.field), &link.field.name);
            format!("{join}.replace(&transaction, {id}, &{field}).await?;\n")
        });
        lines.collect::<String>()
            + "transaction.commit().await.map_err(|e| imbolo_data::error(&e))?;\n"
    };
    let insert = format!(
        "{start}        let saved = row(content).insert(&transaction).await;\n        let saved = saved.map_err(|e| {{{{refused}}}}(&e))?;\n{}        let mut saved = self.complete(vec![saved]).await?;\n        Ok(saved.remove(0))\n",
        replaced("saved.id")
    );
    let update = format!(
        "{{ {} Ok(self.complete(vec![saved]).await?.pop()) }}",
        replaced("id")
    );
    vec![
        reading(links),
        (
            "{{stored_list}}",
            "        self.complete(rows).await\n".to_owned(),
        ),
        ("{{stored_found}}", FOUND.to_owned()),
        ("{{stored_insert}}", insert),
        ("{{links_before}}", start),
        ("{{writer}}", "transaction".to_owned()),
        ("{{stored_update}}", update),
    ]
}

/// Lignes différentes quand il faut joindre les noms.
fn stored(resource: &Resource, links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let pick =
        |simple: &str, linked: &str| if links.is_empty() { simple } else { linked }.to_owned();
    let is_simple = links.is_empty() && resource.files.is_empty();
    let read = |simple: &str, complete: &str| if is_simple { simple } else { complete }.to_owned();
    let member = if links.is_empty() { "" } else { "links, " };
    let updated = format!(
        "{{{{Name}}}} {{ {member}{}..saved.into() }}",
        files::kept(resource)
    );
    vec![
        reading(links),
        (
            "{{stored_list}}",
            read(
                "        Ok(rows.into_iter().map(Into::into).collect())\n",
                "        self.complete(rows).await\n",
            ),
        ),
        (
            "{{stored_found}}",
            read(
                "        Ok(found.map_err(|e| imbolo_data::error(&e))?.map(Into::into))\n",
                FOUND,
            ),
        ),
        (
            "{{stored_insert}}",
            pick(
                "        let saved = row(content).insert(&self.database).await;\n        saved.map(Into::into).map_err(|e| {{refused}}(&e))\n",
                "        let links = self.links(&content).await?;\n        let saved = row(content).insert(&self.database).await;\n        let saved = saved.map_err(|e| {{refused}}(&e))?;\n        Ok({{Name}} { links, ..saved.into() })\n",
            ),
        ),
        (
            "{{links_before}}",
            when(links, "        let links = self.links(&content).await?;\n"),
        ),
        ("{{writer}}", "self.database".to_owned()),
        (
            "{{stored_update}}",
            format!("Ok(Some({}))", read("saved.into()", &updated)),
        ),
    ]
}
