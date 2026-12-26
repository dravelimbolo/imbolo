<script setup lang="ts">
import { RouterLink } from "vue-router";

{{items_display_import}}import { iconNamed } from "../../../api/icons";
{{items_language_import}}import { Icone } from "../../../ui";
import { type Item, nameOf } from "./data";
import screen from "./routes";

const PATH = "/{{module}}/{{plural}}";

// Peu de valeurs : chaque élément a sa tuile.
defineProps<{ items: Item[] }>();
</script>

<template>
  <ul class="tuiles" role="list">
    <li v-for="item in items" :key="item.id">
      <RouterLink class="tuile" :to="`${PATH}/${item.id}/fiche`">
        {{vue_drawing}}
        <span class="tuile-texte">
          <span class="objet-nom">{{ nameOf(item) }}</span>
          {{vue_tile_fact}}
        </span>
      </RouterLink>
    </li>
  </ul>
</template>
