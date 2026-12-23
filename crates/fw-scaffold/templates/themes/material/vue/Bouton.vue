<script setup lang="ts">
import { VBtn } from "vuetify/components/VBtn";

import type { Genre } from "./classes";
import { looks } from "./looks";

interface Props {
  genre?: Genre;
  type?: "submit" | "button";
  /** Empêche un second envoi pendant le premier. */
  enCours?: boolean;
}

const { genre = "principal", type = "submit" } = defineProps<Props>();
</script>

<template>
  <VBtn
    v-bind="looks[genre]"
    :type="type"
    :disabled="enCours"
    :aria-busy="enCours"
  >
    <slot />
  </VBtn>
</template>
