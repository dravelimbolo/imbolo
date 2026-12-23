<script setup lang="ts">
import type { Genre } from "./genre";

interface Props {
  genre?: Genre;
  type?: "submit" | "button";
  /** Empêche un second envoi pendant le premier. */
  enCours?: boolean;
}

const { genre = "principal", type = "submit" } = defineProps<Props>();
</script>

<template>
  <button
    :class="`bouton bouton-${genre}`"
    :type="type"
    :disabled="enCours"
    :aria-busy="enCours"
  >
    <slot />
  </button>
</template>
