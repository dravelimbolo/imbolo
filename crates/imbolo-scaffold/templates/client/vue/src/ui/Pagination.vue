<script setup lang="ts">
import { computed } from "vue";
import { RouterLink } from "vue-router";

import { type Criteria, pagesAround } from "../api/criteria";
import { t } from "../api/language";
import Icone from "./Icone.vue";
import LienBouton from "./LienBouton.vue";

// Éléments montrés parmi tous ceux trouvés, avec les autres pages. taille : éléments par page.
const { chemin, criteres, total, taille } = defineProps<{
  chemin: string;
  criteres: Criteria;
  total: number;
  taille: number;
}>();
const page = computed(() => criteres.page);
const count = computed(() => Math.ceil(total / taille));
const range = computed(() => {
  const start = page.value * taille;
  const fin = Math.min(start + taille, total);
  return t("{debut} à {fin} sur {total}", { debut: start + 1, fin, total });
});
const to = (page: number) => ({ path: chemin, query: criteres.at(page) });
</script>

<template>
  <nav class="pages" :aria-label="t('Pages de la liste')">
    <p>{{ range }}</p>
    <LienBouton
      v-if="page > 0"
      :to="to(page - 1)"
      genre="secondaire"
      rel="prev"
    >
      <Icone nom="arrow-left" />{{ t("Page précédente") }}
    </LienBouton>
    <ul v-if="count > 1" role="list">
      <template
        v-for="(number, index) in pagesAround(page, count)"
        :key="number ?? `saut-${index}`"
      >
        <li v-if="number === null" aria-hidden="true">…</li>
        <li v-else>
          <RouterLink
            :to="to(number)"
            :aria-current="number === page ? 'page' : undefined"
            :aria-label="t('Page {numero}', { numero: number + 1 })"
          >
            {{ number + 1 }}
          </RouterLink>
        </li>
      </template>
    </ul>
    <LienBouton
      v-if="page + 1 < count"
      :to="to(page + 1)"
      genre="secondaire"
      rel="next"
    >
      {{ t("Page suivante") }}<Icone nom="arrow-right" />
    </LienBouton>
  </nav>
</template>
