<script setup lang="ts">
import { useQuery } from "@tanstack/vue-query";
import { computed } from "vue";
import { RouterLink, useRoute } from "vue-router";

import { {{display_functions}} } from "../../../api/display";
import { t } from "../../../api/language";
{{role_import}}import { Alerte, EtatVide, LienBouton, Tableau } from "../../../ui";
import { PAGE_SIZE } from "./data";
import { pageOf } from "./queries";

const PATH = "/{{module}}/{{plural}}";

const route = useRoute();
const page = computed(() =>
  Math.max(0, Math.trunc(Number(route.query.page)) || 0),
);
const { data, error } = useQuery(computed(() => pageOf(page.value)));
{{vue_can_write}}const items = computed(() => data.value?.items ?? []);
const pages = computed(() => Math.ceil((data.value?.total ?? 0) / PAGE_SIZE));
</script>

<template>
  <div class="entete">
    <h1>{{ t("{{title}}") }}</h1>
    <LienBouton v-if="canWrite && items.length > 0" :to="`${PATH}/ajout`">
      {{ t("Ajouter un élément") }}
    </LienBouton>
  </div>
  <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
  <p v-else-if="!data" role="status">{{ t("Chargement…") }}</p>
  <EtatVide
    v-if="data && items.length === 0"
    :titre="t('Aucun élément')"
    :message="t('Les éléments ajoutés apparaîtront ici.')"
  >
    <LienBouton v-if="page > 0" :to="PATH" genre="secondaire">
      {{ t("Revenir au début de la liste") }}
    </LienBouton>
    <LienBouton v-else-if="canWrite" :to="`${PATH}/ajout`">
      {{ t("Ajouter un élément") }}
    </LienBouton>
  </EtatVide>
  <Tableau
    v-if="items.length > 0"
    :legende="t('{{title}}') + ', ' + t('page {page} sur {pages}', { page: page + 1, pages })"
  >
    <thead>
      <tr>
{{vue_headers}}        <th v-if="canWrite" scope="col">{{ t("Actions") }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="item in items" :key="item.id">
{{vue_cells}}        <td v-if="canWrite">
          <div class="actions">
            <RouterLink
              :to="`${PATH}/${item.id}`"
              :aria-label="t('Modifier l\'élément {id}', { id: item.id })"
            >
              {{ t("Modifier") }}
            </RouterLink>
            <RouterLink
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
      :to="`${PATH}?page=${page - 1}`"
      genre="secondaire"
    >
      {{ t("Page précédente") }}
    </LienBouton>
    <LienBouton
      v-if="page + 1 < pages"
      :to="`${PATH}?page=${page + 1}`"
      genre="secondaire"
    >
      {{ t("Page suivante") }}
    </LienBouton>
  </nav>
</template>
