<script setup lang="ts">
import { RouterLink } from "vue-router";

import type { Criteria } from "../../../api/criteria";
{{items_display_import}}{{items_language_import}}import { Icone, Tableau } from "../../../ui";
import type { Item } from "./data";
import screen from "./routes";

const PATH = "/{{module}}/{{plural}}";

defineProps<{
  items: Item[];
  criteria: Criteria;
  pages: number;
  rights: { change: boolean; remove: boolean };
}>();
</script>

<template>
  <Tableau
    :legende="t('{{title}}') + ', ' + t('page {page} sur {pages}', { page: criteria.page + 1, pages })"
  >
    <thead>
      <tr>
{{vue_headers}}        <th v-if="rights.change || rights.remove" class="gestes" scope="col">{{ t("Actions") }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="item in items" :key="item.id">
{{vue_cells}}        <td v-if="rights.change || rights.remove" class="gestes">
          <div class="actions">
            <RouterLink
              v-if="rights.change"
              class="geste"
              :to="`${PATH}/${item.id}`"
              :aria-label="t('Modifier l\'élément {id}', { id: item.id })"
            >
              <Icone nom="pencil" />{{ t("Modifier") }}
            </RouterLink>
            <RouterLink
              v-if="rights.remove"
              class="geste geste-danger"
              :to="`${PATH}/${item.id}/suppression`"
              :aria-label="t('Supprimer l\'élément {id}', { id: item.id })"
              :title="t('Supprimer')"
            >
              <Icone nom="trash-2" />
            </RouterLink>
          </div>
        </td>
      </tr>
    </tbody>
  </Tableau>
</template>
