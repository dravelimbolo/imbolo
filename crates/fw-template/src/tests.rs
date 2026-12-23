//! Traductions et refus.

#![allow(clippy::unwrap_used)]

use super::translate;

const START: &str = "{% import \"composants.html\" as ui %}";

#[track_caller]
fn gives(template: &str, expected: &str) {
    let text = format!("<template>{template}</template>");
    let found = translate(&text).map_err(|problem| problem.message).unwrap();
    assert_eq!(found, format!("{START}{expected}"));
}

/// Le repère `^` désigne la position attendue de l'erreur.
#[track_caller]
fn refuses(template: &str, reason: &str) {
    let text = format!("<template>\n{template}\n</template>");
    let offset = text.find('^').unwrap();
    let problem = translate(&text.replacen('^', "", 1)).unwrap_err();
    assert_eq!(problem.offset, offset, "{}", problem.message);
    assert!(problem.message.contains(reason), "{}", problem.message);
}

#[test]
fn traduit_les_valeurs_et_les_attributs() {
    gives("<p>{{ nom }}</p>", "<p>{{ nom }}</p>");
    gives("<br><hr/>é &amp; {", "<br><hr>é &amp; {");
    gives("<i />", "<i></i>");
    gives("<a :href=\"lien\">x</a>", "<a href=\"{{ lien }}\">x</a>");
    gives(
        "<a v-bind:href=\"'/a/' ~ id\"></a>",
        "<a href=\"{{ \"/a/\" ~ id }}\"></a>",
    );
    gives(
        "<i :title=\"&quot;l'a&quot;\"></i>",
        "<i title=\"{{ \"l'a\" }}\"></i>",
    );
    gives("<i :title='\"a\"'></i>", "<i title=\"{{ \"a\" }}\"></i>");
    gives("<i title='\"a\"'></i>", "<i title=\"&quot;a&quot;\"></i>");
    gives(
        "<i class=\"a\" :class=\"b\"></i>",
        "<i class=\"a {{ b }}\"></i>",
    );
    gives(
        "<i :class=\"b\" class=\"a\"></i>",
        "<i class=\"a {{ b }}\"></i>",
    );
    let disabled = "<input{% if a || !b && c %} disabled{% endif %}>";
    gives("<input :disabled=\"a || !b && c\">", disabled);
}

#[test]
fn traduit_les_conditions_et_les_boucles() {
    gives(
        "<p v-if=\"a > 1\">1</p> <!-- {{ non }} --> <p v-else-if='b'>2</p><p v-else>3</p>",
        "{% if a > 1 %}<p>1</p>  {% elif b %}<p>2</p>{% else %}<p>3</p>{% endif %}",
    );
    gives(
        "<p v-if='a'></p><p v-if='b'></p>",
        "{% if a %}<p></p>{% endif %}{% if b %}<p></p>{% endif %}",
    );
    gives(
        "<li v-for=\"p in produits\" :key=\"p.id\">{{ p.nom }}</li>",
        "{% for p in produits %}<li>{{ p.nom }}</li>{% endfor %}",
    );
    gives(
        "<template v-for=\"(p, i) of a.b\">{{ i }}</template>",
        "{% for p in a.b %}{% let i = loop.index0 %}{{ i }}{% endfor %}",
    );
}

#[test]
fn traduit_les_composants() {
    gives(
        "<Bouton genre='danger'>\n Retirer {{ nom }} !\n</Bouton>",
        "{% call ui::bouton(genre=\"danger\", libelle=\"Retirer \" ~ (nom) ~ \" !\") %}{% endcall %}\n\n",
    );
    gives(
        "<LienBouton to='/a'>{{ a }} {{ b }}</LienBouton>",
        "{% call ui::lien_bouton(href=\"/a\", libelle=(a) ~ \" \" ~ (b)) %}{% endcall %}",
    );
    gives(
        "<Champ nom=\"prix\" libelle=\"Prix &amp; taxe\" type=\"number\" facultatif />",
        "{% call ui::champ(form=form, nom=\"prix\", libelle=\"Prix & taxe\", genre=\"number\", requis=!(true)) %}{% endcall %}",
    );
    gives(
        "<Carte :titre=\"t\"><b>x</b></Carte>",
        "{% call ui::carte(titre=(t)) %}<b>x</b>{% endcall %}",
    );
    gives(
        "<FicheClient :nomComplet=\"n\" />",
        "{% call ui::fiche_client(nom_complet=(n)) %}{% endcall %}",
    );
}

#[test]
fn place_la_page_dans_le_gabarit_commun() {
    let start = format!("{{% extends \"gabarits/page.html\" %}}{START}");
    let end = "{% block contenu %}<p></p>{% endblock %}";
    for (page, title) in [
        ("<Page titre=\"L'é\"><p></p></Page>", "{{ \"L'é\" }}"),
        ("<Page :titre=\"T\"><p></p></Page>", "{{ T }}"),
        (
            "<Page><template #titre>a{{ b }}</template><p></p></Page>",
            "a{{ b }}",
        ),
    ] {
        let found = translate(&format!("<template>{page}</template>")).unwrap();
        assert_eq!(
            found,
            format!("{start}{{% block titre %}}{title}{{% endblock %}}{end}")
        );
    }
}

