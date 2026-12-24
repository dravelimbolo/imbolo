<script setup lang="ts">
import { classes } from "./classes";

defineProps<{ titre: string }>();
</script>

<template>
  <section :class="classes.carte">
    <h2 :class="classes.titre">{{ titre }}</h2>
    <slot />
  </section>
</template>
