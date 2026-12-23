<script setup lang="ts">
import { RouterLink, type RouteLocationRaw } from "vue-router";

import { classes, type Genre } from "./classes";

// Même apparence qu'un bouton, pour ouvrir une page.
const { genre = "principal" } = defineProps<{
  to: RouteLocationRaw;
  genre?: Genre;
}>();
</script>

<template>
  <RouterLink :class="classes.bouton[genre]" :to="to"><slot /></RouterLink>
</template>
