<script setup lang="ts">
import { RouterLink, type RouteLocationRaw } from "vue-router";

import type { Genre } from "./genre";

// Même apparence qu'un bouton, pour ouvrir une page.
const { genre = "principal" } = defineProps<{
  to: RouteLocationRaw;
  genre?: Genre;
}>();
</script>

<template>
  <RouterLink :class="`bouton bouton-${genre}`" :to="to"><slot /></RouterLink>
</template>
