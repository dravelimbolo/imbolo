<script setup lang="ts">
import { classes } from "./classes";

defineProps<{ titre: string; message: string }>();
</script>

<template>
  <div :class="classes.etatVide">
    <h2 :class="classes.titre">{{ titre }}</h2>
    <p>{{ message }}</p>
    <!-- Action qui remplit la liste. -->
    <slot />
  </div>
</template>
