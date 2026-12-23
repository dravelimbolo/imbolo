<script setup lang="ts">
import { classes } from "./classes";

defineProps<{ genre: "erreur" | "succes" }>();
</script>

<template>
  <div
    :class="classes.alerte[genre]"
    :role="genre === 'erreur' ? 'alert' : 'status'"
  >
    <strong>{{ genre === "erreur" ? "À corriger" : "C'est fait" }}</strong>
    <p class="message"><slot /></p>
  </div>
</template>