/// Une erreur d'Askama donne alors la ligne du fichier d'origine.
#[test]
fn garde_le_numero_des_lignes() {
    let text = "<!-- a\n -->\n<template>\n<Page\n titre='a'>\n<Bouton\n genre='a'>\n a\n</Bouton>\n<i\n title='a'\n/>\n{{\n a\n}}<!--\n--><p v-if='a'\n></p>\n<b v-else/>repère</Page></template>";
    let found = translate(text).unwrap();
    let line = |text: &str| text[..text.find("repère").unwrap()].matches('\n').count();
    assert_eq!(line(&found), line(text), "{found}");
}

#[test]
fn refuse_ce_qui_contourne_la_protection() {
    refuses("<p ^v-html=\"a\"></p>", "sans protection");
    refuses("{{ a ^| safe }}", "les filtres");
    refuses("<p>^{% if a %}</p>", "la syntaxe {% %}");
    refuses("a ^{# b #}", "la syntaxe {% %}");
    refuses("<p title=\"a ^{{ b }}\"></p>", "écrire :attribut");
    refuses("<p title=\"^{% raw %}\"></p>", "la syntaxe {% %}");
    refuses("<Carte titre=\"^{{ b }}\"></Carte>", "écrire :attribut");
    refuses("<^script>a</script>", "interdit le code");
    refuses("<^style>a</style>", "interdit le code");
    refuses("<p ^onclick=\"a()\"></p>", "interdit le code");
    refuses("<p ^:onclick=\"a\"></p>", "interdit le code");
    refuses("<p ^:STYLE=\"a\"></p>", "interdit le code");
    refuses("<iframe ^:srcdoc=\"a\"></iframe>", "interdit le code");
}

#[test]
fn refuse_ce_qui_demande_un_navigateur() {
    refuses("<p ^@click=\"a\"></p>", "pas de JavaScript");
    refuses("<p ^v-on:click=\"a\"></p>", "pas de JavaScript");
    refuses("<input ^v-model=\"a\">", "employer <Champ>");
    refuses("<p ^v-show=\"a\"></p>", "employer v-if");
    refuses("<p ^v-text=\"a\"></p>", "écrire {{ valeur }}");
    refuses("<p ^v-bind=\"a\"></p>", "nommer l'attribut");
    refuses("<^slot />", "écrire une macro");
    refuses("<^component :is='a' />", "écrire une macro");
    refuses("<p ^v-once></p>", "n'est pas accepté");
    refuses("<p ^:a.prop=\"b\"></p>", "n'est pas accepté");
}

#[test]
fn refuse_les_expressions_de_javascript() {
    refuses("{{ a ^=== b }}", "écrire ==");
    refuses("{{ a ^!== b }}", "écrire !=");
    refuses("{{ a ^? 1 : 2 }}", "v-if et v-else");
    refuses("{{ ^`a` }}", "assembler un texte");
    refuses("{{ a.map(x ^=> x) }}", "une fonction");
    refuses("<p :class=\"^{ a: b }\"></p>", "une liste ou un objet");
    refuses("<p :title=\"^{ a: b }\"></p>", "un objet");
    refuses("{{ ^'a }}", "pas fermé");
}

#[test]
fn refuse_un_gabarit_mal_construit() {
    refuses("<p>^</b>", "ferme <p>");
    refuses("<p><b>^</p></b>", "écrire </b>");
    refuses("^{{ a", "n'est pas fermé");
    refuses("<p a=^b></p>", "entre guillemets");
    refuses("<p a='1' ^a='2'></p>", "deux fois");
    refuses("<p a='1' ^:a='b'></p>", "sans deux-points");
    refuses("<p ^v-else></p>", "doit suivre");
    refuses("<p v-if='a'></p>b<p ^v-else></p>", "doit suivre");
    refuses(
        "<p v-if='a' ^v-for='b in c'></p>",
        "sur un <template> autour",
    );
    refuses("<p v-for='^b'></p>", "produit in produits");
    refuses("<^template>a</template>", "ajouter v-if");
    refuses("<p><^Page titre='a'></Page></p>", "directement dans");
    refuses("<^Page></Page>", "un seul titre");
}

#[test]
fn refuse_une_propriete_inconnue() {
    refuses(
        "<Bouton ^taille='a'>b</Bouton>",
        "Propriétés acceptées : genre",
    );
    refuses("<^Bouton></Bouton>", "le texte de <Bouton> manque");
    refuses("<Bouton><^b>a</b></Bouton>", "seulement du texte");
    refuses("<^Champ nom='a' libelle='b'>c</Champ>", "aucun contenu");
    refuses("<Carte titre='^&nbsp;'></Carte>", "écrire directement");
}

#[test]
fn donne_la_ligne_et_la_colonne() {
    let text = "<template>\n  <p>é</p><p v-html=\"a\"></p>\n</template>";
    assert_eq!(translate(text).unwrap_err().position(text), (2, 14));
    assert!(translate("<p></p>").is_err());
    assert!(translate("<template></template><script></script>").is_err());
}
