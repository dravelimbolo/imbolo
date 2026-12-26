<script setup lang="ts">
import { RouterLink } from "vue-router";

{{items_display_import}}{{items_language_import}}import { Vignette } from "../../../ui";
import { type Item, nameOf } from "./data";
import { pictureOf } from "./fichiers";

const PATH = "/{{module}}/{{plural}}";

// Images des éléments.
defineProps<{ items: Item[] }>();
</script>

<template>
  <ul class="grille" role="list">
    <li v-for="item in items" :key="item.id">
      <RouterLink class="objet" :to="`${PATH}/${item.id}/fiche`">
        {{vue_drawing}}
        <span class="objet-nom">{{ nameOf(item) }}</span>
        {{vue_card_facts}}
      </RouterLink>
    </li>
  </ul>
</template>
