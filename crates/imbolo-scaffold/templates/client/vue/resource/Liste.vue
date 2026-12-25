<script setup lang="ts">
import { useQuery } from "@tanstack/vue-query";
import { computed } from "vue";
import { RouterLink, useRoute{{vue_router}} } from "vue-router";

import { Criteria{{search_readers}} } from "../../../api/criteria";
import { {{display_functions}} } from "../../../api/display";
{{search_import}}import { t } from "../../../api/language";
{{role_import}}import { Alerte, {{search_components}}EtatVide, LienBouton, Tableau } from "../../../ui";
import { FILTERS, PAGE_SIZE } from "./data";
import { {{list_choices_of}}pageOf } from "./queries";

const PATH = "/{{module}}/{{plural}}";

const route = useRoute();
{{vue_use_router}}const criteria = computed(
  () => new Criteria((name) => [route.query[name]].flat()[0], FILTERS),
);
const page = computed(() => criteria.value.page);
const { data, error } = useQuery(
  computed(() => pageOf(criteria.value.at(page.value))),
);
{{vue_search}}{{vue_rights}}const items = computed(() => data.value?.items ?? []);
const pages = computed(() => Math.ceil((data.value?.total ?? 0) / PAGE_SIZE));
</script>

<template>
  <div class="entete">
    <h1>{{ t("{{title}}") }}</h1>
    <LienBouton v-if="rights.add && items.length > 0" :to="`${PATH}/ajout`">
      {{ t("Ajouter un élément") }}
    </LienBouton>
  </div>
{{vue_form}}  <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
  <p v-else-if="!data" role="status">{{ t("Chargement…") }}</p>
  <EtatVide
    v-if="data && pages === 0 && criteria.isFiltered"
    :titre="t('Aucun résultat')"
    :message="t('Aucun élément ne correspond à cette recherche.')"
  >
    <LienBouton :to="PATH" genre="secondaire">
      {{ t("Effacer la recherche") }}
    </LienBouton>
  </EtatVide>
  <EtatVide
    v-else-if="data && items.length === 0"
    :titre="t('Aucun élément')"
    :message="t('Les éléments ajoutés apparaîtront ici.')"
  >
    <LienBouton v-if="page > 0" :to="{ path: PATH, query: criteria.at(0) }" genre="secondaire">
      {{ t("Revenir au début de la liste") }}
    </LienBouton>
    <LienBouton v-else-if="rights.add" :to="`${PATH}/ajout`">
      {{ t("Ajouter un élément") }}
    </LienBouton>
  </EtatVide>
  <Tableau
    v-if="items.length > 0"
    :legende="t('{{title}}') + ', ' + t('page {page} sur {pages}', { page: page + 1, pages })"
  >
    <thead>
      <tr>
{{vue_headers}}{{vue_file_headers}}        <th v-if="rights.change || rights.remove" scope="col">{{ t("Actions") }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="item in items" :key="item.id">
{{vue_cells}}{{vue_file_cells}}        <td v-if="rights.change || rights.remove">
          <div class="actions">
            <RouterLink
              v-if="rights.change"
              :to="`${PATH}/${item.id}`"
              :aria-label="t('Modifier l\'élément {id}', { id: item.id })"
            >
              {{ t("Modifier") }}
            </RouterLink>
            <RouterLink
              v-if="rights.remove"
              :to="`${PATH}/${item.id}/suppression`"
              :aria-label="t('Supprimer l\'élément {id}', { id: item.id })"
            >
              {{ t("Supprimer") }}
            </RouterLink>
          </div>
        </td>
      </tr>
    </tbody>
  </Tableau>
  <nav
    v-if="pages > 1 && page < pages"
    class="actions"
    :aria-label="t('Pages de la liste')"
  >
    <LienBouton
      v-if="page > 0"
      :to="{ path: PATH, query: criteria.at(page - 1) }"
      genre="secondaire"
    >
      {{ t("Page précédente") }}
    </LienBouton>
    <LienBouton
      v-if="page + 1 < pages"
      :to="{ path: PATH, query: criteria.at(page + 1) }"
      genre="secondaire"
    >
      {{ t("Page suivante") }}
    </LienBouton>
  </nav>
</template>
