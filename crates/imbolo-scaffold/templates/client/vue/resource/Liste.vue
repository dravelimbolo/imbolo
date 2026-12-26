<script setup lang="ts">
import { useQuery } from "@tanstack/vue-query";
import { computed } from "vue";
import { useRoute{{vue_router}} } from "vue-router";

import { Criteria{{search_readers}} } from "../../../api/criteria";
{{search_import}}import { t } from "../../../api/language";
{{role_import}}import { Alerte, {{search_components}}EtatVide, Icone, LienBouton, Pagination } from "../../../ui";
import { FILTERS, PAGE_SIZE } from "./data";
import Elements from "./Elements.vue";
import { {{list_choices_of}}pageOf } from "./queries";
import screen from "./routes";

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
const total = computed(() => data.value?.total ?? 0);
const pages = computed(() => Math.ceil(total.value / PAGE_SIZE));
</script>

<template>
  <div class="entete">
    <div class="entete-titre">
      <span class="dessin"><Icone :nom="screen.icon" /></span>
      <h1>{{ t("{{title}}") }}</h1>
    </div>
    <LienBouton v-if="rights.add && items.length > 0" :to="`${PATH}/ajout`">
      <Icone nom="plus" />{{ t("Ajouter un élément") }}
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
      <Icone nom="plus" />{{ t("Ajouter un élément") }}
    </LienBouton>
  </EtatVide>
  <template v-if="items.length > 0">
    <Elements {{vue_elements}} />
    <Pagination
      :chemin="PATH"
      :criteres="criteria"
      :total="total"
      :taille="PAGE_SIZE"
    />
  </template>
</template>
