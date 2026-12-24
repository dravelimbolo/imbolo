<script setup lang="ts">
import { classes, type Genre } from "./classes";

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
    :class="classes.bouton[genre]"
    :type="type"
    :disabled="enCours"
    :aria-busy="enCours"
  >
    <slot />
  </button>
</template>
