<script setup lang="ts">
import type { RouteLocationRaw } from "vue-router";
import { VBtn } from "vuetify/components/VBtn";

import type { Genre } from "./classes";
import { looks } from "./looks";

// Même apparence qu'un bouton, pour ouvrir une page.
const { genre = "principal" } = defineProps<{
  to: RouteLocationRaw;
  genre?: Genre;
}>();
</script>

<template>
  <VBtn v-bind="looks[genre]" :active="false" :to="to"><slot /></VBtn>
</template>
